import type { ThreadsSnapshot } from "@kosmos/contracts";
import { create } from "zustand";
import { onServerReturn, serverClient } from "../lib/server.ts";
import { followWindowFocus } from "../lib/window-focus.ts";

interface ThreadsState {
  readonly snapshot: ThreadsSnapshot;
  /** False until the first answer, so an empty list can say it's still looking. */
  readonly loaded: boolean;
  /** Subscribes once; coming back to the window picks up threads started elsewhere meanwhile. */
  load(): Promise<void>;
}

let loading: Promise<void> | null = null;

export const useThreads = create<ThreadsState>((set) => ({
  snapshot: { threads: [], scanning: false },
  loaded: false,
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
}));
