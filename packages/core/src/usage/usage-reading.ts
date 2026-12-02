import type { AgentId, UsageFailureKind, UsageWindow } from "@kosmos/contracts";
import type { Environment } from "../host/child-environment.ts";
import type { JsonResponse } from "../host/fetch-json.ts";

/** What one read of a provider found. */
export type UsageReading =
  | { readonly status: "ok"; readonly windows: readonly UsageWindow[]; readonly plan: string | null }
  | {
      readonly status: "error" | "unavailable";
      readonly failureKind: UsageFailureKind;
      readonly error: string;
      /** When the provider asked not to be asked again before (unix ms). */
      readonly retryAt?: number | null;
    };

export interface UsageContext {
  /** The agent's name from its definition, for messages. */
  readonly name: string;
  /** The agent's own executable, for providers that ask their CLI. */
  readonly executable: string;
  readonly env: Environment;
  readonly now: number;
}

export interface UsageProvider {
  readonly id: AgentId;
  /** Null when this agent has no usage to read here (OpenCode without a Go plan). */
  read(context: UsageContext): Promise<UsageReading | null>;
}

export const REQUEST_TIMEOUT_MS = 10_000;
const MAX_RETRY_AFTER_MS = 24 * 60 * 60_000;

export function failure(
  status: "error" | "unavailable",
  failureKind: UsageFailureKind,
  error: string,
  retryAfter: number | null = null,
): UsageReading {
  return { status, failureKind, error, retryAt: retryAfter };
}

/** The usual reading of a non-success answer: auth, throttling, the server, or something else. */
export function responseFailure(response: JsonResponse, name: string, now: number): UsageReading {
  if (response.kind === "network") return failure("error", "network", `Couldn't reach ${name}: ${response.message}`);
  const { status } = response;
  if (status === 401 || status === 403) {
    return failure("error", "stale-token", `${name} usage request unauthorized (HTTP ${status})`);
  }
  if (status === 429) {
    return failure("error", "rate-limited", `${name} usage is rate limited right now.`, retryAt(response.retryAfter, now));
  }
  if (status >= 500) return failure("error", "server", `${name} usage is unavailable right now (HTTP ${status})`);
  return failure("error", "unavailable", `${name} usage request failed (HTTP ${status})`);
}

/** `Retry-After` as seconds or an HTTP date, capped so a bad header can't silence a provider for good. */
export function retryAt(header: string | null, now: number): number | null {
  if (!header) return null;
  const seconds = Number(header);
  const at = Number.isFinite(seconds) ? now + seconds * 1000 : Date.parse(header);
  if (!Number.isFinite(at) || at <= now) return null;
  return Math.min(at, now + MAX_RETRY_AFTER_MS);
}

/** Providers send epoch seconds, epoch milliseconds or ISO dates; all become unix ms. */
export function resetTime(value: unknown): number | null {
  if (typeof value === "number" && Number.isFinite(value) && value > 0) return value > 1e11 ? value : value * 1000;
  if (typeof value === "string" && value.trim() !== "") {
    const numeric = Number(value);
    if (Number.isFinite(numeric)) return resetTime(numeric);
    const parsed = Date.parse(value);
    return Number.isFinite(parsed) ? parsed : null;
  }
  return null;
}

export function usageWindow(usedPercent: number, windowMinutes: number, resetsAt: number | null): UsageWindow {
  return { usedPercent: Math.min(100, Math.max(0, usedPercent)), windowMinutes: Math.max(1, Math.round(windowMinutes)), resetsAt };
}

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function finiteNumber(value: unknown): number | null {
  const number = typeof value === "string" ? Number(value) : value;
  return typeof number === "number" && Number.isFinite(number) ? number : null;
}
