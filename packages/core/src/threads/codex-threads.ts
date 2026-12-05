import { readdir } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import type { Environment } from "../host/child-environment.ts";
import { readForeignDatabase } from "../storage/foreign-database.ts";
import { codexRunning } from "./codex-running.ts";
import { type NativeThread, type ThreadSource, titleFromPrompt, UNTITLED } from "./native-thread.ts";

interface CodexThreadRow {
  id: string;
  name: string | null;
  title: string;
  first_user_message: string;
  cwd: string;
  git_branch: string | null;
  created_at_ms: number | null;
  created_at: number;
  updated_at_ms: number | null;
  updated_at: number;
}

/** Codex's own thread index. Subagent threads (a JSON `source`) belong to their parent, and archived ones stay hidden. */
const QUERY = `SELECT id, name, title, first_user_message, cwd, git_branch, created_at_ms, created_at, updated_at_ms, updated_at
  FROM threads WHERE archived = 0 AND source NOT LIKE '{%'`;

export const codexThreads: ThreadSource = {
  agent: "codex",
  async list({ env }) {
    const database = await latestStateDatabase(codexHome(env));
    if (!database) return [];
    const rows = readForeignDatabase(database, (db) => db.prepare(QUERY).all() as unknown as CodexThreadRow[]);
    return (rows ?? []).map(codexThread);
  },
  running: codexRunning,
};

export function codexHome(env: Environment): string {
  return env["CODEX_HOME"] || join(homedir(), ".codex");
}

export function codexThread(row: CodexThreadRow): NativeThread {
  return {
    nativeId: row.id,
    // `name` is the title Codex generates; `title` is its first prompt, preamble and all.
    title: row.name?.trim() || titleFromPrompt(stripPreamble(row.first_user_message || row.title)) || UNTITLED,
    cwd: row.cwd,
    branch: row.git_branch || null,
    createdAt: row.created_at_ms ?? row.created_at * 1000,
    updatedAt: row.updated_at_ms ?? row.updated_at * 1000,
  };
}

/** Codex prefixes prompts with context sections (`# Files mentioned by the user:`, `## My request for Codex:`). */
function stripPreamble(prompt: string): string {
  const request = /## My request for Codex:\s*\n([\s\S]*)/.exec(prompt)?.[1];
  if (request) return request;
  return prompt.startsWith("#") ? prompt.replace(/^(#[^\n]*\n(?:[^#][^\n]*\n?)*)+/, "") || prompt : prompt;
}

/** `state_<n>.sqlite`, highest schema generation first. */
export async function latestStateDatabase(home: string): Promise<string | null> {
  const names = await readdir(home).catch(() => []);
  const generations = names
    .map((name) => /^state_(\d+)\.sqlite$/.exec(name))
    .filter((match): match is RegExpExecArray => match !== null)
    .sort((a, b) => Number(b[1]) - Number(a[1]));
  return generations[0] ? join(home, generations[0][0]) : null;
}
