import { create } from "zustand";
import { serverClient } from "../lib/server.ts";

interface OnboardingStoreState {
  /** Null until the server answers, so the first frame never flashes the wrong screen. */
  readonly completed: boolean | null;
  load(): Promise<void>;
  finish(): void;
}

export const useOnboarding = create<OnboardingStoreState>((set) => ({
  completed: null,
  async load() {
    const client = await serverClient();
    const { completed } = await client.call("onboarding.state", {});
    set({ completed });
  },
  finish() {
    set({ completed: true });
    void serverClient().then((client) => client.call("onboarding.complete", {}));
  },
}));
