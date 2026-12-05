import type { AgentId, SlashCommand } from "@kosmos/contracts";
import { create } from "zustand";
import { serverClient } from "../lib/server.ts";

interface SlashCommandsState {
  /** What each agent offers in each folder, by `commandsKey`. */
  readonly commands: Readonly<Record<string, readonly SlashCommand[]>>;
  /** Asks the server, which answers from what it knows and keeps that fresh; a session's own list arrives by itself. */
  load(agentId: AgentId, cwd: string): void;
}

export function commandsKey(agentId: AgentId, cwd: string): string {
  return `${agentId}\n${cwd}`;
}

const asking = new Set<string>();
let subscribed: Promise<void> | null = null;

export const useSlashCommands = create<SlashCommandsState>((set, get) => {
  const keep = (key: string, commands: readonly SlashCommand[]) => set({ commands: { ...get().commands, [key]: commands } });
  const subscribe = () => {
    subscribed ??= serverClient().then((client) => void client.on("chat.commandsChanged", ({ agentId, cwd, commands }) => keep(commandsKey(agentId, cwd), commands)));
    return subscribed;
  };
  return {
    commands: {},
    load(agentId, cwd) {
      const key = commandsKey(agentId, cwd);
      if (asking.has(key)) return;
      asking.add(key);
      void subscribe()
        .then(serverClient)
        .then((client) => client.call("chat.commands", { agentId, cwd }))
        .then(({ commands }) => keep(key, commands))
        .catch(() => undefined)
        .finally(() => asking.delete(key));
    },
  };
});
