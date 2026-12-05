import { type AgentId, type AgentJob, type AgentJobOutput, type AgentStatus, applyJobOutput } from "@kosmos/contracts";
import { create } from "zustand";
import { onServerReturn, serverClient } from "../lib/server.ts";

type JobAction = "install" | "update" | "signIn";

interface AgentsState {
  readonly agents: readonly AgentStatus[];
  /** Agents whose job request is in flight, so the terminal opens before the server answers. */
  readonly starting: ReadonlySet<AgentId>;
  readonly errors: Readonly<Partial<Record<AgentId, string>>>;
  load(): Promise<void>;
  refresh(): void;
  runJob(agentId: AgentId, action: JobAction): Promise<void>;
  cancelJob(agentId: AgentId): void;
}

const JOB_METHODS = {
  install: "agents.install",
  update: "agents.update",
  signIn: "agents.signIn",
} as const;

/** The agent's name as its definition gives it, the one place agent names come from. */
export function useAgentName(agentId: AgentId): string {
  return useAgents((state) => state.agents.find((agent) => agent.id === agentId)?.name ?? agentId);
}

export const useAgents = create<AgentsState>((set, get) => ({
  agents: [],
  starting: new Set(),
  errors: {},
  async load() {
    const client = await serverClient();
    client.on("agent.updated", (status) => set({ agents: upsert(get().agents, status) }));
    // Subscribed from the start, so a terminal opened late still has every byte of its job.
    client.on("agent.jobOutput", (chunk) => set({ agents: withOutput(get().agents, chunk) }));
    const read = async () => set({ agents: await client.call("agents.list", {}) });
    onServerReturn(() => void read());
    await read();
    await client.call("agents.refresh", {});
  },
  refresh() {
    void serverClient().then((client) => client.call("agents.refresh", {}));
  },
  async runJob(agentId, action) {
    set({ starting: withItem(get().starting, agentId, true), errors: { ...get().errors, [agentId]: undefined } });
    try {
      const client = await serverClient();
      const job = await client.call(JOB_METHODS[action], { agentId });
      set({ agents: withJob(get().agents, agentId, job) });
    } catch (error) {
      set({ errors: { ...get().errors, [agentId]: error instanceof Error ? error.message : String(error) } });
    } finally {
      set({ starting: withItem(get().starting, agentId, false) });
    }
  },
  cancelJob(agentId) {
    void serverClient().then((client) => client.call("agents.cancelJob", { agentId }));
  },
}));

function upsert(agents: readonly AgentStatus[], status: AgentStatus): readonly AgentStatus[] {
  const exists = agents.some((agent) => agent.id === status.id);
  return exists ? agents.map((agent) => (agent.id === status.id ? status : agent)) : [...agents, status];
}

/** The job result can land after a fresher `agent.updated`; never replace a newer job with it. */
function withJob(agents: readonly AgentStatus[], agentId: AgentId, job: AgentJob): readonly AgentStatus[] {
  return agents.map((agent) =>
    agent.id === agentId && agent.job?.id !== job.id ? { ...agent, job } : agent,
  );
}

function withOutput(agents: readonly AgentStatus[], chunk: AgentJobOutput): readonly AgentStatus[] {
  return agents.map((agent) => (agent.job?.id === chunk.jobId ? { ...agent, job: applyJobOutput(agent.job, chunk) } : agent));
}

function withItem<T>(set: ReadonlySet<T>, item: T, present: boolean): ReadonlySet<T> {
  const next = new Set(set);
  if (present) next.add(item);
  else next.delete(item);
  return next;
}
