import { useOnboarding } from "../../stores/onboarding-store.ts";
import { useAgents } from "../../stores/agents-store.ts";
import { Button } from "../ui/button.tsx";
import { agentTone, toneClass } from "../onboarding/agent-presentation.ts";
import { TitleBar } from "../window/TitleBar.tsx";

export function HomeScreen() {
  const reopen = useOnboarding((state) => state.reopen);
  const agents = useAgents((state) => state.agents);
  return (
    <main className="flex h-screen flex-col">
      <TitleBar>
        <Button variant="ghost" size="sm" onClick={reopen}>
          <span className="flex gap-1" aria-hidden>
            {agents.map((agent) => (
              <span key={agent.id} className={`size-1.5 rounded-full ${toneClass(agentTone(agent))}`} />
            ))}
          </span>
          Agents
        </Button>
      </TitleBar>
      {/* The line belongs to the content: drawn inside the bar, the window buttons would cut it short. */}
      <div className="flex flex-1 items-center justify-center border-t text-sm text-muted-foreground">No project open</div>
    </main>
  );
}
