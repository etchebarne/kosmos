import type { ThreadsSnapshot } from "@kosmos/contracts";
import { create } from "zustand";
import { onServerReturn, serverClient } from "../lib/server.ts";
import { followWindowFocus } from "../lib/window-focus.ts";

interface ThreadsState {
  readonly snapshot: ThreadsSnapshot;
  /** False until the first answer, so an empty list can say it's still looking. */
  readonly loaded: boolean;
  readonly selectedId: string | null;
  /** Subscribes once; coming back to the window picks up threads started elsewhere meanwhile. */
  load(): Promise<void>;
  /** Null opens the new-thread view. */
  select(threadId: string | null): void;
  /** Moves the thread at once; the server's answer confirms it, or a reload puts it back. */
  settle(threadId: string, settled: boolean): void;
}

let loading: Promise<void> | null = null;

export const useThreads = create<ThreadsState>((set, get) => ({
  snapshot: { threads: [], scanning: false },
  loaded: false,
  selectedId: null,
  load() {
    loading ??= (async () => {
      const client = await serverClient();
      const read = async () => set({ snapshot: await client.call("threads.get", {}), loaded: true });
      client.on("threads.changed", (snapshot) => set({ snapshot, loaded: true }));
      onServerReturn(() => void read());
      await read();
      followWindowFocus((watching) => {
        if (watching) void client.call("threads.refresh", {});
      });
    })();
    return loading;
  },
  select(threadId) {
    set({ selectedId: threadId });
  },
  settle(threadId, settled) {
    const { snapshot } = get();
    const threads = snapshot.threads.map((thread) => (thread.id === threadId ? { ...thread, settled } : thread));
    set({ snapshot: { ...snapshot, threads } });
    void (async () => {
      const client = await serverClient();
      try {
        await client.call("threads.settle", { id: threadId, settled });
      } catch {
        set({ snapshot: await client.call("threads.get", {}) });
      }
    })();
  },
}));
