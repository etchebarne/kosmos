import type { DatabaseSync } from "node:sqlite";
import type { ServerEvent, ThreadSummary, ThreadsSnapshot } from "@kosmos/contracts";
import type { Environment } from "../host/child-environment.ts";
import type { NativeThread, ThreadSource } from "./native-thread.ts";
import { createProjectResolver } from "./project-root.ts";
import { createSettlementStore, isSettled } from "./thread-settlement.ts";
import { createTranscriptCache } from "./transcript-cache.ts";

/** A focus every few seconds shouldn't rescan every agent's history each time. */
const MIN_RESCAN_MS = 10_000;

export interface ThreadIndex {
  snapshot(): ThreadsSnapshot;
  /** Rescans unless one just ran; a request during a scan runs once that scan ends. */
  refresh(): void;
  settle(threadId: string, settled: boolean): void;
}

/** A thread as its agent's history has it, before anyone settles it. */
export type ScannedThread = Omit<ThreadSummary, "settled">;

export interface ThreadIndexOptions {
  readonly db: DatabaseSync;
  readonly env: Environment;
  readonly sources: readonly ThreadSource[];
  readonly emit: (event: ServerEvent) => void;
  readonly now?: () => number;
}

export function createThreadIndex(options: ThreadIndexOptions): ThreadIndex {
  const now = options.now ?? Date.now;
  const cache = createTranscriptCache(options.db);
  const settlement = createSettlementStore(options.db);
  const choices = settlement.all();
  const firstScanAt = settlement.firstScanAt(now());
  let threads: ScannedThread[] = [];
  let scanning: Promise<void> | null = null;
  let queued = false;
  let lastScanAt = Number.NEGATIVE_INFINITY;

  const snapshot = (): ThreadsSnapshot => ({
    threads: threads.map((thread) => ({ ...thread, settled: isSettled(thread, choices.get(thread.id), firstScanAt) })),
    scanning: scanning !== null,
  });
  const publish = () => options.emit({ name: "threads.changed", payload: snapshot() });

  const scan = async () => {
    lastScanAt = now();
    // Fresh each scan: a folder that became a repository should move into its project.
    const project = createProjectResolver();
    const found = await Promise.all(
      options.sources.map(async (source) => {
        const native = await source.list({ env: options.env, cache }).catch(() => []);
        return Promise.all(native.map((thread) => summarize(source, thread, project)));
      }),
    );
    threads = newestPerId(found.flat());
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
    refresh() {
      if (scanning) {
        queued = true;
        return;
      }
      if (now() - lastScanAt < MIN_RESCAN_MS) return;
      run();
    },
    settle(threadId, settled) {
      if (!threads.some((thread) => thread.id === threadId)) return;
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
