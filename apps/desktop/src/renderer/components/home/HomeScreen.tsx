import { useOnboarding } from "../../stores/onboarding-store.ts";
import { useAgents } from "../../stores/agents-store.ts";
import { Button } from "../ui/button.tsx";
import { agentTone, toneClass } from "../onboarding/agent-presentation.ts";

export function HomeScreen() {
  const reopen = useOnboarding((state) => state.reopen);
  const agents = useAgents((state) => state.agents);
  return (
    <main className="flex h-screen flex-col">
      <header className="flex h-11 shrink-0 items-center justify-end border-b px-2">
        <Button variant="ghost" onClick={reopen}>
          <span className="flex gap-1" aria-hidden>
            {agents.map((agent) => (
              <span key={agent.id} className={`size-1.5 rounded-full ${toneClass(agentTone(agent))}`} />
            ))}
          </span>
          Agents
        </Button>
      </header>
      <div className="flex flex-1 items-center justify-center text-sm text-muted-foreground">No project open</div>
    </main>
  );
}
