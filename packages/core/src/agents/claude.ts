import { readdir, readFile } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import type { AgentAuth } from "@kosmos/contracts";
import { z } from "zod";
import type { Environment } from "../host/child-environment.ts";
import { fetchText } from "../host/fetch-text.ts";
import type { CommandOutput } from "../host/run-command.ts";
import { commandAuthCheck } from "./auth-check.ts";
import type { AgentDefinition } from "./definition.ts";
import { parseVersion } from "./version.ts";

const NATIVE_RELEASES = "https://downloads.claude.ai/claude-code-releases";
const MANAGED_SETTINGS: Readonly<Partial<Record<NodeJS.Platform, string>>> = {
  darwin: "/Library/Application Support/ClaudeCode",
  linux: "/etc/claude-code",
};

const AuthStatusSchema = z.object({
  loggedIn: z.boolean(),
  email: z.string().optional(),
});

const SettingsSchema = z.object({
  autoUpdatesChannel: z.enum(["latest", "stable"]).optional(),
});

export const claude: AgentDefinition = {
  id: "claude",
  name: "Claude Code",
  command: "claude",
  npmPackage: "@anthropic-ai/claude-code",
  installScript: "curl -fsSL https://claude.ai/install.sh | bash",
  binDirectories: [".local/bin"],
  signInArgs: ["auth", "login"],
  checkAuth: commandAuthCheck(["auth", "status"], parseClaudeAuthStatus),
  native: {
    update: (realPath) =>
      isNativeClaude(realPath) ? { executable: "claude", args: ["update"] } : null,
    latestVersion: latestNativeVersion,
  },
};

/** The native launcher lives in ~/.local/share/claude/versions/<version>. */
function isNativeClaude(realPath: string): boolean {
  return realPath.includes("/.local/share/claude/") || realPath.includes("/claude/versions/");
}

export function parseClaudeAuthStatus(output: CommandOutput): AgentAuth {
  try {
    const status = AuthStatusSchema.parse(JSON.parse(output.stdout));
    return status.loggedIn
      ? { status: "authenticated", account: status.email ?? null }
      : { status: "unauthenticated", account: null };
  } catch {
    return { status: "unknown", account: null };
  }
}

async function latestNativeVersion(env: Environment): Promise<string | null> {
  const channel = await readUpdateChannel(env);
  const text = await fetchText(`${NATIVE_RELEASES}/${channel}`, 4_000);
  return text === null ? null : parseVersion(text.trim());
}

type UpdateChannel = "latest" | "stable";

/**
 * Claude's updater follows `autoUpdatesChannel`, so the advertised version must too. Managed
 * settings (the admin's file, then its drop-ins in name order) override the user's.
 */
async function readUpdateChannel(env: Environment): Promise<UpdateChannel> {
  const paths = [join(claudeConfigDir(env), "settings.json"), ...(await managedSettingsPaths())];
  const channels = await Promise.all(paths.map(readChannel));
  return channels.findLast((channel) => channel !== undefined) ?? "latest";
}

/** Where Claude Code keeps its settings and sign-in: `CLAUDE_CONFIG_DIR`, else `~/.claude`. */
export function claudeConfigDir(env: Environment): string {
  return env["CLAUDE_CONFIG_DIR"] || join(homedir(), ".claude");
}

async function managedSettingsPaths(): Promise<string[]> {
  const managed = MANAGED_SETTINGS[process.platform] ?? MANAGED_SETTINGS["linux"]!;
  const dropIns = join(managed, "managed-settings.d");
  const names = await readdir(dropIns).catch(() => []);
  const jsonFiles = names.filter((name) => name.endsWith(".json") && !name.startsWith(".")).toSorted();
  return [join(managed, "managed-settings.json"), ...jsonFiles.map((name) => join(dropIns, name))];
}

async function readChannel(path: string): Promise<UpdateChannel | undefined> {
  try {
    return SettingsSchema.parse(JSON.parse(await readFile(path, "utf8"))).autoUpdatesChannel;
  } catch {
    return undefined;
  }
}
