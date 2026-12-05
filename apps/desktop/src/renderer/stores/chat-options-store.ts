import type { AgentChatOptions, AgentId } from "@kosmos/contracts";
import { create } from "zustand";
import { serverClient } from "../lib/server.ts";

interface ChatOptionsState {
  /** What each agent offers the composer, once it has answered. */
  readonly options: Readonly<Partial<Record<AgentId, AgentChatOptions>>>;
  /** Asks the agent once; a failed ask is retried the next time. */
  load(agentId: AgentId): void;
}

const asking = new Set<AgentId>();

export const useChatOptions = create<ChatOptionsState>((set, get) => ({
  options: {},
  load(agentId) {
    if (get().options[agentId] || asking.has(agentId)) return;
    asking.add(agentId);
    void serverClient()
      .then((client) => client.call("chat.options", { agentId }))
      .then((options) => set({ options: { ...get().options, [agentId]: options } }))
      .catch(() => undefined)
      .finally(() => asking.delete(agentId));
  },
}));
