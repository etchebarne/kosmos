import type { ForecastedWindow, ProviderUsage } from "@kosmos/contracts";
import { describe, expect, test } from "vitest";
import { featuredProvider, paceOf, shownWindow } from "../src/renderer/components/usage/usage-presentation.ts";

const HOUR = 60 * 60_000;
const limit = (windowMinutes: number, usedPercent: number, forecast: ForecastedWindow["forecast"]): ForecastedWindow => ({
  usedPercent,
  windowMinutes,
  resetsAt: 10 * HOUR,
  forecast,
});
const usage = (provider: ProviderUsage["provider"], windows: ForecastedWindow[]): ProviderUsage => ({
  provider,
  status: "ok",
  windows,
  plan: null,
  error: null,
  failureKind: null,
  updatedAt: 0,
});

describe("which window an agent is shown by", () => {
  const fiveHour = limit(300, 62, { projectedPercent: 100, exhaustsAt: 2 * HOUR });
  const weekly = limit(10_080, 84, { projectedPercent: 100, exhaustsAt: 17 * HOUR });
  const claude = usage("claude", [fiveHour, weekly]);

  test("by default, the one that runs out first, even when another is more used", () => {
    expect(shownWindow(claude, undefined)).toBe(fiveHour);
  });

  test("with nothing running out, the one that ends highest; without forecasts, the most used", () => {
    const calm = usage("codex", [limit(300, 30, { projectedPercent: 40, exhaustsAt: null }), limit(10_080, 20, { projectedPercent: 70, exhaustsAt: null })]);
    expect(shownWindow(calm, undefined)?.windowMinutes).toBe(10_080);
    const early = usage("codex", [limit(300, 30, null), limit(10_080, 20, null)]);
    expect(shownWindow(early, undefined)?.windowMinutes).toBe(300);
  });

  test("the user's pick wins while that window exists", () => {
    expect(shownWindow(claude, 10_080)).toBe(weekly);
    expect(shownWindow(claude, 1_440)).toBe(fiveHour);
  });
});

describe("which agent the card features", () => {
  const gemini = usage("gemini", [limit(1_440, 93, null)]);
  const codex = usage("codex", [limit(300, 23, null)]);
  const waiting = { ...usage("claude", []), status: "error" as const };

  test("the user's choice while it has windows, otherwise the most used", () => {
    expect(featuredProvider([codex, gemini], "codex")).toBe(codex);
    expect(featuredProvider([codex, gemini], null)).toBe(gemini);
    expect(featuredProvider([codex, gemini, waiting], "claude")).toBe(gemini);
    expect(featuredProvider([waiting], null)).toBeNull();
  });
});

describe("pace", () => {
  test("counts down to running out, and says when it already has", () => {
    const running = limit(300, 62, { projectedPercent: 100, exhaustsAt: 2 * HOUR });
    expect(paceOf(running, HOUR)).toEqual({ kind: "runs-out", inMs: HOUR });
    expect(paceOf(running, 2 * HOUR)).toEqual({ kind: "reached" });
    expect(paceOf(limit(300, 100, null), 0)).toEqual({ kind: "reached" });
  });

  test("rounds where it lands, and stays quiet while it's too early to tell", () => {
    expect(paceOf(limit(10_080, 41, { projectedPercent: 58.87, exhaustsAt: null }), 0)).toEqual({ kind: "on-pace", projectedPercent: 59 });
    expect(paceOf(limit(300, 5, null), 0)).toBeNull();
  });
});
