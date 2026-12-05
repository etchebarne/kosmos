import type { AgentId, ServerEvent, SlashCommand } from "@kosmos/contracts";

/** How long an answer asked of the agent stands before it's asked again, for commands added since. */
const ASKED_FRESH_MS = 5 * 60_000;

/**
 * The slash commands each agent offers in each folder. Asked of the agent before any session
 * runs there; a running session's own list replaces that and is told to whoever is listening.
 */
export interface CommandCatalog {
  list(agentId: AgentId, cwd: string): Promise<SlashCommand[]>;
  /** A session in the folder said what it offers. */
  learn(agentId: AgentId, cwd: string, commands: readonly SlashCommand[]): void;
}

export interface CommandCatalogOptions {
  /** Asks the agent itself; rejects when it can't be asked. */
  readonly ask: (agentId: AgentId, cwd: string) => Promise<SlashCommand[]>;
  readonly emit: (event: ServerEvent) => void;
  readonly now?: () => number;
}

interface Known {
  readonly commands: Promise<SlashCommand[]>;
  readonly at: number;
  /** Said by a session, which knows better than any ask and doesn't go stale. */
  readonly learned: boolean;
}

export function createCommandCatalog(options: CommandCatalogOptions): CommandCatalog {
  const now = options.now ?? Date.now;
  const known = new Map<string, Known>();

  const ask = (agentId: AgentId, cwd: string, key: string, fallback: Promise<SlashCommand[]>): Promise<SlashCommand[]> => {
    // What was known stands while the agent can't be asked.
    const commands = options.ask(agentId, cwd).then(listed, () => fallback);
    known.set(key, { commands, at: now(), learned: false });
    return commands;
  };

  return {
    list(agentId, cwd) {
      const key = `${agentId}\n${cwd}`;
      const entry = known.get(key);
      if (!entry) return ask(agentId, cwd, key, Promise.resolve([]));
      // The stale list answers now; the fresh one is there for the next ask.
      if (!entry.learned && now() - entry.at > ASKED_FRESH_MS) void ask(agentId, cwd, key, entry.commands);
      return entry.commands;
    },
    learn(agentId, cwd, commands) {
      const offered = listed(commands);
      known.set(`${agentId}\n${cwd}`, { commands: Promise.resolve(offered), at: now(), learned: true });
      options.emit({ name: "chat.commandsChanged", payload: { agentId, cwd, commands: offered } });
    },
  };
}

/** The commands worth offering, each name once: an agent's internal ones start with an underscore. */
function listed(commands: readonly SlashCommand[]): SlashCommand[] {
  const byName = new Map<string, SlashCommand>();
  for (const command of commands) if (command.name !== "" && !command.name.startsWith("_") && !byName.has(command.name)) byName.set(command.name, command);
  return [...byName.values()];
}
