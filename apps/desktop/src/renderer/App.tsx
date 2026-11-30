import { useEffect } from "react";
import { HomeScreen } from "./components/home/HomeScreen.tsx";
import { OnboardingScreen } from "./components/onboarding/OnboardingScreen.tsx";
import { useAgents } from "./stores/agents-store.ts";
import { useOnboarding } from "./stores/onboarding-store.ts";

export function App() {
  const completed = useOnboarding((state) => state.completed);
  const open = useOnboarding((state) => state.open);

  useEffect(() => {
    void useOnboarding.getState().load();
    void useAgents.getState().load();
  }, []);

  if (completed === null) return null;
  return open ? <OnboardingScreen /> : <HomeScreen />;
}
