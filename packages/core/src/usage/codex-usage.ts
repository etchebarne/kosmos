import { readFile } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import type { UsageWindow } from "@kosmos/contracts";
import { fetchJson } from "../host/fetch-json.ts";
import { readCodexRateLimits } from "./codex-app-server.ts";
import {
  failure,
  finiteNumber,
  isRecord,
  REQUEST_TIMEOUT_MS,
  resetTime,
  responseFailure,
  type UsageContext,
  type UsageProvider,
  type UsageReading,
  usageWindow,
} from "./usage-reading.ts";

const BACKEND_URL = "https://chatgpt.com/backend-api/wham/usage";
const MONTH_MINUTES = 43_200;
const SIGN_IN_AGAIN = "Your ChatGPT session could not be refreshed. Please sign in again.";

interface CodexLimits {
  readonly windows: UsageWindow[];
  readonly plan: string | null;
}

interface CodexTokens {
  readonly accessToken: string;
  readonly accountId: string | null;
}

/** Codex's ChatGPT plan limits: from its app server first, the ChatGPT backend when that fails. */
export const codexUsage: UsageProvider = {
  id: "codex",
  async read(context) {
    const home = context.env["CODEX_HOME"] || join(homedir(), ".codex");
    const tokens = await readCodexTokens(home);
    if (tokens === undefined) return failure("unavailable", "not-signed-in", `Not signed in to ${context.name}`);
    const answer = await readCodexRateLimits(context.executable, context.env, home);
    const fromCli = answer.kind === "result" ? parseCodexRateLimits(answer.result) : null;
    if (fromCli && fromCli.windows.length > 0) return { status: "ok", ...fromCli };
    // The backend fills in what the CLI couldn't give: no answer at all, or an answer without windows.
    const fromBackend = tokens ? await readBackend(tokens, context) : null;
    if (fromBackend?.status === "ok") return fromBackend;
    if (fromCli) return { status: "ok", ...fromCli };
    if (answer.kind === "failed" && /sign in|log ?in|unauthori[sz]ed|401/i.test(answer.message)) {
      return failure("error", "not-signed-in", SIGN_IN_AGAIN);
    }
    return fromBackend ?? failure("error", "unavailable", answer.kind === "failed" ? `${context.name}: ${answer.message}` : `${context.name} sent no usage.`);
  },
};

async function readBackend(tokens: CodexTokens, { name, now }: UsageContext): Promise<UsageReading> {
  const response = await fetchJson(BACKEND_URL, {
    headers: {
      Authorization: `Bearer ${tokens.accessToken}`,
      "User-Agent": "codex-cli",
      "OpenAI-Beta": "codex-1",
      originator: "Codex Desktop",
      ...(tokens.accountId ? { "ChatGPT-Account-Id": tokens.accountId } : {}),
    },
    timeoutMs: REQUEST_TIMEOUT_MS,
  });
  if (response.kind !== "response" || response.status !== 200) {
    const reading = responseFailure(response, name, now);
    return reading.status !== "ok" && reading.failureKind === "stale-token"
      ? failure("error", "stale-token", `${name} usage updates the next time ${name} runs.`)
      : reading;
  }
  const limits = parseCodexBackendUsage(response.body);
  return limits ? { status: "ok", ...limits } : failure("error", "parse", `${name} sent usage Kosmos couldn't read.`);
}

/** `account/rateLimits/read`: windows in minutes, resets in epoch seconds. */
export function parseCodexRateLimits(result: unknown): CodexLimits | null {
  const limits = isRecord(result) ? result["rateLimits"] : null;
  if (!isRecord(limits)) return null;
  const windows = [limits["primary"], limits["secondary"]].flatMap((value) => {
    if (!isRecord(value)) return [];
    const used = finiteNumber(value["usedPercent"]);
    const minutes = finiteNumber(value["windowDurationMins"]);
    return used === null || minutes === null ? [] : [usageWindow(used, minutes, resetTime(value["resetsAt"]))];
  });
  const individual = individualWindow(limits["individualLimit"], "remainingPercent", "resetsAt");
  return { windows: windows.length > 0 || !individual ? windows : [individual], plan: planOf(limits["planType"]) };
}

/** `/backend-api/wham/usage`: the same windows in seconds, with snake-case names. */
export function parseCodexBackendUsage(body: unknown): CodexLimits | null {
  if (!isRecord(body)) return null;
  const limits = body["rate_limit"];
  const windows = isRecord(limits)
    ? [limits["primary_window"], limits["secondary_window"]].flatMap((value) => {
        if (!isRecord(value)) return [];
        const used = finiteNumber(value["used_percent"]);
        const seconds = finiteNumber(value["limit_window_seconds"]);
        return used === null || seconds === null ? [] : [usageWindow(used, Math.ceil(seconds / 60), resetTime(value["reset_at"]))];
      })
    : [];
  const spend = body["spend_control"];
  const individual = isRecord(spend) ? individualWindow(spend["individual_limit"], "remaining_percent", "reset_at") : null;
  return { windows: windows.length > 0 || !individual ? windows : [individual], plan: planOf(body["plan_type"]) };
}

/** A workspace's per-member monthly cap, shown only when the plan has no time windows. */
function individualWindow(value: unknown, remainingKey: string, resetKey: string): UsageWindow | null {
  if (!isRecord(value)) return null;
  const remaining = finiteNumber(value[remainingKey]);
  return remaining === null ? null : usageWindow(100 - remaining, MONTH_MINUTES, resetTime(value[resetKey]));
}

function planOf(value: unknown): string | null {
  return typeof value === "string" && value !== "" ? value : null;
}

/** Undefined when Codex was never signed in here; null when signed in some way without tokens. */
async function readCodexTokens(home: string): Promise<CodexTokens | null | undefined> {
  let text: string;
  try {
    text = await readFile(join(home, "auth.json"), "utf8");
  } catch {
    return undefined;
  }
  try {
    const tokens: unknown = (JSON.parse(text) as Record<string, unknown>)["tokens"];
    if (!isRecord(tokens) || typeof tokens["access_token"] !== "string") return null;
    const accountId = tokens["account_id"];
    return { accessToken: tokens["access_token"], accountId: typeof accountId === "string" ? accountId : null };
  } catch {
    return null;
  }
}

