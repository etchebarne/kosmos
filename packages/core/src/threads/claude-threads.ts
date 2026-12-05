import { readdir, stat } from "node:fs/promises";
import { basename, join } from "node:path";
import { claudeConfigDir } from "../agents/claude.ts";
import { readHead, readTail } from "../host/file-window.ts";
import { claudeRunning } from "./claude-running.ts";
import { type NativeThread, type ThreadSource, titleFromPrompt, UNTITLED } from "./native-thread.ts";

/** Enough of a transcript's start to hold its directory and first prompt in almost every session. */
const HEAD_BYTES = 1024 * 1024;
/** For sessions that open with something huge, such as pasted images; read once, then cached. */
const LONG_HEAD_BYTES = 32 * 1024 * 1024;
/** Claude writes its title records after every turn, so the latest one is near the end. */
const TAIL_BYTES = 256 * 1024;

/** Claude Code's sessions: one `.jsonl` transcript per session under `projects/<folder>/`. */
export const claudeThreads: ThreadSource = {
  agent: "claude",
  async list({ env, cache }) {
    const projects = join(claudeConfigDir(env), "projects");
    const files = await transcriptFiles(projects);
    const seen = new Set<string>();
    const threads: NativeThread[] = [];
    for (const path of files) {
      const info = await stat(path).catch(() => null);
      if (!info) continue;
      seen.add(path);
      let thread = cache.get(path, info.size, info.mtimeMs);
      if (thread === undefined) {
        thread = await readTranscript(path, info.size, info.mtimeMs).catch(() => null);
        cache.set(path, info.size, info.mtimeMs, thread);
      }
      if (thread) threads.push(thread);
    }
    cache.prune(`${projects}/`, seen);
    return threads;
  },
  running: claudeRunning,
};

/** Top-level transcripts only: subagents keep theirs in folders beside them. */
async function transcriptFiles(projects: string): Promise<string[]> {
  const folders = await readdir(projects, { withFileTypes: true }).catch(() => []);
  const lists = await Promise.all(
    folders
      .filter((folder) => folder.isDirectory())
      .map(async (folder) => {
        const entries = await readdir(join(projects, folder.name), { withFileTypes: true }).catch(() => []);
        return entries
          .filter((entry) => entry.isFile() && entry.name.endsWith(".jsonl"))
          .map((entry) => join(projects, folder.name, entry.name));
      }),
  );
  return lists.flat();
}

/** Sessions are filed by the folder they ran in, under a name only Claude Code knows how to derive. */
export async function claudeTranscriptPath(configDir: string, sessionId: string): Promise<string | null> {
  const projects = join(configDir, "projects");
  const folders = await readdir(projects, { withFileTypes: true }).catch(() => []);
  for (const folder of folders.filter((entry) => entry.isDirectory())) {
    const files = await readdir(join(projects, folder.name)).catch((): string[] => []);
    if (files.includes(`${sessionId}.jsonl`)) return join(projects, folder.name, `${sessionId}.jsonl`);
  }
  return null;
}

async function readTranscript(path: string, size: number, mtimeMs: number): Promise<NativeThread | null> {
  const head =
    parseClaudeHead(await readHead(path, HEAD_BYTES)) ??
    (size > HEAD_BYTES ? parseClaudeHead(await readHead(path, Math.min(size, LONG_HEAD_BYTES))) : null);
  if (!head) return null;
  const tail = size > HEAD_BYTES ? await readTail(path, TAIL_BYTES, size) : "";
  const title = latestClaudeTitle(tail) ?? head.title ?? head.prompt ?? UNTITLED;
  return {
    nativeId: head.sessionId ?? basename(path, ".jsonl"),
    title,
    cwd: head.cwd,
    branch: head.branch,
    createdAt: head.createdAt ?? mtimeMs,
    updatedAt: mtimeMs,
  };
}

interface ClaudeHead {
  readonly sessionId: string | null;
  readonly cwd: string;
  readonly branch: string | null;
  readonly createdAt: number | null;
  /** A title already given within the head. */
  readonly title: string | null;
  readonly prompt: string | null;
}

/** The session's directory and first real prompt; null for a transcript with no conversation in it. */
export function parseClaudeHead(text: string): ClaudeHead | null {
  let sessionId: string | null = null;
  let cwd: string | null = null;
  let branch: string | null = null;
  let createdAt: number | null = null;
  let prompt: string | null = null;
  for (const record of jsonLines(text)) {
    if (typeof record["sessionId"] === "string") sessionId ??= record["sessionId"];
    if (typeof record["cwd"] === "string") cwd ??= record["cwd"];
    if (typeof record["gitBranch"] === "string" && record["gitBranch"] !== "") branch ??= record["gitBranch"];
    if (typeof record["timestamp"] === "string") createdAt ??= Date.parse(record["timestamp"]) || null;
    if (prompt === null && isConversationTurn(record, "user")) prompt = promptText(record);
  }
  if (cwd === null || prompt === null) return null;
  return { sessionId, cwd, branch, createdAt, title: latestClaudeTitle(text), prompt: titleFromPrompt(prompt) };
}

/** A name the user gave the session wins over the one Claude generated; the latest of each counts. */
export function latestClaudeTitle(text: string): string | null {
  let custom: string | null = null;
  let generated: string | null = null;
  for (const record of jsonLines(text)) {
    if (record["type"] === "custom-title" && typeof record["customTitle"] === "string") custom = record["customTitle"].trim() || null;
    if (record["type"] === "ai-title" && typeof record["aiTitle"] === "string") generated = record["aiTitle"].trim() || generated;
  }
  return custom ?? generated;
}

function isConversationTurn(record: Record<string, unknown>, type: "user"): boolean {
  return record["type"] === type && !record["isMeta"] && !record["isSidechain"] && !record["isCompactSummary"];
}

/** What the user typed, without the wrappers Claude adds around commands and their output. */
function promptText(record: Record<string, unknown>): string | null {
  const message = record["message"];
  const content = typeof message === "object" && message !== null ? (message as { content?: unknown }).content : undefined;
  const text =
    typeof content === "string"
      ? content
      : Array.isArray(content)
        ? content
            .filter((block): block is { type: "text"; text: string } => block?.type === "text" && typeof block.text === "string")
            .map((block) => block.text)
            .join("\n")
        : "";
  return cleanPrompt(text);
}

export function cleanPrompt(text: string): string | null {
  const trimmed = text.trim();
  if (trimmed === "" || trimmed.startsWith("[Request interrupted")) return null;
  if (/^<(local-command-(stdout|stderr|caveat)|bash-(stdout|stderr)|task-notification)>/.test(trimmed)) return null;
  const command = /<command-name>([^<]*)<\/command-name>/.exec(trimmed)?.[1];
  if (command) {
    const args = /<command-args>([^<]*)<\/command-args>/.exec(trimmed)?.[1]?.trim();
    return args ? `${command} ${args}` : command;
  }
  const bash = /<bash-input>([\s\S]*?)<\/bash-input>/.exec(trimmed)?.[1];
  return bash !== undefined ? `!${bash}` : trimmed;
}

/** Each whole JSON line; a line cut off at the window's edge is skipped. */
export function* jsonLines(text: string): Generator<Record<string, unknown>> {
  for (const line of text.split("\n")) {
    if (!line.startsWith("{")) continue;
    try {
      const value: unknown = JSON.parse(line);
      if (typeof value === "object" && value !== null) yield value as Record<string, unknown>;
    } catch {
      // Cut off by the window; the rest of the file still counts.
    }
  }
}
