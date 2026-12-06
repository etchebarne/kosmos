import type { CompactionItem } from "@kosmos/contracts";

/** A path as read from the thread's folder: relative inside it, `~` under home, whole otherwise. */
export function displayPath(path: string, cwd: string): string {
  if (path === cwd) return ".";
  if (path.startsWith(`${cwd}/`)) return path.slice(cwd.length + 1);
  return path.replace(/^\/(?:home|Users)\/[^/]+/, "~");
}

/** How long something took: `3.4s`, `45s`, `2m 5s`, `1h 3m`. */
export function formatDuration(ms: number): string {
  if (ms < 9_950) return `${Math.max(0.1, ms / 1000).toFixed(1)}s`;
  const seconds = Math.round(ms / 1000);
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ${seconds % 60}s`;
  return `${Math.floor(minutes / 60)}h ${minutes % 60}m`;
}

/** A running clock: whole seconds until a minute, then as any duration. */
export function formatElapsed(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  return seconds < 60 ? `${seconds}s` : formatDuration(seconds * 1000);
}

const TIME = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });
const DATE = new Intl.DateTimeFormat(undefined, { day: "numeric", month: "short", year: "numeric" });
const DAY_MS = 24 * 60 * 60_000;

/** When something was said: the time today, `yesterday at` the day before, the date before that. */
export function formatTimestamp(at: number, now: number): string {
  const time = TIME.format(at);
  const daysAgo = Math.round((startOfDay(now) - startOfDay(at)) / DAY_MS);
  if (daysAgo <= 0) return time;
  return daysAgo === 1 ? `yesterday at ${time}` : `${DATE.format(at)}, ${time}`;
}

function startOfDay(at: number): number {
  return new Date(at).setHours(0, 0, 0, 0);
}

/** `950`, `12k`, `1.2M`. */
export function formatTokens(tokens: number): string {
  if (tokens < 1_000) return String(tokens);
  if (tokens < 1_000_000) return `${Math.round(tokens / 1_000)}k`;
  return `${(tokens / 1_000_000).toFixed(1)}M`;
}

/** A long file name cut in the middle, so its start and its extension both stay readable. */
export function middleTruncate(name: string, max = 36): string {
  const characters = Array.from(name);
  if (characters.length <= max) return name;
  const tail = Math.min(14, Math.floor((max - 1) / 2));
  return `${characters.slice(0, max - 1 - tail).join("")}…${characters.slice(-tail).join("")}`;
}

/** A file's size the way file managers put it: 940 B, 11 KB, 2.4 MB. */
export function formatFileSize(bytes: number): string {
  if (bytes < 1_000) return `${bytes} B`;
  if (bytes < 1_000_000) return `${Math.round(bytes / 1_000)} KB`;
  return `${(bytes / 1_000_000).toFixed(1)} MB`;
}

/** A compaction in one line: where it stands, and the context it went from and to when the agent said. */
export function compactionLabel(item: CompactionItem): string {
  if (item.status === "running") return "Compacting context";
  if (item.status === "completed") return `Context compacted${item.trigger === "idle" ? " while idle" : ""}${compactedSizes(item)}`;
  const ending = item.status === "failed" ? "Context compaction failed" : "Context compaction stopped";
  return item.detail ? `${ending} · ${item.detail}` : ending;
}

function compactedSizes({ before, after }: CompactionItem): string {
  if (before === null) return "";
  return after === null ? ` from ${formatTokens(before)} tokens` : ` ${formatTokens(before)} → ${formatTokens(after)} tokens`;
}
