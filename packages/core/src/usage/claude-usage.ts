import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { userInfo } from "node:os";
import { join } from "node:path";
import type { UsageWindow } from "@kosmos/contracts";
import { claudeConfigDir } from "../agents/claude.ts";
import type { Environment } from "../host/child-environment.ts";
import { fetchJson } from "../host/fetch-json.ts";
import { runCommand } from "../host/run-command.ts";
import {
  failure,
  finiteNumber,
  isRecord,
  REQUEST_TIMEOUT_MS,
  resetTime,
  responseFailure,
  type UsageProvider,
  usageWindow,
} from "./usage-reading.ts";

const USAGE_URL = "https://api.anthropic.com/api/oauth/usage";
const KEYCHAIN_SERVICE = "Claude Code-credentials";

interface ClaudeCredentials {
  readonly accessToken: string;
  readonly expiresAt: number | null;
  readonly plan: string | null;
}

/** Claude's subscription limits, read with the token Claude Code signed in with. */
export const claudeUsage: UsageProvider = {
  id: "claude",
  async read({ env, name, now }) {
    const credentials = await readClaudeCredentials(env);
    if (!credentials) return failure("unavailable", "not-signed-in", `Not signed in to ${name}`);
    // Claude Code renews its own token; sending an expired one would only be refused.
    if (credentials.expiresAt !== null && credentials.expiresAt <= now) {
      return failure("error", "stale-token", `${name} usage updates the next time ${name} runs.`);
    }
    const response = await fetchJson(USAGE_URL, {
      headers: {
        Authorization: `Bearer ${credentials.accessToken}`,
        "anthropic-beta": "oauth-2025-04-20",
        "User-Agent": "claude-code/2.1.0",
      },
      timeoutMs: REQUEST_TIMEOUT_MS,
    });
    if (response.kind !== "response" || response.status !== 200) return responseFailure(response, name, now);
    const windows = parseClaudeUsage(response.body);
    if (!windows) return failure("error", "parse", `${name} sent usage Kosmos couldn't read.`);
    return { status: "ok", windows, plan: credentials.plan };
  },
};

/** The five-hour and weekly windows of `/api/oauth/usage`; null when the body isn't that shape. */
export function parseClaudeUsage(body: unknown): UsageWindow[] | null {
  if (!isRecord(body)) return null;
  return [claudeWindow(body["five_hour"], 300), claudeWindow(body["seven_day"], 10_080)].filter(
    (window): window is UsageWindow => window !== null,
  );
}

function claudeWindow(value: unknown, windowMinutes: number): UsageWindow | null {
  if (!isRecord(value)) return null;
  const used = finiteNumber(value["utilization"]) ?? finiteNumber(value["used_percentage"]);
  return used === null ? null : usageWindow(used, windowMinutes, resetTime(value["resets_at"]));
}

/** Max plans carry their multiplier only in the rate-limit tier (`default_claude_max_20x`). */
export function claudePlan(subscriptionType: unknown, rateLimitTier: unknown): string | null {
  if (typeof subscriptionType !== "string" || subscriptionType === "") return null;
  const tier = typeof rateLimitTier === "string" ? /(?:^|_)max_(\d+x)$/.exec(rateLimitTier) : null;
  return subscriptionType === "max" && tier ? `max_${tier[1]}` : subscriptionType;
}

export function parseClaudeCredentials(text: string): ClaudeCredentials | null {
  try {
    const oauth: unknown = (JSON.parse(text) as Record<string, unknown>)["claudeAiOauth"];
    if (!isRecord(oauth) || typeof oauth["accessToken"] !== "string" || oauth["accessToken"] === "") return null;
    return {
      accessToken: oauth["accessToken"],
      expiresAt: finiteNumber(oauth["expiresAt"]),
      plan: claudePlan(oauth["subscriptionType"], oauth["rateLimitTier"]),
    };
  } catch {
    return null;
  }
}

/** On macOS Claude Code keeps its sign-in in the Keychain; elsewhere in a file beside its config. */
async function readClaudeCredentials(env: Environment): Promise<ClaudeCredentials | null> {
  const configDir = env["CLAUDE_CONFIG_DIR"];
  if (process.platform === "darwin") {
    const fromKeychain = await readMacKeychain(configDir, env);
    if (fromKeychain) return fromKeychain;
  }
  try {
    return parseClaudeCredentials(await readFile(join(claudeConfigDir(env), ".credentials.json"), "utf8"));
  } catch {
    return null;
  }
}

async function readMacKeychain(configDir: string | undefined, env: Environment): Promise<ClaudeCredentials | null> {
  // A custom config dir gets its own entry, suffixed the way Claude Code names it.
  const service = configDir
    ? `${KEYCHAIN_SERVICE}-${createHash("sha256").update(configDir.normalize("NFC")).digest("hex").slice(0, 8)}`
    : KEYCHAIN_SERVICE;
  try {
    const output = await runCommand("security", ["find-generic-password", "-s", service, "-a", keychainAccount(env), "-w"], {
      env,
      timeoutMs: 5_000,
    });
    return output.exitCode === 0 ? parseClaudeCredentials(output.stdout.trim()) : null;
  } catch {
    return null;
  }
}

function keychainAccount(env: Environment): string {
  const user = env["USER"] || env["USERNAME"] || userInfo().username;
  return /^[a-zA-Z0-9._-]+$/.test(user) ? user : "claude-code-user";
}
