import type { AgentId, AgentStatus } from "@kosmos/contracts";
import { useState } from "react";
import { useAgents } from "../../stores/agents-store.ts";

export interface JobViewer {
  /** The agent whose job is on screen. Kept after closing, so the dialog has something to animate out. */
  readonly agent: AgentStatus | null;
  readonly open: boolean;
  show(agentId: AgentId): void;
  close(): void;
}

/** Which agent's job dialog is up, for whoever hosts the dialog. */
export function useJobViewer(): JobViewer {
  const agents = useAgents((state) => state.agents);
  const [viewing, setViewing] = useState<AgentId | null>(null);
  const [open, setOpen] = useState(false);
  return {
    agent: agents.find((agent) => agent.id === viewing) ?? null,
    open,
    show: (agentId) => {
      setViewing(agentId);
      setOpen(true);
    },
    close: () => setOpen(false),
  };
}
