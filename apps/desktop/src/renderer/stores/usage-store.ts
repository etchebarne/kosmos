import type { UsageSnapshot } from "@kosmos/contracts";
import { create } from "zustand";
import { serverClient } from "../lib/server.ts";
import { followWindowFocus } from "../lib/window-focus.ts";

interface UsageState {
  readonly snapshot: UsageSnapshot;
  /** Subscribes once, and tells the server whenever the window gains or loses focus. */
  load(): Promise<void>;
  refresh(force: boolean): void;
}

let loading: Promise<void> | null = null;

export const useUsage = create<UsageState>((set) => ({
  snapshot: { providers: [], refreshing: false },
  load() {
    loading ??= (async () => {
      const client = await serverClient();
      client.on("usage.changed", (snapshot) => set({ snapshot }));
      set({ snapshot: await client.call("usage.get", {}) });
      // Usage is polled only while someone can see it.
      followWindowFocus((watching) => void client.call("usage.watch", { watching }));
    })();
    return loading;
  },
  refresh(force) {
    void serverClient().then((client) => client.call("usage.refresh", { force }));
  },
}));
