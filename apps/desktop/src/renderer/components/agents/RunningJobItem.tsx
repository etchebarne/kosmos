import type { AgentId } from "@kosmos/contracts";
import { useAgents } from "../../stores/agents-store.ts";
import { Spinner } from "../ui/spinner.tsx";
import { StatusBarItem } from "../window/StatusBar.tsx";
import { type JobKind, jobTitle } from "./agent-presentation.ts";

/** The install, update or sign-in in progress, one click from its terminal. Absent when idle. */
export function RunningJobItem({ onOpen }: { onOpen(agentId: AgentId): void }) {
  const agents = useAgents((state) => state.agents);
  const starting = useAgents((state) => state.starting);
  const running = agents.filter((agent) => starting.has(agent.id) || agent.job?.phase === "running");
  const first = running[0];
  if (!first) return null;
  const kind: JobKind | undefined = first.job?.kind;
  const more = running.length > 1 ? ` +${running.length - 1}` : "";
  return (
    <StatusBarItem onClick={() => onOpen(first.id)} title="Show the terminal">
      <Spinner label={`${first.name} is working`} className="size-3" />
      <span className="truncate">{kind ? jobTitle(kind, first.name) : `Starting ${first.name}`}…</span>
      {more}
    </StatusBarItem>
  );
}
