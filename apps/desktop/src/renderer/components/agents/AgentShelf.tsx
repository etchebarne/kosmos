import type { AgentId } from "@kosmos/contracts";
import { useEffect } from "react";
import { cn } from "@/lib/class-names";
import { useAgents } from "../../stores/agents-store.ts";
import { AgentCard } from "./AgentCard.tsx";

interface AgentShelfProps {
  readonly className?: string;
  /** When each card rises in, by position; without it the cards are just there. */
  readonly enterDelay?: (index: number) => number;
  /** The job dialog belongs to the host, since only it knows what else is on screen. */
  onOpenJob(agentId: AgentId): void;
}

/** Every agent as a card, with its install, sign-in or update job one click away. */
export function AgentShelf({ className, enterDelay, onOpenJob }: AgentShelfProps) {
  const agents = useAgents((state) => state.agents);

  // Whatever changed since the last look (an agent installed from a terminal, a sign-in elsewhere).
  useEffect(() => useAgents.getState().refresh(), []);

  return (
    <ul className={cn("grid w-full grid-cols-[repeat(auto-fit,minmax(8.5rem,1fr))] gap-3", className)}>
      {agents.map((agent, index) => (
        <AgentCard key={agent.id} agent={agent} enterDelay={enterDelay?.(index)} onOpenJob={() => onOpenJob(agent.id)} />
      ))}
    </ul>
  );
}
