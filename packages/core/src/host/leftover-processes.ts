import { setTimeout as wait } from "node:timers/promises";
import type { AppState } from "../storage/app-state.ts";
import { hasProcessTable, processFacts, sessionMembers } from "./process-table.ts";

const SESSION_KEY = "server.session";

/**
 * Stops what a server that died left running. A server that stops in order closes its agents, but
 * one that is killed leaves them going with nobody to answer them, holding their threads as busy.
 * A detached server leads its own process session and everything it starts stays in it, so the
 * session of the server before this one, once that server is gone, holds exactly its leftovers.
 */
export async function stopLeftoverProcesses(state: AppState, self: number = process.pid): Promise<void> {
  if (!hasProcessTable) return;
  const previous = Number(state.get(SESSION_KEY));
  // Only a server leading its own session can be told apart from its surroundings later.
  const leads = (await processFacts(self))?.session === self;
  state.set(SESSION_KEY, leads ? String(self) : "");
  if (!previous || previous === self || (await processFacts(previous))) return;
  for (const pid of await sessionMembers(previous)) signal(pid, "SIGTERM");
  if (await emptied(previous)) return;
  for (const pid of await sessionMembers(previous)) signal(pid, "SIGKILL");
  await emptied(previous);
}

const GRACE_MS = 3_000;
const POLL_MS = 50;

/** Whether the session's processes are all gone within the grace given them to stop. */
async function emptied(session: number): Promise<boolean> {
  for (let waited = 0; waited < GRACE_MS; waited += POLL_MS) {
    if ((await sessionMembers(session)).length === 0) return true;
    await wait(POLL_MS);
  }
  return false;
}

function signal(pid: number, name: NodeJS.Signals): void {
  try {
    process.kill(pid, name);
  } catch {
    // Gone between being listed and being signalled.
  }
}
