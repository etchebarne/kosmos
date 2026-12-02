import { homedir } from "node:os";
import { join } from "node:path";
import { readForeignDatabase } from "../storage/foreign-database.ts";
import { type ThreadSource, UNTITLED } from "./native-thread.ts";

interface OpenCodeSessionRow {
  id: string;
  title: string | null;
  directory: string;
  time_created: number;
  time_updated: number;
}

/**
 * Top-level sessions that hold more than model switches: OpenCode records a session even for a
 * command that only lists models, and those have nothing to show.
 */
const QUERY = `SELECT s.id, s.title, s.directory, s.time_created, s.time_updated FROM session_v2 s
  WHERE s.parent_id IS NULL AND s.time_archived IS NULL
    AND EXISTS (SELECT 1 FROM session_message m WHERE m.session_id = s.id AND m.type <> 'model-switched')`;

export const opencodeThreads: ThreadSource = {
  agent: "opencode",
  async list({ env }) {
    const dataHome = env["XDG_DATA_HOME"] || join(homedir(), ".local", "share");
    const rows = readForeignDatabase(join(dataHome, "opencode", "opencode.db"), (db) => db.prepare(QUERY).all() as unknown as OpenCodeSessionRow[]);
    return (rows ?? []).map((row) => ({
      nativeId: row.id,
      title: row.title?.trim() || UNTITLED,
      cwd: row.directory,
      branch: null,
      createdAt: row.time_created,
      updatedAt: row.time_updated,
    }));
  },
};
