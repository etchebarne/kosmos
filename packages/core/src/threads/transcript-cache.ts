import type { DatabaseSync } from "node:sqlite";
import type { NativeThread } from "./native-thread.ts";

/** What each transcript file held when last read, keyed by path and valid while its size and mtime match. */
export interface TranscriptCache {
  /** Undefined when the file changed or was never read; null when it held no thread. */
  get(path: string, size: number, mtimeMs: number): NativeThread | null | undefined;
  set(path: string, size: number, mtimeMs: number, thread: NativeThread | null): void;
  /** Forgets files under `prefix` that weren't seen in the last scan. */
  prune(prefix: string, seen: ReadonlySet<string>): void;
}

export function createTranscriptCache(db: DatabaseSync): TranscriptCache {
  const select = db.prepare("SELECT size, mtime_ms, thread FROM transcript_cache WHERE path = ?");
  const upsert = db.prepare(
    `INSERT INTO transcript_cache (path, size, mtime_ms, thread) VALUES (?, ?, ?, ?)
     ON CONFLICT (path) DO UPDATE SET size = excluded.size, mtime_ms = excluded.mtime_ms, thread = excluded.thread`,
  );
  const under = db.prepare("SELECT path FROM transcript_cache WHERE path LIKE ? ESCAPE '\\'");
  const remove = db.prepare("DELETE FROM transcript_cache WHERE path = ?");
  return {
    get(path, size, mtimeMs) {
      const row = select.get(path) as { size: number; mtime_ms: number; thread: string | null } | undefined;
      if (!row || row.size !== size || row.mtime_ms !== Math.trunc(mtimeMs)) return undefined;
      return row.thread === null ? null : (JSON.parse(row.thread) as NativeThread);
    },
    set(path, size, mtimeMs, thread) {
      upsert.run(path, size, Math.trunc(mtimeMs), thread === null ? null : JSON.stringify(thread));
    },
    prune(prefix, seen) {
      const pattern = `${prefix.replace(/[\\%_]/g, (character) => `\\${character}`)}%`;
      for (const { path } of under.all(pattern) as { path: string }[]) {
        if (!seen.has(path)) remove.run(path);
      }
    },
  };
}
