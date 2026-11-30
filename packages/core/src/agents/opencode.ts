import type { AgentAuth } from "@kosmos/contracts";
import type { CommandOutput } from "../host/run-command.ts";
import { commandAuthCheck, isInconclusive, UNKNOWN_AUTH } from "./auth-check.ts";
import type { AgentDefinition, CommandSpec } from "./definition.ts";
import { fetchNpmLatest } from "./latest-version.ts";

// The curl installer writes the binary to <HOME>/.opencode/bin/opencode.
const SCRIPT_INSTALL = /^(.*)\/\.opencode\/bin\/opencode$/;
// Each major line is its own npm package, and `opencode upgrade` stays within the installed one.
const NPM_PACKAGE_BY_MAJOR = { v1: "opencode-ai", v2: "@opencode/cli" } as const;
// Without it, OpenCode 2 starts a background server that outlives the command.
const STANDALONE = "--standalone";

export const opencode: AgentDefinition = {
  id: "opencode",
  name: "OpenCode",
  command: "opencode",
  npmPackage: NPM_PACKAGE_BY_MAJOR.v2,
  installScript: "curl -fsSL https://opencode.ai/v2/install | bash",
  binDirectories: [".opencode/bin"],
  signInArgs: ["auth", "login", STANDALONE],
  checkAuth: commandAuthCheck(["models", STANDALONE], parseOpenCodeAuthStatus),
  native: {
    update: scriptInstallUpdate,
    latestVersion: (_, installedVersion) => fetchNpmLatest(npmPackageFor(installedVersion)),
  },
};

function scriptInstallUpdate(realPath: string): CommandSpec | null {
  const home = openCodeScriptHome(realPath);
  if (home === null) return null;
  // `--method curl` so it doesn't guess from how it was launched; HOME so it replaces this install.
  return { executable: "opencode", args: ["upgrade", "--method", "curl"], env: { HOME: home } };
}

export function openCodeScriptHome(realPath: string): string | null {
  const home = SCRIPT_INSTALL.exec(realPath)?.[1];
  if (home === undefined) return null;
  return home === "" ? "/" : home;
}

export function npmPackageFor(installedVersion: string | null): string {
  return installedVersion?.startsWith("1.") ? NPM_PACKAGE_BY_MAJOR.v1 : NPM_PACKAGE_BY_MAJOR.v2;
}

/**
 * OpenCode ships free models that need no account, so it's usable whenever it lists any model;
 * saved credentials only add providers. An empty list means nothing can run until you sign in.
 */
export function parseOpenCodeAuthStatus(output: CommandOutput): AgentAuth {
  if (isInconclusive(output) || output.exitCode !== 0) return UNKNOWN_AUTH;
  const models = output.stdout.split("\n").filter((line) => /^\S+\/\S+$/.test(line.trim()));
  return models.length > 0 ? { status: "authenticated", account: null } : { status: "unauthenticated", account: null };
}
