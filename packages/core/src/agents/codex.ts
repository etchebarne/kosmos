import type { AgentAuth } from "@kosmos/contracts";
import { z } from "zod";
import { fetchText } from "../host/fetch-text.ts";
import type { CommandOutput } from "../host/run-command.ts";
import { commandAuthCheck, isInconclusive, UNKNOWN_AUTH } from "./auth-check.ts";
import type { AgentDefinition, CommandSpec } from "./definition.ts";

// The standalone installer keeps releases in <CODEX_HOME>/packages/standalone/releases/<version>.
const STANDALONE_HOME = /^(.*)\/packages\/standalone\//;
// `codex update` installs this channel's release, which can lag npm's latest tag.
const NATIVE_CHANNEL = "https://releases.openai.com/codex/channels/latest";
const NativeReleaseSchema = z.object({ tag_name: z.string() });

export const codex: AgentDefinition = {
  id: "codex",
  name: "Codex",
  command: "codex",
  npmPackage: "@openai/codex",
  installScript: "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
  // Otherwise it ends by asking to launch Codex, which would hold the install job open.
  installEnv: { CODEX_NON_INTERACTIVE: "1" },
  binDirectories: [".local/bin"],
  signInArgs: ["login"],
  checkAuth: commandAuthCheck(["login", "status"], parseCodexAuthStatus),
  native: {
    update: standaloneUpdate,
    latestVersion: latestNativeRelease,
  },
};

/** `codex update` updates the install under CODEX_HOME, which may not be the default one. */
function standaloneUpdate(realPath: string): CommandSpec | null {
  const home = codexStandaloneHome(realPath);
  return home === null ? null : { executable: "codex", args: ["update"], env: { CODEX_HOME: home } };
}

export function codexStandaloneHome(realPath: string): string | null {
  return STANDALONE_HOME.exec(realPath)?.[1] ?? null;
}

/** `codex login status` exits 0 and prints `Logged in using <method>` when signed in. */
export function parseCodexAuthStatus(output: CommandOutput): AgentAuth {
  if (isInconclusive(output)) return UNKNOWN_AUTH;
  if (output.exitCode !== 0) return { status: "unauthenticated", account: null };
  const method = /Logged in using (.+)/.exec(`${output.stdout}\n${output.stderr}`)?.[1]?.trim();
  return { status: "authenticated", account: method ?? null };
}

async function latestNativeRelease(): Promise<string | null> {
  const text = await fetchText(NATIVE_CHANNEL, 4_000);
  return text === null ? null : parseCodexReleaseTag(text);
}

/** Releases are tagged `rust-v0.172.0`. */
export function parseCodexReleaseTag(text: string): string | null {
  try {
    return /^rust-v(\d+\.\d+\.\d+)$/.exec(NativeReleaseSchema.parse(JSON.parse(text)).tag_name)?.[1] ?? null;
  } catch {
    return null;
  }
}
