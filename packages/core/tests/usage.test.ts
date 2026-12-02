import { describe, expect, test } from "vitest";
import { claudePlan, parseClaudeCredentials, parseClaudeUsage } from "../src/usage/claude-usage.ts";
import { answerTo } from "../src/usage/codex-app-server.ts";
import { parseCodexBackendUsage, parseCodexRateLimits } from "../src/usage/codex-usage.ts";
import { parseGrokAuth, parseGrokBilling } from "../src/usage/grok-usage.ts";
import { parseOpenCodeGoUsage } from "../src/usage/opencode-usage.ts";
import { resetTime, retryAt, type UsageProvider, type UsageReading } from "../src/usage/usage-reading.ts";
import { applyReading, isDue, MIN_REFETCH_MS, type ProviderEntry, retryDelay } from "../src/usage/usage-service.ts";

const HOUR = 60 * 60_000;

describe("provider responses", () => {
  test("Claude: five-hour and weekly windows, utilization already in percent", () => {
    const body = {
      five_hour: { utilization: 8, resets_at: "2026-12-01T21:49:59.710856+00:00" },
      seven_day: { utilization: 112, resets_at: "2026-12-03T13:59:59Z" },
      seven_day_opus: null,
    };
    expect(parseClaudeUsage(body)).toEqual([
      { usedPercent: 8, windowMinutes: 300, resetsAt: Date.parse("2026-12-01T21:49:59.710Z") },
      { usedPercent: 100, windowMinutes: 10_080, resetsAt: Date.parse("2026-12-03T13:59:59Z") },
    ]);
    expect(parseClaudeUsage({ five_hour: null })).toEqual([]);
    expect(parseClaudeUsage("nope")).toBeNull();
  });

  test("Claude: Max plans take their multiplier from the rate-limit tier", () => {
    expect(claudePlan("max", "default_claude_max_20x")).toBe("max_20x");
    expect(claudePlan("max", "default_claude_max_5x")).toBe("max_5x");
    expect(claudePlan("pro", "default_claude_ai")).toBe("pro");
    expect(claudePlan(undefined, "x")).toBeNull();
    const credentials = parseClaudeCredentials(
      JSON.stringify({ claudeAiOauth: { accessToken: "t", expiresAt: 5, subscriptionType: "max", rateLimitTier: "default_claude_max_20x" } }),
    );
    expect(credentials).toEqual({ accessToken: "t", expiresAt: 5, plan: "max_20x" });
    expect(parseClaudeCredentials(JSON.stringify({ mcpOAuth: {} }))).toBeNull();
  });

  test("Codex app server: minutes and epoch seconds; a member cap only without time windows", () => {
    const result = {
      rateLimits: {
        primary: { usedPercent: 12, windowDurationMins: 300, resetsAt: 1_798_739_607 },
        secondary: { usedPercent: 40, windowDurationMins: 10_080, resetsAt: 1_798_739_700 },
        planType: "plus",
      },
    };
    expect(parseCodexRateLimits(result)).toEqual({
      windows: [
        { usedPercent: 12, windowMinutes: 300, resetsAt: 1_798_739_607_000 },
        { usedPercent: 40, windowMinutes: 10_080, resetsAt: 1_798_739_700_000 },
      ],
      plan: "plus",
    });
    expect(
      parseCodexRateLimits({ rateLimits: { primary: null, individualLimit: { remainingPercent: 75, resetsAt: 10 } } }),
    ).toEqual({ windows: [{ usedPercent: 25, windowMinutes: 43_200, resetsAt: 10_000 }], plan: null });
  });

  test("Codex backend: windows in seconds, rounded up to minutes", () => {
    const body = {
      plan_type: "free",
      rate_limit: { primary_window: { used_percent: 0, limit_window_seconds: 2_592_000, reset_at: 1_798_739_596 }, secondary_window: null },
    };
    expect(parseCodexBackendUsage(body)).toEqual({
      windows: [{ usedPercent: 0, windowMinutes: 43_200, resetsAt: 1_798_739_596_000 }],
      plan: "free",
    });
  });

  test("Codex app server: only the reply to the request counts", () => {
    expect(answerTo(2, '{"id":1,"result":{}}')).toBeNull();
    expect(answerTo(2, "not json")).toBeNull();
    expect(answerTo(2, '{"id":2,"result":{"a":1}}')).toEqual({ kind: "result", result: { a: 1 } });
    expect(answerTo(2, '{"id":2,"error":{"message":"nope"}}')).toEqual({ kind: "failed", message: "nope" });
  });

  test("Grok: the weekly credit percentage, else monthly spend over the limit", () => {
    const weekly = { config: { currentPeriod: { end: "2026-12-08T03:06:49.801+00:00" }, creditUsagePercent: 3 } };
    expect(parseGrokBilling(weekly)).toEqual([
      { usedPercent: 3, windowMinutes: 10_080, resetsAt: Date.parse("2026-12-08T03:06:49.801Z") },
    ]);
    const monthly = { used: { val: "5" }, monthlyLimit: { val: 20 }, billingPeriodEnd: "2026-12-31T00:00:00Z" };
    expect(parseGrokBilling(monthly)).toEqual([
      { usedPercent: 25, windowMinutes: 43_200, resetsAt: Date.parse("2026-12-31T00:00:00Z") },
    ]);
    expect(parseGrokBilling({ config: {} })).toBeNull();
  });

  test("Grok: the x.ai sign-in is picked from the issuer-keyed file", () => {
    const text = JSON.stringify({
      "https://other.example": { key: "no" },
      "https://auth.x.ai::abc": { key: "k", user_id: "u", expires_at: "2026-12-01T22:58:16.455565949Z" },
    });
    expect(parseGrokAuth(text)).toEqual({ key: "k", userId: "u", expiresAt: Date.parse("2026-12-01T22:58:16.455Z") });
    expect(parseGrokAuth("{}")).toBeNull();
  });

  test("OpenCode Go: rolling, weekly and monthly windows", () => {
    const body = { usage: { rolling: { percent: 10, resetsAt: "2026-12-01T00:00:00Z" }, monthly: { percent: 50, resetsAt: null } } };
    expect(parseOpenCodeGoUsage(body)).toEqual([
      { usedPercent: 10, windowMinutes: 300, resetsAt: Date.parse("2026-12-01T00:00:00Z") },
      { usedPercent: 50, windowMinutes: 43_200, resetsAt: null },
    ]);
  });

  test("reset times arrive as seconds, milliseconds or dates", () => {
    expect(resetTime(1_798_739_596)).toBe(1_798_739_596_000);
    expect(resetTime(1_798_739_596_000)).toBe(1_798_739_596_000);
    expect(resetTime("1798739596")).toBe(1_798_739_596_000);
    expect(resetTime("2026-12-01T00:00:00Z")).toBe(Date.parse("2026-12-01T00:00:00Z"));
    expect(resetTime(null)).toBeNull();
    expect(resetTime("soon")).toBeNull();
  });

  test("Retry-After is honored, but never for more than a day", () => {
    expect(retryAt("120", 1_000)).toBe(121_000);
    expect(retryAt("99999999", 0)).toBe(24 * HOUR);
    expect(retryAt("garbage", 0)).toBeNull();
    expect(retryAt(null, 0)).toBeNull();
  });
});

describe("refresh policy", () => {
  const provider: UsageProvider = { id: "claude", read: async () => null };
  const entry = (): ProviderEntry => ({
    provider,
    usage: null,
    lastAttemptAt: null,
    lastSuccessAt: null,
    failureStreak: 0,
    retryAt: null,
    reading: false,
  });
  const ok = (usedPercent: number, resetsAt: number | null): UsageReading => ({
    status: "ok",
    windows: [{ usedPercent, windowMinutes: 300, resetsAt }],
    plan: "pro",
  });
  const failed = (failureKind: "network" | "stale-token" | "rate-limited", retry: number | null = null): UsageReading => ({
    status: "error",
    failureKind,
    error: "x",
    retryAt: retry,
  });

  test("failed reads retry after 30 s, doubling to a 15 min cap", () => {
    expect([1, 2, 3, 6, 8].map(retryDelay)).toEqual([30_000, 60_000, 120_000, 900_000, 900_000]);
  });

  test("a good reading waits out the interval; a failing one backs off; Retry-After holds", () => {
    const e = entry();
    expect(isDue(e, 0, MIN_REFETCH_MS)).toBe(true);
    applyReading(e, ok(10, null), 0);
    expect(isDue(e, MIN_REFETCH_MS - 1, MIN_REFETCH_MS)).toBe(false);
    expect(isDue(e, MIN_REFETCH_MS, MIN_REFETCH_MS)).toBe(true);
    applyReading(e, failed("network"), 1_000);
    expect(isDue(e, 1_000 + 29_999, MIN_REFETCH_MS)).toBe(false);
    expect(isDue(e, 1_000 + 30_000, MIN_REFETCH_MS)).toBe(true);
    applyReading(e, failed("rate-limited", 10 * HOUR), 2_000);
    expect(isDue(e, 9 * HOUR, MIN_REFETCH_MS)).toBe(false);
    expect(isDue(e, 10 * HOUR, MIN_REFETCH_MS)).toBe(true);
    e.reading = true;
    expect(isDue(e, 11 * HOUR, MIN_REFETCH_MS)).toBe(false);
  });

  test("failures keep recent windows, longer for ones that heal themselves, and drop ones that reset", () => {
    const e = entry();
    applyReading(e, ok(40, 3 * HOUR), 0);
    applyReading(e, failed("network"), 20 * 60_000);
    expect(e.usage).toMatchObject({ status: "error", plan: "pro", failureKind: "network", windows: [{ usedPercent: 40 }] });
    applyReading(e, failed("network"), 31 * 60_000);
    expect(e.usage?.windows).toEqual([]);

    const healing = entry();
    applyReading(healing, ok(40, 3 * HOUR), 0);
    applyReading(healing, failed("stale-token"), 2 * HOUR);
    expect(healing.usage?.windows).toHaveLength(1);
    applyReading(healing, failed("stale-token"), 3 * HOUR);
    expect(healing.usage?.windows).toEqual([]);
  });

  test("unavailable clears the windows; no usage to read removes the provider", () => {
    const e = entry();
    applyReading(e, ok(40, null), 0);
    applyReading(e, { status: "unavailable", failureKind: "not-signed-in", error: "Not signed in" }, 1);
    expect(e.usage).toMatchObject({ status: "unavailable", windows: [], failureKind: "not-signed-in" });
    applyReading(e, null, 2);
    expect(e.usage).toBeNull();
  });
});
