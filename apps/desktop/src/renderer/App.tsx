import { useEffect, useState } from "react";
import { HomeScreen } from "./components/home/HomeScreen.tsx";
import { OnboardingScreen } from "./components/onboarding/OnboardingScreen.tsx";
import { WelcomeScreen } from "./components/onboarding/WelcomeScreen.tsx";
import { useAgents } from "./stores/agents-store.ts";
import { useOnboarding } from "./stores/onboarding-store.ts";
import { useSettings } from "./stores/settings-store.ts";

export function App() {
  const completed = useOnboarding((state) => state.completed);
  const [welcomed, setWelcomed] = useState(false);

  useEffect(() => {
    void useOnboarding.getState().load();
    void useAgents.getState().load();
    void useSettings.getState().load();
  }, []);

  if (completed === null) return null;
  if (completed) return <HomeScreen />;
  if (!welcomed) return <WelcomeScreen onContinue={() => setWelcomed(true)} />;
  return <OnboardingScreen />;
}
