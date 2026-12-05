import { stat } from "node:fs/promises";
import type { Environment } from "../host/child-environment.ts";
import { readTail } from "../host/file-window.ts";
import { descendsFrom, hasProcessTable, holdersOf } from "../host/process-table.ts";
import { readForeignDatabase } from "../storage/foreign-database.ts";
import { codexHome, latestStateDatabase } from "./codex-threads.ts";
import type { RunningThread } from "./native-thread.ts";

/** A running turn's thread is among the ones Codex touched last; this many covers more than run at once. */
const RECENT = "SELECT id, rollout_path FROM threads WHERE archived = 0 ORDER BY updated_at DESC LIMIT 24";
const WINDOW_BYTES = 256 * 1024;
/** Without a process table, a turn left open counts as running only while its rollout is still being written. */
const QUIET_MS = 3 * 60_000;

interface RecentRollout {
  id: string;
  rollout_path: string;
}

/**
 * The threads other programs are running a turn on. Codex keeps no record of live processes, so
 * this reads it from the rollouts: one whose last turn was begun and never ended, and which a
 * Codex process outside Kosmos still holds open.
 */
export async function codexRunning(env: Environment): Promise<RunningThread[]> {
  const database = await latestStateDatabase(codexHome(env));
  if (!database) return [];
  const recent = readForeignDatabase(database, (db) => db.prepare(RECENT).all() as unknown as RecentRollout[]) ?? [];
  const running = await Promise.all(recent.map(runningRollout));
  return running.filter((thread): thread is RunningThread => thread !== null);
}

async function runningRollout({ id, rollout_path: path }: RecentRollout): Promise<RunningThread | null> {
  const info = await stat(path).catch(() => null);
  if (!info || !(await hasOpenTurn(path, info.size, info.mtimeMs))) return null;
  return (await isAnothersLiveRollout(path, info.mtimeMs)) ? { nativeId: id, revision: `${info.mtimeMs}:${info.size}` } : null;
}

const known = new Map<string, { readonly stamp: string; readonly open: boolean }>();

/** Whether the rollout's last turn is still open, read again only when the file has changed. */
async function hasOpenTurn(path: string, size: number, mtimeMs: number): Promise<boolean> {
  const stamp = `${mtimeMs}:${size}`;
  const kept = known.get(path);
  if (kept?.stamp === stamp) return kept.open;
  const open = (await lastTurnMarker(path, size)) === "task_started";
  known.set(path, { stamp, open });
  return open;
}

/** Walks back from the end, a window at a time, to the last record that begins or ends a turn. */
async function lastTurnMarker(path: string, size: number): Promise<string | null> {
  for (let end = size; end > 0; end -= WINDOW_BYTES) {
    // The overlap keeps a marker from being split across two windows.
    const marker = lastMarkerIn(await readTail(path, WINDOW_BYTES + MARKER_OVERLAP, Math.min(size, end + MARKER_OVERLAP)));
    if (marker) return marker;
  }
  return null;
}

const MARKERS = ["task_started", "task_complete", "turn_aborted"] as const;
const MARKER_OVERLAP = 64;

/** The last of them in the text. Inside a quoted string the quotes would be escaped, so only real records match. */
export function lastMarkerIn(text: string): string | null {
  const found = MARKERS.map((marker) => ({ marker, at: text.lastIndexOf(`"payload":{"type":"${marker}"`) })).filter(({ at }) => at >= 0);
  return found.toSorted((a, b) => b.at - a.at)[0]?.marker ?? null;
}

async function isAnothersLiveRollout(path: string, mtimeMs: number): Promise<boolean> {
  if (!hasProcessTable) return Date.now() - mtimeMs < QUIET_MS;
  const holders = await holdersOf(path, "codex");
  const ours = await Promise.all(holders.map((pid) => descendsFrom(pid, process.pid)));
  return ours.some((own) => !own);
}
