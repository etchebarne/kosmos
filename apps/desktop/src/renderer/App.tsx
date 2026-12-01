import { useEffect, useState } from "react";
import { HomeScreen } from "./components/home/HomeScreen.tsx";
import { OnboardingScreen } from "./components/onboarding/OnboardingScreen.tsx";
import { WelcomeScreen } from "./components/onboarding/WelcomeScreen.tsx";
import { useAgents } from "./stores/agents-store.ts";
import { useOnboarding } from "./stores/onboarding-store.ts";

export function App() {
  const completed = useOnboarding((state) => state.completed);
  const open = useOnboarding((state) => state.open);
  // Only a first run is greeted; reopening the agents screen later goes straight to it.
  const [welcomed, setWelcomed] = useState(false);

  useEffect(() => {
    void useOnboarding.getState().load();
    void useAgents.getState().load();
  }, []);

  if (completed === null) return null;
  if (!open) return <HomeScreen />;
  if (!completed && !welcomed) return <WelcomeScreen onContinue={() => setWelcomed(true)} />;
  return <OnboardingScreen />;
}
