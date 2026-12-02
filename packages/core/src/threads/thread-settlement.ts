import type { DatabaseSync } from "node:sqlite";
import type { ThreadSummary } from "@kosmos/contracts";
import { createAppState } from "../storage/app-state.ts";

const FIRST_SCAN_KEY = "threads.first-scan-at";

/** Someone settling or un-settling a thread by hand. */
export interface SettlementChoice {
  readonly settled: boolean;
  readonly at: number;
}

export interface SettlementStore {
  all(): Map<string, SettlementChoice>;
  set(threadId: string, choice: SettlementChoice): void;
  /** When Kosmos first listed threads, recorded the first time it's asked. */
  firstScanAt(now: number): number;
}

export function createSettlementStore(db: DatabaseSync): SettlementStore {
  const select = db.prepare("SELECT thread_id, settled, changed_at FROM thread_settlement");
  const appState = createAppState(db);
  const upsert = db.prepare(
    `INSERT INTO thread_settlement (thread_id, settled, changed_at) VALUES (?, ?, ?)
     ON CONFLICT (thread_id) DO UPDATE SET settled = excluded.settled, changed_at = excluded.changed_at`,
  );
  return {
    all() {
      const rows = select.all() as { thread_id: string; settled: number; changed_at: number }[];
      return new Map(rows.map((row) => [row.thread_id, { settled: row.settled === 1, at: row.changed_at }]));
    },
    set(threadId, choice) {
      upsert.run(threadId, choice.settled ? 1 : 0, Math.trunc(choice.at));
    },
    firstScanAt(now) {
      const recorded = Number(appState.get(FIRST_SCAN_KEY));
      if (recorded > 0) return recorded;
      appState.set(FIRST_SCAN_KEY, String(Math.trunc(now)));
      return Math.trunc(now);
    },
  };
}

/**
 * Everything from before Kosmos first listed threads starts settled, as past work; threads begun
 * since start active. An un-settled thread stays active until settled again. A settled one, by
 * hand or by being old, comes back once its agent works on it again, from Kosmos or anywhere else.
 */
export function isSettled(thread: Pick<ThreadSummary, "updatedAt">, choice: SettlementChoice | undefined, firstScanAt: number): boolean {
  const { settled, at } = choice ?? { settled: true, at: firstScanAt };
  return settled && thread.updatedAt <= at;
}
