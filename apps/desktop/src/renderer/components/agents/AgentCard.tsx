import type { AgentStatus } from "@kosmos/contracts";
import { Check } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "@/lib/class-names";
import { rise } from "../../lib/entrance.ts";
import { useAgents } from "../../stores/agents-store.ts";
import { AgentLogo } from "./AgentLogo.tsx";
import { Button } from "../ui/button.tsx";
import { Spinner } from "../ui/spinner.tsx";
import { agentAction, agentDetail, agentTone, jobProgress, toneClass } from "./agent-presentation.ts";

interface AgentCardProps {
  readonly agent: AgentStatus;
  /** Shows the agent's job in the dialog. */
  onOpenJob(): void;
}

interface AgentCardEntrance {
  /** When this card rises in, so the shelf arrives as one wave; without it the card is just there. */
  readonly enterDelay?: number | undefined;
}

export function AgentCard({ agent, onOpenJob, enterDelay }: AgentCardProps & AgentCardEntrance) {
  const error = useAgents((state) => state.errors[agent.id]);
  const detail = error ?? agentDetail(agent);
  return (
    <li
      className={cn(
        "depth-surface flex min-w-0 flex-col items-center rounded-2xl px-3 pt-7 pb-3 text-center",
        enterDelay !== undefined && "rise-in",
      )}
      style={enterDelay === undefined ? undefined : rise({ delay: enterDelay })}
    >
      <AgentLogo agentId={agent.id} size={44} />
      <div className="mt-4 text-sm font-medium">{agent.name}</div>
      <div className="mt-1 flex w-full min-w-0 items-center justify-center gap-1.5 text-xs">
        <span
          aria-hidden
          className={`size-1.5 shrink-0 rounded-full transition-[background-color] duration-200 ease-[ease] ${toneClass(agentTone(agent))}`}
        />
        <span className={cn("truncate", error ? "text-destructive-foreground" : "text-muted-foreground")} title={detail}>
          {detail}
        </span>
      </div>
      <div className="mt-6 flex h-8 w-full items-center justify-center">
        <AgentCardAction agent={agent} onOpenJob={onOpenJob} />
      </div>
    </li>
  );
}

function AgentCardAction({ agent, onOpenJob }: AgentCardProps) {
  const [state, content] = useAgentCardAction(agent, onOpenJob);
  // Keyed by state so each change fades in, instead of one control snapping into another.
  return (
    <div key={state} className="flex w-full animate-in justify-center duration-150 ease-out-strong fade-in-0 motion-safe:zoom-in-95">
      {content}
    </div>
  );
}

function useAgentCardAction(agent: AgentStatus, onOpenJob: () => void): [state: string, content: ReactNode] {
  const starting = useAgents((state) => state.starting.has(agent.id));
  const { runJob, refresh } = useAgents.getState();
  const busy = starting || agent.job?.phase === "running";
  const action = agentAction(agent);
  // A re-check can flip the action (installed elsewhere, signed out), so hold it until done.
  if (agent.readiness === "checking" || (agent.checking && !busy)) {
    return ["checking", <Spinner label={`Checking ${agent.name}`} />];
  }
  if (busy) {
    const kind = agent.job?.kind ?? (action?.kind === "retry" ? undefined : action?.kind);
    return [
      "busy",
      <Button variant="secondary" className="w-full" onClick={onOpenJob}>
        <Spinner label={`${agent.name} is working`} />
        {kind ? jobProgress(kind) : "Working…"}
      </Button>,
    ];
  }
  if (action) {
    return [
      action.kind,
      <Button
        className="w-full"
        variant={action.kind === "update" || action.kind === "retry" ? "secondary" : "default"}
        onClick={() => {
          if (action.kind === "retry") return refresh();
          onOpenJob();
          void runJob(agent.id, action.kind);
        }}
      >
        {action.label}
      </Button>,
    ];
  }
  return [
    "ready",
    <span className="flex items-center gap-1 text-xs font-medium text-success-foreground">
      <Check aria-hidden className="size-3.5" />
      Ready
    </span>,
  ];
}
