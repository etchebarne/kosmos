import { create } from "zustand";
import { serverClient } from "../lib/server.ts";

interface OnboardingStoreState {
  /** Null until the server answers, so the first frame never flashes the wrong screen. */
  readonly completed: boolean | null;
  /** The agents screen can be reopened from the app after onboarding. */
  readonly open: boolean;
  load(): Promise<void>;
  finish(): void;
  reopen(): void;
}

export const useOnboarding = create<OnboardingStoreState>((set, get) => ({
  completed: null,
  open: false,
  async load() {
    const client = await serverClient();
    const { completed } = await client.call("onboarding.state", {});
    set({ completed, open: !completed });
  },
  finish() {
    const firstRun = !get().completed;
    set({ completed: true, open: false });
    if (firstRun) void serverClient().then((client) => client.call("onboarding.complete", {}));
  },
  reopen: () => set({ open: true }),
}));
