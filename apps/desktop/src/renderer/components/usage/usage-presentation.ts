import type { AgentId, AgentStatus, ProviderUsage, UsageDisplay, UsageWindow } from "@kosmos/contracts";

/** Anthropic renamed Max 5x to Max and Max 20x to Ultra; Claude Code still stores the old tiers. */
const RENAMED_CLAUDE_PLANS: Readonly<Record<string, string>> = { max_5x: "Max", max_20x: "Ultra" };

const MINUTE_MS = 60_000;
const HOUR_MS = 60 * MINUTE_MS;
const DAY_MS = 24 * HOUR_MS;

/** Chips keep the agents' own order whatever the numbers do, so each stays where the eye expects it. */
export function inAgentOrder(providers: readonly ProviderUsage[], agents: readonly AgentStatus[]): ProviderUsage[] {
  const position = (usage: ProviderUsage) => agents.findIndex((agent) => agent.id === usage.provider);
  return [...providers].sort((a, b) => position(a) - position(b));
}

/** Most used first; providers with nothing to show sink to the bottom. */
export function byMostUsed(providers: readonly ProviderUsage[]): ProviderUsage[] {
  return [...providers].sort((a, b) => maxUsed(b) - maxUsed(a));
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

/** The window closest to running out: the one that decides when the agent stops. */
export function tightestWindow(usage: ProviderUsage): UsageWindow | null {
  return usage.windows.reduce<UsageWindow | null>(
    (tightest, window) => (tightest === null || window.usedPercent > tightest.usedPercent ? window : tightest),
    null,
  );
}

/** The percentage as shown: used, or what's left of the rounded used value so the two always add up. */
export function displayedPercent(usedPercent: number, display: UsageDisplay): number {
  const used = Math.round(Math.min(100, Math.max(0, usedPercent)));
  return display === "used" ? used : 100 - used;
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

export function resetsIn(window: UsageWindow, now: number): string | null {
  if (window.resetsAt === null) return null;
  const duration = formatResetDuration(window.resetsAt - now);
  return duration === "now" ? "resets now" : `resets in ${duration}`;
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
