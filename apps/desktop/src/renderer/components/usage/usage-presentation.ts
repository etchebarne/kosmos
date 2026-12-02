import type { AgentId, AgentStatus, ForecastedWindow, ProviderUsage } from "@kosmos/contracts";

/** Anthropic renamed Max 5x to Max and Max 20x to Ultra; Claude Code still stores the old tiers. */
const RENAMED_CLAUDE_PLANS: Readonly<Record<string, string>> = { max_5x: "Max", max_20x: "Ultra" };

const MINUTE_MS = 60_000;
const HOUR_MS = 60 * MINUTE_MS;
const DAY_MS = 24 * HOUR_MS;

/** Chips keep the agents' own order whatever the numbers do, so each stays where the eye expects it. */
export function inAgentOrder(providers: readonly ProviderUsage[], agents: readonly AgentStatus[]): ProviderUsage[] {
  const position = (usage: ProviderUsage) => agents.findIndex((agent) => agent.id === usage.provider);
  return providers.toSorted((a, b) => position(a) - position(b));
}

/** Most used first; providers with nothing to show sink to the bottom. */
export function byMostUsed(providers: readonly ProviderUsage[]): ProviderUsage[] {
  return providers.toSorted((a, b) => maxUsed(b) - maxUsed(a));
}

function maxUsed(usage: ProviderUsage): number {
  return Math.max(-1, ...usage.windows.map((window) => window.usedPercent));
}

export function formatPlan(plan: string | null, provider: AgentId): string | null {
  const lower = plan?.trim().toLowerCase();
  // Codex says "unknown" when it can't tell; that's no plan, not a plan named Unknown.
  if (!lower || lower === "unknown") return null;
  const renamed = provider === "claude" ? RENAMED_CLAUDE_PLANS[lower] : undefined;
  if (renamed) return renamed;
  return lower
    .split(/[\s_-]+/)
    .map((word) => (word === "chatgpt" ? "ChatGPT" : word.charAt(0).toUpperCase() + word.slice(1)))
    .join(" ");
}

/** The featured agent: the one the user chose while it has windows, otherwise the most used. */
export function featuredProvider(providers: readonly ProviderUsage[], spotlight: AgentId | null): ProviderUsage | null {
  const candidates = byMostUsed(providers).filter((usage) => usage.windows.length > 0);
  return candidates.find((usage) => usage.provider === spotlight) ?? candidates[0] ?? null;
}

/** The window an agent is shown by: the one the user picked while it still exists, otherwise the most pressing. */
export function shownWindow(usage: ProviderUsage, picked: number | undefined): ForecastedWindow | null {
  return usage.windows.find((window) => window.windowMinutes === picked) ?? pressingWindow(usage);
}

/** The window that stops the agent first: the soonest to run out, then the one ending highest. */
export function pressingWindow(usage: ProviderUsage): ForecastedWindow | null {
  return usage.windows.reduce<ForecastedWindow | null>(
    (pressing, window) => (pressing === null || urgency(window) < urgency(pressing) ? window : pressing),
    null,
  );
}

/** Lower is more pressing: a time to running out beats any projection, and a higher projection beats a lower. */
function urgency(window: ForecastedWindow): number {
  const exhaustsAt = window.forecast?.exhaustsAt;
  if (exhaustsAt != null) return exhaustsAt;
  return Number.MAX_SAFE_INTEGER - (window.forecast?.projectedPercent ?? window.usedPercent);
}

/** Whole percent, clamped, as every number and bar shows it. */
export function wholePercent(value: number): number {
  return Math.round(Math.min(100, Math.max(0, value)));
}

export type Pace =
  | { readonly kind: "reached" }
  | { readonly kind: "runs-out"; readonly inMs: number }
  | { readonly kind: "on-pace"; readonly projectedPercent: number };

/** What the forecast says right now, or null while it's too early in the window to tell. */
export function paceOf(window: ForecastedWindow, now: number): Pace | null {
  if (window.usedPercent >= 100) return { kind: "reached" };
  if (!window.forecast) return null;
  const { exhaustsAt, projectedPercent } = window.forecast;
  if (exhaustsAt !== null) return exhaustsAt <= now ? { kind: "reached" } : { kind: "runs-out", inMs: exhaustsAt - now };
  return { kind: "on-pace", projectedPercent: wholePercent(projectedPercent) };
}

/** A pace's color: red once it runs out, amber when it ends close to the limit. */
export function paceTone(pace: Pace): UsageTone {
  if (pace.kind !== "on-pace") return "urgent";
  return usageTone(pace.projectedPercent);
}

/** Every moment a countdown in these windows changes: each reset, and each forecast running out. */
export function countdownTimes(windows: readonly ForecastedWindow[]): (number | null)[] {
  return windows.flatMap((window) => [window.resetsAt, window.forecast?.exhaustsAt ?? null]);
}

/** A window named by its length, as the roster and chips label it: 5h, wk, 30d. */
export function windowLabel(windowMinutes: number): string {
  if (windowMinutes === 10_080) return "wk";
  if (windowMinutes < 60) return `${windowMinutes}m`;
  if (windowMinutes % 10_080 === 0) return `${windowMinutes / 10_080}wk`;
  if (windowMinutes % 1_440 === 0) return `${windowMinutes / 1_440}d`;
  if (windowMinutes % 60 === 0) return `${windowMinutes / 60}h`;
  return `${windowMinutes}m`;
}

/** The longer name the details card uses. */
export function windowTitle(windowMinutes: number): string {
  if (windowMinutes === 10_080) return "Weekly";
  if (windowMinutes === 43_200) return "Monthly";
  return windowLabel(windowMinutes);
}

/** Whole units, floored: 47m, 3h 54m, 1d 20h; "now" once it's due. */
export function formatResetDuration(ms: number): string {
  if (ms <= 0) return "now";
  const minutes = Math.floor(ms / MINUTE_MS);
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  if (hours >= 24) {
    const days = Math.floor(hours / 24);
    return hours % 24 > 0 ? `${days}d ${hours % 24}h` : `${days}d`;
  }
  return minutes % 60 > 0 ? `${hours}h ${minutes % 60}m` : `${hours}h`;
}


/** When a countdown label next changes: past the next minute, or the next hour once a day or more remains. */
export function nextTickDelay(now: number, resetTimes: readonly number[]): number | null {
  let next: number | null = null;
  for (const resetAt of resetTimes) {
    if (resetAt <= now) continue;
    const remaining = resetAt - now;
    const unit = remaining >= DAY_MS ? HOUR_MS : MINUTE_MS;
    const delay = (remaining % unit) + 1;
    next = next === null ? delay : Math.min(next, delay);
  }
  return next;
}

export type UsageTone = "healthy" | "warning" | "urgent";

/** Always judged on what's used, whichever way the numbers are shown. */
export function usageTone(usedPercent: number): UsageTone {
  if (usedPercent >= 90) return "urgent";
  if (usedPercent >= 80) return "warning";
  return "healthy";
}

/** States that aren't failures to fix: the agent isn't set up, or has no plan with limits. */
export function isNotice(usage: ProviderUsage): boolean {
  return usage.status === "unavailable" || usage.failureKind === "no-subscription";
}

/** Failures the agent clears itself the next time it runs. */
export function isWaitingForAgent(usage: ProviderUsage): boolean {
  return usage.status === "error" && usage.failureKind === "stale-token";
}

/** A word or two for a provider with no windows to show. */
export function statusLabel(usage: ProviderUsage, agentName: string): string {
  if (usage.status === "idle") return "Loading usage…";
  switch (usage.failureKind) {
    case "not-signed-in":
      return "Not signed in";
    case "stale-token":
      return `Updates when ${agentName} runs`;
    case "no-subscription":
      return "No subscription";
    case "rate-limited":
      return "Limited";
    case "network":
      return "Network issue";
    case "unavailable":
      return "Usage unavailable";
    default:
      return usage.status === "error" ? "Refresh failed" : "No usage data";
  }
}
