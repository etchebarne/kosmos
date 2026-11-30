import type { AgentAuth } from "@kosmos/contracts";
import type { CommandOutput } from "../host/run-command.ts";
import { commandAuthCheck, isInconclusive, UNKNOWN_AUTH } from "./auth-check.ts";
import type { AgentDefinition, CommandSpec } from "./definition.ts";

const NPM_PACKAGE = "@xai-official/grok";
// The install script keeps releases in <GROK_HOME>/downloads and links <GROK_HOME>/bin/grok to one.
const SCRIPT_INSTALL = /^(.*)\/downloads\/grok-[^/]+$/;

/** Grok Build's terminal agent; it took over from the Cursor CLI when Cursor became Grok Build. */
export const grok: AgentDefinition = {
  id: "grok",
  name: "Grok Build",
  command: "grok",
  // npm's latest tracks the stable channel that `grok update` installs.
  npmPackage: NPM_PACKAGE,
  installScript: "curl -fsSL https://x.ai/cli/install.sh | bash",
  binDirectories: [".grok/bin"],
  signInArgs: ["login"],
  checkAuth: commandAuthCheck(["models"], parseGrokAuthStatus),
  native: {
    update: scriptInstallUpdate,
  },
};

/** `grok update` replaces the install under GROK_HOME, which may not be the default one. */
function scriptInstallUpdate(realPath: string): CommandSpec | null {
  const home = grokScriptHome(realPath);
  if (home === null) return null;
  // npm 12 blocks the postinstall that moves the new binary in, yet exits 0.
  const env = { GROK_HOME: home, npm_config_allow_scripts: NPM_PACKAGE };
  return { executable: "grok", args: ["update"], env };
}

export function grokScriptHome(realPath: string): string | null {
  return SCRIPT_INSTALL.exec(realPath)?.[1] ?? null;
}

/** `grok models` always exits 0 and opens with a line saying whether you're signed in. */
export function parseGrokAuthStatus(output: CommandOutput): AgentAuth {
  if (isInconclusive(output) || output.exitCode !== 0) return UNKNOWN_AUTH;
  const text = `${output.stdout}\n${output.stderr}`;
  const account = /you are logged in with\s+(.+?)\.?\s*$/im.exec(text)?.[1] ?? null;
  if (/you are logged in/i.test(text)) return { status: "authenticated", account };
  if (/not authenticated|not logged in/i.test(text)) return { status: "unauthenticated", account: null };
  return UNKNOWN_AUTH;
}
