import { z } from "zod";
import type { Environment } from "../host/child-environment.ts";
import { fetchText } from "../host/fetch-text.ts";
import { runCommand } from "../host/run-command.ts";
import type { AgentDefinition } from "./definition.ts";
import type { LatestVersionSource } from "./update-plan.ts";
import { parseVersion } from "./version.ts";

const CACHE_TTL_MS = 60 * 60 * 1000;
const LOOKUP_TIMEOUT_MS = 30_000;
const NpmLatestSchema = z.object({ version: z.string() });
const OutdatedSchema = z.record(z.string(), z.object({ latest: z.string().optional() }).loose());
const HomebrewInfoSchema = z.object({
  formulae: z.array(z.object({ versions: z.object({ stable: z.string().nullish() }) })).optional(),
  casks: z.array(z.object({ version: z.string() })).optional(),
});

interface CachedVersion {
  readonly version: string | null;
  readonly fetchedAt: number;
}

export interface LatestVersionLookup {
  lookup(
    definition: AgentDefinition,
    source: LatestVersionSource,
    installedVersion: string | null,
    env: Environment,
  ): Promise<string | null>;
}

/** Release lookups are cached per agent and source for an hour; they are advisory, not urgent. */
export function createLatestVersionLookup(now: () => number = Date.now): LatestVersionLookup {
  const cache = new Map<string, CachedVersion>();
  return {
    async lookup(definition, source, installedVersion, env) {
      // The installed version is part of the key: some vendors publish each major line apart.
      const key = JSON.stringify([definition.id, source, installedVersion]);
      const cached = cache.get(key);
      if (cached && now() - cached.fetchedAt < CACHE_TTL_MS) return cached.version;
      const version = await fetchLatestVersion(definition, source, installedVersion, env);
      cache.set(key, { version, fetchedAt: now() });
      return version;
    },
  };
}

function fetchLatestVersion(
  definition: AgentDefinition,
  source: LatestVersionSource,
  installedVersion: string | null,
  env: Environment,
): Promise<string | null> {
  const npmPackage = definition.npmPackage;
  const native = definition.native.latestVersion;
  switch (source.kind) {
    case "native":
      if (native) return native(env, installedVersion);
      return npmPackage === null ? Promise.resolve(null) : fetchNpmLatest(npmPackage);
    case "registry":
      return npmPackage === null ? Promise.resolve(null) : fetchNpmLatest(npmPackage);
    case "npm":
      return outdatedVersion("npm", ["outdated", "--global", "--prefix", source.prefix, "--json"], npmPackage, installedVersion, env);
    case "pnpm":
      return outdatedVersion("pnpm", ["outdated", "--global", "--format", "json"], npmPackage, installedVersion, env);
    case "homebrew":
      return homebrewVersion(source.name, source.cask, env);
  }
}

export async function fetchNpmLatest(npmPackage: string): Promise<string | null> {
  const text = await fetchText(`https://registry.npmjs.org/${npmPackage}/latest`, 4_000);
  if (text === null) return null;
  try {
    return parseVersion(NpmLatestSchema.parse(JSON.parse(text)).version);
  } catch {
    return null;
  }
}

/** Unlike the registry's tag, `outdated` applies the user's release-age rules, like install will. */
async function outdatedVersion(
  executable: string,
  args: readonly string[],
  npmPackage: string | null,
  installedVersion: string | null,
  env: Environment,
): Promise<string | null> {
  if (npmPackage === null) return null;
  const output = await runQuietly(executable, [...args, npmPackage], env);
  // Both exit 1 when something is outdated, so only the JSON tells success from failure.
  return output === null ? null : parseOutdatedVersion(output, npmPackage, installedVersion);
}

export function parseOutdatedVersion(
  output: string,
  npmPackage: string,
  installedVersion: string | null,
): string | null {
  try {
    const entries = OutdatedSchema.parse(JSON.parse(output.trim() || "{}"));
    // npm reports an unreachable registry as `{"error": …}`.
    if ("error" in entries) return null;
    const latest = entries[npmPackage]?.latest;
    // Not listed means the installed version is already the newest eligible one.
    return latest === undefined ? installedVersion : parseVersion(latest);
  } catch {
    return null;
  }
}

async function homebrewVersion(name: string, cask: boolean, env: Environment): Promise<string | null> {
  const args = ["info", "--json=v2", cask ? "--cask" : "--formula", name];
  const output = await runQuietly("brew", args, env);
  return output === null ? null : parseHomebrewVersion(output, cask);
}

/** Homebrew can lag npm, so only its own answer says what `brew upgrade` installs. */
export function parseHomebrewVersion(output: string, cask: boolean): string | null {
  try {
    const info = HomebrewInfoSchema.parse(JSON.parse(output));
    // A cask version may carry a build after a comma: `2.1.0,abc123`.
    const raw = cask ? info.casks?.[0]?.version.split(",")[0] : info.formulae?.[0]?.versions.stable;
    return raw ? parseVersion(raw) : null;
  } catch {
    return null;
  }
}

async function runQuietly(executable: string, args: readonly string[], env: Environment): Promise<string | null> {
  try {
    const output = await runCommand(executable, args, { env, timeoutMs: LOOKUP_TIMEOUT_MS });
    return output.timedOut ? null : output.stdout;
  } catch {
    return null;
  }
}
