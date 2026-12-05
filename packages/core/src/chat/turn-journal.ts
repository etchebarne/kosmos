import type { DatabaseSync } from "node:sqlite";
import type { QueuedMessage, TurnSelection } from "@kosmos/contracts";

/** A message waiting its turn, with what it will run with. */
export interface WaitingMessage extends QueuedMessage {
  readonly selection: TurnSelection;
}

/** What a server that stopped left unfinished on a thread. */
export interface Unfinished {
  /** When a turn was found cut short, Unix ms; null if none was running. */
  readonly cutAt: number | null;
  readonly waiting: readonly WaitingMessage[];
}

/**
 * What must outlive the server: which threads have a turn running and which messages wait behind
 * them. An agent's history never says its turn was cut off by Kosmos stopping, and the queue is
 * only ever in memory, so without this a restart would lose both without a word.
 */
export interface TurnJournal {
  unfinished(threadId: string): Unfinished | null;
  began(threadId: string): void;
  ended(threadId: string): void;
  waiting(threadId: string, messages: readonly WaitingMessage[]): void;
}

interface Row {
  running: number;
  cut_at: number | null;
  waiting: string;
}

/** Every turn still marked running when the journal opens was cut short by the server before this one. */
export function createTurnJournal(db: DatabaseSync, now: () => number = Date.now): TurnJournal {
  db.prepare("UPDATE turn_journal SET running = 0, cut_at = ? WHERE running = 1").run(Math.trunc(now()));
  const select = db.prepare("SELECT running, cut_at, waiting FROM turn_journal WHERE thread_id = ?");
  const upsert = db.prepare(
    `INSERT INTO turn_journal (thread_id, running, cut_at, waiting) VALUES (?, ?, ?, ?)
     ON CONFLICT (thread_id) DO UPDATE SET running = excluded.running, cut_at = excluded.cut_at, waiting = excluded.waiting`,
  );
  const remove = db.prepare("DELETE FROM turn_journal WHERE thread_id = ?");
  const read = (threadId: string) => (select.get(threadId) as Row | undefined) ?? { running: 0, cut_at: null, waiting: "[]" };
  const write = (threadId: string, row: Row) => {
    if (row.running === 0 && row.cut_at === null && row.waiting === "[]") remove.run(threadId);
    else upsert.run(threadId, row.running, row.cut_at, row.waiting);
  };
  return {
    unfinished(threadId) {
      const row = select.get(threadId) as Row | undefined;
      return row ? { cutAt: row.cut_at, waiting: JSON.parse(row.waiting) as WaitingMessage[] } : null;
    },
    // A new turn is the thread moving on, so the cut one before it has nothing left to say.
    began: (threadId) => write(threadId, { ...read(threadId), running: 1, cut_at: null }),
    ended: (threadId) => write(threadId, { ...read(threadId), running: 0 }),
    waiting: (threadId, messages) => write(threadId, { ...read(threadId), waiting: JSON.stringify(messages) }),
  };
}

/** For a chat with nothing to outlive, such as one under test. */
export const forgetfulJournal: TurnJournal = { unfinished: () => null, began: () => undefined, ended: () => undefined, waiting: () => undefined };
