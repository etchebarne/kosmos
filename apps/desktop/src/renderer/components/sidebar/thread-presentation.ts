import type { ThreadSummary } from "@kosmos/contracts";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

export interface ThreadSections {
  readonly active: ThreadSummary[];
  readonly settled: ThreadSummary[];
}

/** Splits threads (already newest first) into active and settled, keeping their order. */
export function sectionThreads(threads: readonly ThreadSummary[]): ThreadSections {
  const active: ThreadSummary[] = [];
  const settled: ThreadSummary[] = [];
  for (const thread of threads) (thread.settled ? settled : active).push(thread);
  return { active, settled };
}

/** Matches every word of the query against the title, project and branch, ignoring case. */
export function matchesQuery(thread: ThreadSummary, query: string): boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return true;
  const haystack = [thread.title, thread.project?.name ?? "", thread.branch ?? ""].join(" ").toLowerCase();
  return words.every((word) => haystack.includes(word));
}

/** Compact age: now, 5m, 3h, 2d, 3w, 4mo, 1y. */
export function formatAge(at: number, now: number): string {
  const elapsed = Math.max(0, now - at);
  if (elapsed < MINUTE) return "now";
  if (elapsed < HOUR) return `${Math.floor(elapsed / MINUTE)}m`;
  if (elapsed < DAY) return `${Math.floor(elapsed / HOUR)}h`;
  if (elapsed < 7 * DAY) return `${Math.floor(elapsed / DAY)}d`;
  if (elapsed < 30 * DAY) return `${Math.floor(elapsed / (7 * DAY))}w`;
  if (elapsed < 365 * DAY) return `${Math.floor(elapsed / (30 * DAY))}mo`;
  return `${Math.floor(elapsed / (365 * DAY))}y`;
}
