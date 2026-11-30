import type { AgentInstallChannel } from "@kosmos/contracts";
import type { ResolvedCommand } from "../host/command-path.ts";
import type { AgentDefinition, CommandSpec } from "./definition.ts";

/**
 * Where to ask for the version an update would actually install. A package manager's own answer
 * respects the user's release-age rules, which the registry's `latest` tag does not.
 */
export type LatestVersionSource =
  | { readonly kind: "native" }
  | { readonly kind: "registry" }
  | { readonly kind: "npm"; readonly prefix: string }
  | { readonly kind: "pnpm" }
  | { readonly kind: "homebrew"; readonly name: string; readonly cask: boolean };

export interface UpdatePlan {
  readonly channel: AgentInstallChannel;
  /** Null when Kosmos can't prove which tool owns the binary; the user updates it by hand. */
  readonly action: CommandSpec | null;
  readonly latest: LatestVersionSource;
}

type ChannelDetector = (definition: AgentDefinition, command: ResolvedCommand) => UpdatePlan | null;

const REGISTRY: LatestVersionSource = { kind: "registry" };

/** Order matters: the most specific owners first; npm proof outranks a Homebrew keg holding it. */
const DETECTORS: readonly ChannelDetector[] = [
  detectNix,
  detectNative,
  detectMise,
  detectPnpm,
  detectBun,
  detectNpm,
  detectHomebrew,
];

export function planUpdate(definition: AgentDefinition, command: ResolvedCommand): UpdatePlan {
  for (const detect of DETECTORS) {
    const plan = detect(definition, command);
    if (plan) return plan;
  }
  return { channel: "unknown", action: null, latest: REGISTRY };
}

/** The Nix store is read-only; only the user's Nix config can move the version. */
function detectNix(_: AgentDefinition, command: ResolvedCommand): UpdatePlan | null {
  return command.realPath.startsWith("/nix/store/") ? { channel: "nix", action: null, latest: REGISTRY } : null;
}

function detectNative(definition: AgentDefinition, command: ResolvedCommand): UpdatePlan | null {
  const action = definition.native.update(command.realPath);
  if (!action) return null;
  return { channel: "native", action: { ...action, executable: command.path }, latest: { kind: "native" } };
}

/** mise pins versions per project, so upgrading behind the user's back could break them. */
function detectMise(_: AgentDefinition, command: ResolvedCommand): UpdatePlan | null {
  const paths = [command.path, command.realPath];
  const owned = paths.some(
    (path) =>
      path.includes("/mise/shims/") ||
      (path.includes("/mise/installs/") && !path.includes("/mise/installs/node/")),
  );
  return owned ? { channel: "mise", action: null, latest: REGISTRY } : null;
}

// PNPM_HOME on Linux and macOS, plus the store layout its wrappers point into.
const PNPM_GLOBAL = /\/(?:\.local\/share|local\/share|library)\/pnpm\/|\/pnpm\/global\//i;

function detectPnpm(definition: AgentDefinition, command: ResolvedCommand): UpdatePlan | null {
  // pnpm writes wrapper scripts rather than links, so the launcher's own path is the evidence.
  const owned = [command.path, command.realPath].some((path) => PNPM_GLOBAL.test(path));
  if (definition.npmPackage === null || !owned) return null;
  const args = ["add", "--global", `${definition.npmPackage}@latest`];
  return { channel: "pnpm", action: { executable: "pnpm", args }, latest: { kind: "pnpm" } };
}

function detectBun(definition: AgentDefinition, command: ResolvedCommand): UpdatePlan | null {
  const owned = command.path.includes("/.bun/bin/") || command.realPath.includes("/.bun/install/global/");
  if (definition.npmPackage === null || !owned) return null;
  const args = ["add", "--global", `${definition.npmPackage}@latest`];
  return { channel: "bun", action: { executable: "bun", args }, latest: REGISTRY };
}

function detectNpm(definition: AgentDefinition, command: ResolvedCommand): UpdatePlan | null {
  if (definition.npmPackage === null) return null;
  const prefix = npmGlobalPrefix(command.realPath, definition.npmPackage);
  if (prefix === null) return null;
  const npmPackage = definition.npmPackage;
  // npm 12 refuses install scripts that place native binaries unless approved; older npm ignores it.
  const args = ["install", "--global", "--prefix", prefix, `--allow-scripts=${npmPackage}`, `${npmPackage}@latest`];
  return { channel: "npm", action: { executable: "npm", args }, latest: { kind: "npm", prefix } };
}

const HOMEBREW_KEG = /\/(cellar|caskroom)\/([^/]+)\/[^/]+\//i;

function detectHomebrew(_: AgentDefinition, command: ResolvedCommand): UpdatePlan | null {
  const match = HOMEBREW_KEG.exec(command.realPath);
  if (!match?.[1] || !match[2]) return null;
  const name = match[2];
  const cask = match[1].toLowerCase() === "caskroom";
  const args = cask ? ["upgrade", "--cask", name] : ["upgrade", name];
  return { channel: "homebrew", action: { executable: "brew", args }, latest: { kind: "homebrew", name, cask } };
}

/** `<prefix>/lib/node_modules/<package>/…` is how npm lays out a global install. */
export function npmGlobalPrefix(realPath: string, npmPackage: string): string | null {
  const marker = `/lib/node_modules/${npmPackage}/`;
  const index = realPath.lastIndexOf(marker);
  if (index < 0 || realPath.slice(0, index).includes("/node_modules/")) return null;
  return index === 0 ? "/" : realPath.slice(0, index);
}

/**
 * pnpm resolves `@latest` to the newest release past `minimumReleaseAge` and exits 0, so it could
 * "succeed" without moving. The version pnpm itself reported installs exactly. pnpm 10 also skips
 * unapproved build scripts; `--allow-build` (10.4+) approves just this package's.
 */
export function pinPnpmUpdate(plan: UpdatePlan, latestVersion: string | null, pnpmVersion: string | null): UpdatePlan {
  if (plan.channel !== "pnpm" || !plan.action) return plan;
  const allowBuild = pnpmVersion !== null && supportsAllowBuild(pnpmVersion);
  const args = plan.action.args.flatMap((arg) => {
    if (!arg.endsWith("@latest")) return [arg];
    const npmPackage = arg.slice(0, -"@latest".length);
    const spec = latestVersion ? `${npmPackage}@${latestVersion}` : arg;
    return allowBuild ? [`--allow-build=${npmPackage}`, spec] : [spec];
  });
  return { ...plan, action: { ...plan.action, args } };
}

function supportsAllowBuild(pnpmVersion: string): boolean {
  const [major = 0, minor = 0] = pnpmVersion.split(".").map(Number);
  return major > 10 || (major === 10 && minor >= 4);
}
