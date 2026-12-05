import type { ChatState, ThreadSummary } from "@kosmos/contracts";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** What a thread is doing now, worth showing wherever it's named. */
export type ThreadActivity = "waiting" | "working" | null;

/**
 * Waiting when the agent asks the user something, working while a turn runs here or in another app.
 * An open conversation's own state knows first; the index says it for threads never opened here.
 */
export function threadActivity(thread: ThreadSummary | undefined, chat: ChatState | undefined): ThreadActivity {
  if (chat && chat.requests.length > 0) return "waiting";
  if (chat?.status === "running" || thread?.running) return "working";
  return null;
}

/** Whether the thread ran in that folder or anywhere inside it. */
export function inFolder(thread: ThreadSummary, folder: string): boolean {
  if (thread.project?.path === folder) return true;
  return thread.cwd === folder || thread.cwd.startsWith(folder.endsWith("/") ? folder : `${folder}/`);
}

/**
 * The threads to offer for resuming, from threads already newest first: those matching the query,
 * in the folder when one is given, active ones ahead of settled ones.
 */
export function pickableThreads(threads: readonly ThreadSummary[], folder: string | null, query: string): ThreadSummary[] {
  const matching = threads.filter((thread) => (folder === null || inFolder(thread, folder)) && matchesQuery(thread, query));
  return [...matching.filter((thread) => !thread.settled), ...matching.filter((thread) => thread.settled)];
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
