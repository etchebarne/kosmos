import { useEffect, useState } from "react";
import { WorkspaceScreen } from "./components/workspace/WorkspaceScreen.tsx";
import { useMiddleClickPasteGuard } from "./lib/middle-click-paste.ts";
import { OnboardingScreen } from "./components/onboarding/OnboardingScreen.tsx";
import { WelcomeScreen } from "./components/onboarding/WelcomeScreen.tsx";
import { ServerUnreachableScreen } from "./components/server/ServerUnreachableScreen.tsx";
import { useAgents } from "./stores/agents-store.ts";
import { useConnection } from "./stores/connection-store.ts";
import { useOnboarding } from "./stores/onboarding-store.ts";
import { useSettings } from "./stores/settings-store.ts";

export function App() {
  const completed = useOnboarding((state) => state.completed);
  const [welcomed, setWelcomed] = useState(false);

  const waited = useWaitedForServer();
  useMiddleClickPasteGuard();

  useEffect(() => {
    void useConnection.getState().load();
    void useOnboarding.getState().load();
    void useAgents.getState().load();
    void useSettings.getState().load();
  }, []);

  if (completed === null) return waited ? <ServerUnreachableScreen /> : null;
  if (completed) return <WorkspaceScreen />;
  if (!welcomed) return <WelcomeScreen onContinue={() => setWelcomed(true)} />;
  return <OnboardingScreen />;
}

/** How long a server may take to answer before the wait is worth mentioning. */
const PATIENCE_MS = 2_500;

/** True once the server has stayed out of reach long enough to say so. */
function useWaitedForServer(): boolean {
  const connected = useConnection((state) => state.connected);
  const [waited, setWaited] = useState(false);
  useEffect(() => {
    if (connected) return setWaited(false);
    const timer = setTimeout(() => setWaited(true), PATIENCE_MS);
    return () => clearTimeout(timer);
  }, [connected]);
  return waited;
}
