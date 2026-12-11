import type { DatabaseSync } from "node:sqlite";
import type { AgentId, ServerEvent, ThreadProject, ThreadSummary, ThreadsSnapshot } from "@kosmos/contracts";
import type { Environment } from "../host/child-environment.ts";
import type { NativeThread, ThreadSource } from "./native-thread.ts";
import { createProjectResolver } from "./project-root.ts";
import { createSettlementStore, isSettled } from "./thread-settlement.ts";
import { createTranscriptCache } from "./transcript-cache.ts";

/** A focus every few seconds shouldn't rescan every agent's history each time. */
const MIN_RESCAN_MS = 10_000;

export interface ThreadIndex {
  snapshot(): ThreadsSnapshot;
  /** Rescans unless one just ran (or `force`); a request during a scan runs once that scan ends. */
  refresh(force?: boolean): void;
  settle(threadId: string, settled: boolean): void;
  find(threadId: string): ThreadSummary | undefined;
  /** Settles once no scan is running, at once when none is. */
  whenScanned(): Promise<void>;
  /** Lists a thread Kosmos just started, until a scan finds it in its agent's history. */
  track(thread: TrackedThread): void;
  /** Says again what the threads are, for something that changed outside a scan: where a turn is running. */
  announce(): void;
}

export interface TrackedThread {
  readonly agent: AgentId;
  readonly nativeId: string;
  readonly cwd: string;
  readonly title: string;
  readonly at: number;
}

/** A thread as its agent's history has it, before anyone settles it. */
export type ScannedThread = Omit<ThreadSummary, "settled" | "running">;

export interface ThreadIndexOptions {
  readonly db: DatabaseSync;
  readonly env: Environment;
  readonly sources: readonly ThreadSource[];
  readonly emit: (event: ServerEvent) => void;
  /** The workspace folder that holds a directory, which wins over the checkout it's in. */
  readonly workspaceFolder?: (cwd: string) => ThreadProject | null;
  /** Where a turn is running on a thread right now, if one is. */
  readonly running?: (threadId: string) => ThreadSummary["running"];
  readonly now?: () => number;
}

export function createThreadIndex(options: ThreadIndexOptions): ThreadIndex {
  const now = options.now ?? Date.now;
  const cache = createTranscriptCache(options.db);
  const settlement = createSettlementStore(options.db);
  const choices = settlement.all();
  const firstScanAt = settlement.firstScanAt(now());
  let threads: ScannedThread[] = [];
  const tracked = new Map<string, ScannedThread>();
  let scanning: Promise<void> | null = null;
  let queued = false;
  let lastScanAt = Number.NEGATIVE_INFINITY;

  const summary = (thread: ScannedThread): ThreadSummary => {
    const running = options.running?.(thread.id) ?? null;
    // A thread at work is never shelved, whatever its history's age says.
    return { ...thread, running, settled: running === null && isSettled(thread, choices.get(thread.id), firstScanAt) };
  };
  const listed = () => (tracked.size === 0 ? threads : newestPerId([...tracked.values(), ...threads]));
  const snapshot = (): ThreadsSnapshot => ({ threads: listed().map(summary), scanning: scanning !== null });
  const publish = () => options.emit({ name: "threads.changed", payload: snapshot() });

  const scan = async () => {
    lastScanAt = now();
    // Fresh each scan: a folder that became a repository should move into its project.
    const checkout = createProjectResolver();
    const project = async (cwd: string) => options.workspaceFolder?.(cwd) ?? (await checkout(cwd));
    const found = await Promise.all(
      options.sources.map(async (source) => {
        const native = await source.list({ env: options.env, cache }).catch(() => []);
        return Promise.all(native.map((thread) => summarize(source, thread, project)));
      }),
    );
    threads = newestPerId(found.flat());
    for (const thread of threads) tracked.delete(thread.id);
  };

  const run = () => {
    scanning = scan().finally(() => {
      scanning = null;
      publish();
      if (queued) {
        queued = false;
        run();
      }
    });
    publish();
  };

  return {
    snapshot,
    refresh(force = false) {
      if (scanning) {
        queued = true;
        return;
      }
      if (!force && now() - lastScanAt < MIN_RESCAN_MS) return;
      run();
    },
    find(threadId) {
      const thread = listed().find((candidate) => candidate.id === threadId);
      return thread && summary(thread);
    },
    async whenScanned() {
      while (scanning) await scanning;
    },
    track({ agent, nativeId, cwd, title, at }) {
      const id = `${agent}:${nativeId}`;
      const project = options.workspaceFolder?.(cwd) ?? null;
      tracked.set(id, { id, agent, nativeId, title, cwd, branch: null, project, createdAt: at, updatedAt: at });
      publish();
    },
    announce: publish,
    settle(threadId, settled) {
      if (!listed().some((thread) => thread.id === threadId)) return;
      const choice = { settled, at: now() };
      settlement.set(threadId, choice);
      choices.set(threadId, choice);
      publish();
    },
  };
}

/** One thread per session, the most recent copy, newest first: an agent may keep a session in two files. */
export function newestPerId(threads: readonly ScannedThread[]): ScannedThread[] {
  const newest = new Map<string, ScannedThread>();
  for (const thread of threads) {
    const kept = newest.get(thread.id);
    if (!kept || thread.updatedAt > kept.updatedAt) newest.set(thread.id, thread);
  }
  return [...newest.values()].toSorted((a, b) => b.updatedAt - a.updatedAt);
}

async function summarize(
  source: ThreadSource,
  thread: NativeThread,
  project: (cwd: string) => Promise<ThreadSummary["project"]>,
): Promise<ScannedThread> {
  return { ...thread, id: `${source.agent}:${thread.nativeId}`, agent: source.agent, project: await project(thread.cwd) };
}
