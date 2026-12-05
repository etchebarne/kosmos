import { readdir, readFile, stat } from "node:fs/promises";
import { join } from "node:path";
import { claudeConfigDir } from "../agents/claude.ts";
import type { Environment } from "../host/child-environment.ts";
import { descendsFrom, hasProcessTable, processFacts } from "../host/process-table.ts";
import { claudeTranscriptPath } from "./claude-threads.ts";
import type { RunningThread } from "./native-thread.ts";

/** One live Claude Code process, as it records itself under `sessions/<pid>.json`. */
export interface ClaudeProcess {
  readonly sessionId: string;
  readonly pid: number;
  readonly startTime: string;
}

/**
 * The sessions other programs are running a turn on. Every Claude Code process, whoever started
 * it, keeps a record of the session it's on and whether it's busy; the ones Kosmos started itself
 * are left out, since those turns are already its own.
 */
export async function claudeRunning(env: Environment): Promise<RunningThread[]> {
  const configDir = claudeConfigDir(env);
  const sessions = join(configDir, "sessions");
  const names = (await readdir(sessions).catch((): string[] => [])).filter((name) => name.endsWith(".json"));
  const records = await Promise.all(names.map((name) => readFile(join(sessions, name), "utf8").catch(() => "")));
  const busy = records.map(busyClaudeProcess).filter((found): found is ClaudeProcess => found !== null);
  const running = await Promise.all(busy.map(async (found) => ((await isAnothersLiveProcess(found)) ? found : null)));
  return Promise.all(
    running
      .filter((found): found is ClaudeProcess => found !== null)
      .map(async ({ sessionId }) => ({ nativeId: sessionId, revision: await transcriptRevision(configDir, sessionId) })),
  );
}

/** The process a record describes, when it says a turn is under way; a record left by an older Claude Code says nothing either way. */
export function busyClaudeProcess(text: string): ClaudeProcess | null {
  try {
    const record = JSON.parse(text) as Record<string, unknown>;
    const { sessionId, pid, status, procStart } = record;
    if (typeof sessionId !== "string" || typeof pid !== "number" || typeof status !== "string" || status === "idle") return null;
    return { sessionId, pid, startTime: String(procStart) };
  } catch {
    return null;
  }
}

/** Records outlive their processes, and pids come round again, so the start time has to match too. */
async function isAnothersLiveProcess(found: ClaudeProcess): Promise<boolean> {
  if (!hasProcessTable) return isAlive(found.pid);
  const facts = await processFacts(found.pid);
  return facts?.startTime === found.startTime && !(await descendsFrom(found.pid, process.pid));
}

function isAlive(pid: number): boolean {
  try {
    return process.kill(pid, 0);
  } catch {
    return false;
  }
}

const transcripts = new Map<string, string>();

async function transcriptRevision(configDir: string, sessionId: string): Promise<string> {
  const path = transcripts.get(sessionId) ?? (await claudeTranscriptPath(configDir, sessionId));
  if (!path) return "";
  transcripts.set(sessionId, path);
  const info = await stat(path).catch(() => null);
  return info ? `${info.mtimeMs}:${info.size}` : "";
}
