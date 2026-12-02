import { DatabaseSync } from "node:sqlite";

/**
 * Opens another program's SQLite database to read, never to write. A short busy timeout: the
 * owner may be mid-write, and a missed scan is retried, whereas a stalled one holds everything up.
 */
export function readForeignDatabase<T>(path: string, read: (db: DatabaseSync) => T): T | null {
  let db: DatabaseSync | null = null;
  try {
    db = new DatabaseSync(path, { readOnly: true });
    db.exec("PRAGMA busy_timeout = 200");
    return read(db);
  } catch {
    return null;
  } finally {
    db?.close();
  }
}
