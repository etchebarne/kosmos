import type { ForecastedWindow, UsageForecast, UsageWindow } from "@kosmos/contracts";

/** Until this share of a window has passed, a few early requests would extrapolate to nonsense. */
const MIN_ELAPSED_SHARE = 0.1;

/**
 * A straight line from the window's start through the reading: where it ends at the reset, and when
 * it reaches 100% if that comes first. The window is taken to have started one length before its
 * reset, which holds for fixed windows and approximates ones that open on first use.
 */
export function forecastWindow(window: UsageWindow, readAt: number): UsageForecast | null {
  if (window.resetsAt === null) return null;
  const length = window.windowMinutes * 60_000;
  const left = window.resetsAt - readAt;
  const elapsed = length - left;
  if (left <= 0 || elapsed < length * MIN_ELAPSED_SHARE) return null;
  if (window.usedPercent >= 100) return { projectedPercent: 100, exhaustsAt: readAt };
  const ratePerMs = window.usedPercent / elapsed;
  const msToFull = ratePerMs > 0 ? (100 - window.usedPercent) / ratePerMs : Infinity;
  return {
    projectedPercent: Math.min(100, window.usedPercent + ratePerMs * left),
    exhaustsAt: msToFull < left ? Math.round(readAt + msToFull) : null,
  };
}

export function withForecast(window: UsageWindow, readAt: number): ForecastedWindow {
  return { ...window, forecast: forecastWindow(window, readAt) };
}
