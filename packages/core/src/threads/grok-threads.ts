import { readdir, readFile, stat } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import { readHead } from "../host/file-window.ts";
import { readForeignDatabase } from "../storage/foreign-database.ts";
import { type NativeThread, type ThreadSource, titleFromPrompt, UNTITLED } from "./native-thread.ts";

const HISTORY_HEAD_BYTES = 256 * 1024;

/** Grok Build's sessions: `sessions/<encoded cwd>/<id>/`, titled in its search index. */
export const grokThreads: ThreadSource = {
  agent: "grok",
  async list({ env, cache }) {
    const sessions = join(env["GROK_HOME"] || join(homedir(), ".grok"), "sessions");
    const titles = searchTitles(join(sessions, "session_search.sqlite"));
    const seen = new Set<string>();
    const threads: NativeThread[] = [];
    for (const directory of await sessionDirectories(sessions)) {
      const summaryPath = join(directory, "summary.json");
      const info = await stat(summaryPath).catch(() => null);
      if (!info) continue;
      seen.add(summaryPath);
      let thread = cache.get(summaryPath, info.size, info.mtimeMs);
      if (thread === undefined) {
        thread = await readSession(directory).catch(() => null);
        cache.set(summaryPath, info.size, info.mtimeMs, thread);
      }
      // The index titles sessions after the fact, so its title is looked up on every scan.
      if (thread) threads.push({ ...thread, title: titles.get(thread.nativeId) || thread.title });
    }
    cache.prune(`${sessions}/`, seen);
    return threads;
  },
};

async function sessionDirectories(sessions: string): Promise<string[]> {
  const folders = await readdir(sessions, { withFileTypes: true }).catch(() => []);
  const lists = await Promise.all(
    folders
      .filter((folder) => folder.isDirectory())
      .map(async (folder) => {
        const entries = await readdir(join(sessions, folder.name), { withFileTypes: true }).catch(() => []);
        return entries.filter((entry) => entry.isDirectory()).map((entry) => join(sessions, folder.name, entry.name));
      }),
  );
  return lists.flat();
}

function searchTitles(path: string): Map<string, string> {
  const rows = readForeignDatabase(path, (db) => db.prepare("SELECT session_id, title FROM session_docs").all() as { session_id: string; title: string }[]);
  return new Map((rows ?? []).filter((row) => row.title.trim() !== "").map((row) => [row.session_id, row.title.trim()]));
}

/** Null for a session nobody prompted: Grok opens one even for a command that only lists models. */
async function readSession(directory: string): Promise<NativeThread | null> {
  const summary = JSON.parse(await readFile(join(directory, "summary.json"), "utf8")) as Record<string, unknown>;
  const info = summary["info"] as { id?: unknown; cwd?: unknown } | undefined;
  if (typeof info?.id !== "string" || typeof info.cwd !== "string") return null;
  const prompt = firstGrokPrompt(await readHead(join(directory, "chat_history.jsonl"), HISTORY_HEAD_BYTES).catch(() => ""));
  if (prompt === null) return null;
  const createdAt = Date.parse(String(summary["created_at"]));
  const updatedAt = Date.parse(String(summary["last_active_at"] ?? summary["updated_at"]));
  return {
    nativeId: info.id,
    title: titleFromPrompt(prompt) ?? UNTITLED,
    cwd: info.cwd,
    branch: null,
    createdAt: createdAt || updatedAt,
    updatedAt: updatedAt || createdAt,
  };
}

/**
 * The first prompt the user typed: the first user turn Grok didn't add itself (`synthetic_reason`)
 * that carries a `<user_query>`. Tools that drive Grok wrap the request in their own instructions,
 * leaving it in a `<user_request>`; otherwise leading `<tag>…</tag>` blocks are those instructions.
 */
export function firstGrokPrompt(history: string): string | null {
  for (const line of history.split("\n")) {
    if (!line.includes("<user_query>")) continue;
    let record: { type?: unknown; content?: unknown; synthetic_reason?: unknown };
    try {
      record = JSON.parse(line);
    } catch {
      continue;
    }
    if (record.type !== "user" || record.synthetic_reason !== undefined) continue;
    const text = Array.isArray(record.content)
      ? record.content.map((block: { text?: unknown }) => (typeof block.text === "string" ? block.text : "")).join("\n")
      : String(record.content ?? "");
    const query = /<user_query>([\s\S]*?)(<\/user_query>|$)/.exec(text)?.[1] ?? "";
    const request = /<user_request>([\s\S]*?)<\/user_request>/.exec(query)?.[1];
    const typed = (request ?? query.replace(/^\s*(<([a-z_][\w-]*)[^>]*>[\s\S]*?<\/\2>\s*)+/i, "")).trim();
    if (typed) return typed;
  }
  return null;
}
