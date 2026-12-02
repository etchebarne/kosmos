import type { ServerEvent, ServerInfo } from "@kosmos/contracts";
import { createAgentService, type AgentService } from "./agents/agent-service.ts";
import { createOnboarding, type Onboarding } from "./onboarding.ts";
import { describeServer } from "./server-info.ts";
import { createSettingsService, type SettingsService } from "./settings/settings-service.ts";
import { createAppState } from "./storage/app-state.ts";
import { openDatabase } from "./storage/database.ts";
import { usageProviders } from "./usage/usage-catalog.ts";
import { createUsageService, type UsageService } from "./usage/usage-service.ts";

/** The application: every state transition and policy decision lives behind this object. */
export interface Kosmos {
  serverInfo(): ServerInfo;
  readonly agents: AgentService;
  readonly onboarding: Onboarding;
  readonly settings: SettingsService;
  readonly usage: UsageService;
  onEvent(listener: (event: ServerEvent) => void): () => void;
  /** Stops polling and releases the database; call once, on the way out. */
  close(): void;
}

export interface KosmosOptions {
  readonly version: string;
  readonly startedAt: Date;
  readonly dataDir: string;
  /** The environment agents run with; Kosmos strips its own variables before passing it on. */
  readonly env: NodeJS.ProcessEnv;
}

export function createKosmos(options: KosmosOptions): Kosmos {
  const listeners = new Set<(event: ServerEvent) => void>();
  const emit = (event: ServerEvent) => listeners.forEach((listener) => listener(event));
  const db = openDatabase(options.dataDir);
  const agents = createAgentService({ env: options.env, emit });
  agents.refresh();
  const usage = createUsageService({ providers: usageProviders, runtime: (agentId) => agents.runtime(agentId), emit });
  const info = describeServer(options);
  return {
    serverInfo: () => info,
    agents,
    onboarding: createOnboarding(createAppState(db), () => new Date()),
    settings: createSettingsService(db, emit),
    usage,
    onEvent(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    close() {
      usage.dispose();
      db.close();
    },
  };
}
