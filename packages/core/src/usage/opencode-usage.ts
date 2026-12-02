import { readFile } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import type { UsageWindow } from "@kosmos/contracts";
import type { Environment } from "../host/child-environment.ts";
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

const USAGE_URL = "https://opencode.ai/zen/go/v1/usage";
const WINDOWS = [
  ["rolling", 300],
  ["weekly", 10_080],
  ["monthly", 43_200],
] as const;

/** OpenCode Go's plan limits. Only Go has limits to read; other OpenCode setups have no row. */
export const opencodeUsage: UsageProvider = {
  id: "opencode",
  async read({ env, name, now }) {
    const key = await readGoKey(env);
    if (!key) return null;
    const response = await fetchJson(USAGE_URL, {
      headers: { Authorization: `Bearer ${key}`, Accept: "application/json" },
      timeoutMs: REQUEST_TIMEOUT_MS,
    });
    if (response.kind === "response" && response.status === 403) {
      return failure("unavailable", "no-subscription", `This ${name} key has no Go subscription.`);
    }
    if (response.kind !== "response" || response.status !== 200) return responseFailure(response, name, now);
    const windows = parseOpenCodeGoUsage(response.body);
    if (!windows) return failure("error", "parse", `${name} sent usage Kosmos couldn't read.`);
    return { status: "ok", windows, plan: "go" };
  },
};

export function parseOpenCodeGoUsage(body: unknown): UsageWindow[] | null {
  const usage = isRecord(body) ? body["usage"] : null;
  if (!isRecord(usage)) return null;
  return WINDOWS.flatMap(([name, minutes]) => {
    const window = usage[name];
    if (!isRecord(window)) return [];
    const percent = finiteNumber(window["percent"]);
    return percent === null ? [] : [usageWindow(percent, minutes, resetTime(window["resetsAt"]))];
  });
}

/** The Go key OpenCode saved at sign-in, else one from the environment. */
async function readGoKey(env: Environment): Promise<string | null> {
  const dataHome = env["XDG_DATA_HOME"] || join(homedir(), ".local", "share");
  try {
    const auth: unknown = JSON.parse(await readFile(join(dataHome, "opencode", "auth.json"), "utf8"));
    const entry = isRecord(auth) ? auth["opencode-go"] : null;
    if (isRecord(entry) && typeof entry["key"] === "string" && entry["key"] !== "") return entry["key"];
  } catch {
    // No saved sign-in; the environment may still have a key.
  }
  return env["OPENCODE_API_KEY"] || null;
}
