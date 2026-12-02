import type { AgentId, ProviderUsage, ServerEvent, UsageFailureKind, UsageSnapshot } from "@kosmos/contracts";
import type { AgentRuntime } from "../agents/agent-service.ts";
import { agentCatalog } from "../agents/catalog.ts";
import { withForecast } from "./usage-forecast.ts";
import type { UsageProvider, UsageReading } from "./usage-reading.ts";

export const POLL_INTERVAL_MS = 15 * 60_000;
/** The least time between two reads someone didn't ask for, such as one on every focus. */
export const MIN_REFETCH_MS = 5 * 60_000;
const TICK_MS = 30_000;
const FIRST_RETRY_MS = 30_000;
const MAX_RETRY_MS = 15 * 60_000;
const MAX_FAILURE_STREAK = 8;
/** How long the last good windows stay on screen through failed reads. */
const STALE_KEEP_MS = 30 * 60_000;
/** Longer for failures that clear up on their own, such as a token the agent renews when it next runs. */
const LONG_STALE_KEEP_MS = 24 * 60 * 60_000;
const SELF_HEALING: ReadonlySet<UsageFailureKind> = new Set(["rate-limited", "stale-token"]);

export interface UsageService {
  snapshot(): UsageSnapshot;
  /** Reads every provider that is due; `force` reads them all. */
  refresh(force: boolean): void;
  /** Polls only while someone is looking. */
  watch(watching: boolean): void;
  dispose(): void;
}

export interface UsageServiceOptions {
  readonly providers: readonly UsageProvider[];
  /** The installed agent's executable and environment; null when it isn't installed. */
  readonly runtime: (agentId: AgentId) => Promise<AgentRuntime | null>;
  readonly emit: (event: ServerEvent) => void;
  readonly now?: () => number;
}

export interface ProviderEntry {
  readonly provider: UsageProvider;
  /** Null until a read finds this agent installed and with usage to read. */
  usage: ProviderUsage | null;
  lastAttemptAt: number | null;
  lastSuccessAt: number | null;
  failureStreak: number;
  retryAt: number | null;
  reading: boolean;
}

export function createUsageService(options: UsageServiceOptions): UsageService {
  const now = options.now ?? Date.now;
  const entries = options.providers.map(newEntry);
  let timer: ReturnType<typeof setInterval> | null = null;

  const snapshot = (): UsageSnapshot => ({
    providers: shownUsage(entries),
    refreshing: entries.some((entry) => entry.reading),
  });
  const publish = () => options.emit({ name: "usage.changed", payload: snapshot() });

  const read = async (entry: ProviderEntry) => {
    entry.reading = true;
    publish();
    try {
      const runtime = await options.runtime(entry.provider.id);
      const at = now();
      const name = agentCatalog[entry.provider.id].name;
      const reading = runtime ? await entry.provider.read({ ...runtime, name, now: at }).catch(unexpected) : null;
      applyReading(entry, reading, now());
    } finally {
      entry.reading = false;
      publish();
    }
  };

  const refreshDue = (okInterval: number) => {
    const at = now();
    entries.filter((entry) => isDue(entry, at, okInterval)).forEach((entry) => void read(entry));
  };

  return {
    snapshot,
    refresh(force) {
      if (!force) return refreshDue(MIN_REFETCH_MS);
      entries.filter((entry) => !entry.reading).forEach((entry) => void read(entry));
    },
    watch(watching) {
      if (!watching) {
        if (timer) clearInterval(timer);
        timer = null;
        return;
      }
      refreshDue(MIN_REFETCH_MS);
      timer ??= setInterval(() => refreshDue(POLL_INTERVAL_MS), TICK_MS);
    },
    dispose() {
      if (timer) clearInterval(timer);
      timer = null;
    },
  };
}

/** Agents with usage to show; one that isn't signed in has none, and signing in lives with the agents. */
export function shownUsage(entries: readonly ProviderEntry[]): ProviderUsage[] {
  return entries.flatMap(({ usage }) => (usage && usage.failureKind !== "not-signed-in" ? [usage] : []));
}

function newEntry(provider: UsageProvider): ProviderEntry {
  return { provider, usage: null, lastAttemptAt: null, lastSuccessAt: null, failureStreak: 0, retryAt: null, reading: false };
}

/** Whether a provider should be read now, short of a forced refresh. */
export function isDue(entry: ProviderEntry, now: number, okInterval: number): boolean {
  if (entry.reading) return false;
  if (entry.retryAt !== null && now < entry.retryAt) return false;
  if (entry.lastAttemptAt === null) return true;
  const wait = entry.usage?.status === "error" ? retryDelay(entry.failureStreak) : okInterval;
  return now - entry.lastAttemptAt >= wait;
}

/** 30 s after the first failure, doubling up to 15 min. */
export function retryDelay(failureStreak: number): number {
  return Math.min(FIRST_RETRY_MS * 2 ** Math.max(0, failureStreak - 1), MAX_RETRY_MS);
}

export function applyReading(entry: ProviderEntry, reading: UsageReading | null, now: number): void {
  entry.lastAttemptAt = now;
  if (reading === null) {
    entry.usage = null;
    entry.failureStreak = 0;
    return;
  }
  const id = entry.provider.id;
  if (reading.status === "ok") {
    const windows = reading.windows.toSorted((a, b) => a.windowMinutes - b.windowMinutes).map((window) => withForecast(window, now));
    entry.usage = { provider: id, status: "ok", windows, plan: reading.plan, error: null, failureKind: null, updatedAt: now };
    entry.lastSuccessAt = now;
    entry.failureStreak = 0;
    entry.retryAt = null;
    return;
  }
  entry.retryAt = reading.retryAt ?? null;
  if (reading.status === "unavailable") {
    entry.failureStreak = 0;
    entry.usage = { ...emptyUsage(id), status: "unavailable", error: reading.error, failureKind: reading.failureKind };
    return;
  }
  entry.failureStreak = Math.min(entry.failureStreak + 1, MAX_FAILURE_STREAK);
  const previous = entry.usage;
  const keepFor = SELF_HEALING.has(reading.failureKind) ? LONG_STALE_KEEP_MS : STALE_KEEP_MS;
  const keep = previous !== null && entry.lastSuccessAt !== null && now - entry.lastSuccessAt < keepFor;
  entry.usage = {
    ...(keep ? previous : emptyUsage(id)),
    status: "error",
    // A window that has started over no longer says anything about now.
    windows: keep ? previous.windows.filter((window) => window.resetsAt === null || window.resetsAt > now) : [],
    error: reading.error,
    failureKind: reading.failureKind,
  };
}

function emptyUsage(provider: AgentId): ProviderUsage {
  return { provider, status: "idle", windows: [], plan: null, error: null, failureKind: null, updatedAt: null };
}

function unexpected(error: unknown): UsageReading {
  return { status: "error", failureKind: "unavailable", error: error instanceof Error ? error.message : String(error) };
}
