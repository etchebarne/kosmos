import type { DatabaseSync } from "node:sqlite";
import { transaction } from "./transaction.ts";

/**
 * The schema's history, oldest first. A migration's position is its version, so entries are only
 * ever appended: editing or reordering one would leave existing databases on a different schema.
 */
export const migrations: readonly string[] = [
  `CREATE TABLE app_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
  ) STRICT`,
  // One row per setting, keyed `section.name`, holding its JSON value.
  `CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
  ) STRICT`,
  // What a transcript file held when last read, so a rescan reads only files that changed.
  // `thread` is null for files that hold no conversation worth listing.
  `CREATE TABLE transcript_cache (
    path TEXT PRIMARY KEY,
    size INTEGER NOT NULL,
    mtime_ms INTEGER NOT NULL,
    thread TEXT
  ) STRICT`,
  // The last time someone settled or un-settled a thread by hand; it wins over the default.
  `CREATE TABLE thread_settlement (
    thread_id TEXT PRIMARY KEY,
    settled INTEGER NOT NULL CHECK (settled IN (0, 1)),
    changed_at INTEGER NOT NULL
  ) STRICT`,
  // Folders the user added to start threads in.
  `CREATE TABLE projects (
    path TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    added_at INTEGER NOT NULL
  ) STRICT`,
  // Threads with a turn running or messages queued, so a server that stops mid-work leaves a trace.
  // `cut_at` is set on a turn found still running at the next start; `waiting` is a JSON array.
  `CREATE TABLE turn_journal (
    thread_id TEXT PRIMARY KEY,
    running INTEGER NOT NULL CHECK (running IN (0, 1)),
    cut_at INTEGER,
    waiting TEXT NOT NULL
  ) STRICT`,
  // Projects became workspaces: a folder with tabs, in the order of the window's workspace tabs.
  // `layout` is the JSON of its panes and tabs, null until it's first laid out.
  `CREATE TABLE workspaces (
    path TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    position INTEGER NOT NULL,
    layout TEXT
  ) STRICT;
  INSERT INTO workspaces (path, name, position, layout)
    SELECT path, name, row_number() OVER (ORDER BY added_at DESC, path) - 1, NULL FROM projects;
  DROP TABLE projects`,
];

/** Brings the database up to the latest version. Each migration commits on its own, or not at all. */
export function migrate(db: DatabaseSync, steps: readonly string[] = migrations): void {
  const current = schemaVersion(db);
  if (current > steps.length) {
    throw new Error(`The database is from a newer Kosmos (schema ${current}, this one knows ${steps.length}).`);
  }
  for (const [index, sql] of steps.entries()) {
    if (index < current) continue;
    transaction(db, () => {
      db.exec(sql);
      db.exec(`PRAGMA user_version = ${index + 1}`);
    });
  }
}

export function schemaVersion(db: DatabaseSync): number {
  const row = db.prepare("PRAGMA user_version").get() as { user_version: number };
  return row.user_version;
}
