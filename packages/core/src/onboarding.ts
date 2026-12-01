import type { OnboardingState } from "@kosmos/contracts";
import type { AppState } from "./storage/app-state.ts";

const COMPLETED_AT = "onboarding.completedAt";

export interface Onboarding {
  state(): OnboardingState;
  complete(): OnboardingState;
}

export function createOnboarding(appState: AppState, now: () => Date): Onboarding {
  const state = (): OnboardingState => ({ completed: appState.get(COMPLETED_AT) !== null });
  return {
    state,
    complete() {
      if (!state().completed) appState.set(COMPLETED_AT, now().toISOString());
      return state();
    },
  };
}
