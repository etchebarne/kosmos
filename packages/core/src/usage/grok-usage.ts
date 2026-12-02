import { readFile } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import type { UsageWindow } from "@kosmos/contracts";
import { fetchJson } from "../host/fetch-json.ts";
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

const DEFAULT_PROXY = "https://cli-chat-proxy.grok.com/v1";
const ISSUER = "https://auth.x.ai";
/** A token this close to expiring would lapse mid-request. */
const EXPIRY_MARGIN_MS = 5 * 60_000;

interface GrokSignIn {
  readonly key: string;
  readonly userId: string | null;
  readonly expiresAt: number | null;
}

/** Grok's credit allowance, read from the same billing endpoint the Grok CLI uses. */
export const grokUsage: UsageProvider = {
  id: "grok",
  async read({ env, name, now }) {
    const signIn = await readGrokSignIn(env["GROK_HOME"] || join(homedir(), ".grok"));
    if (!signIn) return failure("unavailable", "not-signed-in", `Not signed in to ${name}`);
    // Grok's tokens live about an hour and only the CLI renews them.
    if (signIn.expiresAt !== null && signIn.expiresAt - now <= EXPIRY_MARGIN_MS) {
      return failure("error", "stale-token", `${name} usage updates the next time ${name} runs.`);
    }
    const base = env["GROK_CLI_CHAT_PROXY_BASE_URL"]?.trim().replace(/\/$/, "") || DEFAULT_PROXY;
    const headers = {
      Authorization: `Bearer ${signIn.key}`,
      "X-XAI-Token-Auth": "xai-grok-cli",
      Accept: "application/json",
      ...(signIn.userId ? { "x-userid": signIn.userId } : {}),
    };
    let response = await fetchJson(`${base}/billing?format=credits`, { headers, timeoutMs: REQUEST_TIMEOUT_MS });
    if (response.kind === "response" && response.status === 404) {
      response = await fetchJson(`${base}/billing`, { headers, timeoutMs: REQUEST_TIMEOUT_MS });
    }
    if (response.kind !== "response" || response.status !== 200) return responseFailure(response, name, now);
    const windows = parseGrokBilling(response.body);
    if (!windows) return failure("unavailable", "unavailable", `${name} sent no usage for this account.`);
    return { status: "ok", windows, plan: null };
  },
};

/** The weekly credit percentage, or for older accounts, monthly spend against the monthly limit. */
export function parseGrokBilling(body: unknown): UsageWindow[] | null {
  if (!isRecord(body)) return null;
  const config = isRecord(body["config"]) ? body["config"] : body;
  const period = isRecord(config["currentPeriod"]) ? config["currentPeriod"] : {};
  const percent = finiteNumber(config["creditUsagePercent"]);
  if (percent !== null) {
    return [usageWindow(percent, 10_080, resetTime(period["end"] ?? config["billingPeriodEnd"]))];
  }
  const used = money(config["used"]);
  const limit = money(config["monthlyLimit"]);
  if (used === null || limit === null || limit <= 0) return null;
  return [usageWindow((used / limit) * 100, 43_200, resetTime(config["billingPeriodEnd"]))];
}

function money(value: unknown): number | null {
  return isRecord(value) ? finiteNumber(value["val"]) : null;
}

/** `auth.json` is keyed by issuer; the x.ai entry is the CLI's own sign-in. */
export function parseGrokAuth(text: string): GrokSignIn | null {
  let entries: unknown;
  try {
    entries = JSON.parse(text);
  } catch {
    return null;
  }
  if (!isRecord(entries)) return null;
  const key = Object.keys(entries).find((name) => name === ISSUER || name.startsWith(`${ISSUER}::`));
  const entry = key ? entries[key] : null;
  if (!isRecord(entry) || typeof entry["key"] !== "string" || entry["key"] === "") return null;
  return {
    key: entry["key"],
    userId: typeof entry["user_id"] === "string" ? entry["user_id"] : null,
    expiresAt: resetTime(entry["expires_at"]),
  };
}

async function readGrokSignIn(home: string): Promise<GrokSignIn | null> {
  try {
    return parseGrokAuth(await readFile(join(home, "auth.json"), "utf8"));
  } catch {
    return null;
  }
}
