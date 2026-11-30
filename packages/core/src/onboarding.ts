import type { OnboardingState } from "@kosmos/contracts";
import type { SettingsStore } from "./settings/settings-store.ts";

export interface Onboarding {
  state(): OnboardingState;
  complete(): Promise<OnboardingState>;
}

export function createOnboarding(settings: SettingsStore, now: () => Date): Onboarding {
  const state = (): OnboardingState => ({ completed: settings.read().onboardingCompletedAt !== null });
  return {
    state,
    async complete() {
      if (!state().completed) await settings.update({ onboardingCompletedAt: now().toISOString() });
      return state();
    },
  };
}
