import { homedir } from "node:os";
import type { Branches, ChatAttachment, FolderListing, ServerEvent, ServerInfo } from "@kosmos/contracts";
import { agentCatalog } from "./agents/catalog.ts";
import { createAgentService, type AgentService } from "./agents/agent-service.ts";
import { agentAdapters } from "./chat/adapter-catalog.ts";
import { createAttachmentStore } from "./chat/attachment-store.ts";
import { type ChatService, createChatService } from "./chat/chat-service.ts";
import { createToolImageStore } from "./chat/tool-image-store.ts";
import { createTurnJournal } from "./chat/turn-journal.ts";
import { listBranches, switchBranch } from "./git/branches.ts";
import { childEnvironment } from "./host/child-environment.ts";
import { stopLeftoverProcesses } from "./host/leftover-processes.ts";
import { createOnboarding, type Onboarding } from "./onboarding.ts";
import { describeServer } from "./server-info.ts";
import { createServerLifetime, type ServerLifetime, type ServerLifetimeOptions } from "./server-lifetime.ts";
import { createSettingsService, type SettingsService } from "./settings/settings-service.ts";
import { createAppState } from "./storage/app-state.ts";
import { openDatabase } from "./storage/database.ts";
import { threadSources } from "./threads/thread-catalog.ts";
import { createThreadIndex, type ThreadIndex } from "./threads/thread-index.ts";
import { createThreadWatch } from "./threads/thread-watch.ts";
import { usageProviders } from "./usage/usage-catalog.ts";
import { createUsageService, type UsageService } from "./usage/usage-service.ts";
import { listFolders } from "./workspaces/folder-listing.ts";
import { createWorkspaceService, type WorkspaceService } from "./workspaces/workspace-service.ts";
import { createWorkspaceStorage } from "./workspaces/workspace-storage.ts";

/** The application: every state transition and policy decision lives behind this object. */
export interface Kosmos {
  serverInfo(): ServerInfo;
  readonly agents: AgentService;
  readonly onboarding: Onboarding;
  readonly settings: SettingsService;
  readonly usage: UsageService;
  readonly threads: ThreadIndex;
  readonly chat: ChatService;
  readonly workspaces: WorkspaceService;
  /** The folders in `path` on this machine, or in the home folder when it's null. */
  folders(path: string | null): Promise<FolderListing>;
  readonly branches: BranchService;
  saveAttachment(name: string, mediaType: string, base64: string): Promise<ChatAttachment>;
  onEvent(listener: (event: ServerEvent) => void): () => void;
  /** When a server with no window attached may go: once nothing is running. The transport says who is attached. */
  lifetime(options: Pick<ServerLifetimeOptions, "attached" | "leave">): ServerLifetime;
  /** Stops polling and releases the database; call once, on the way out. */
  close(): void;
}

export interface BranchService {
  list(cwd: string): Promise<Branches>;
  switch(cwd: string, branch: string): Promise<Branches>;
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
  const appState = createAppState(db);
  const agents = createAgentService({ env: options.env, emit });
  agents.refresh();
  const usage = createUsageService({ providers: usageProviders, runtime: (agentId) => agents.runtime(agentId), emit });
  const env = childEnvironment(options.env, options.env["PATH"] ?? "");
  const workspaces = createWorkspaceService({ storage: createWorkspaceStorage(db, appState), emit, foldersChanged: () => threads.refresh(true) });
  const running = (threadId: string) => (chat.runs(threadId) ? "here" : watch.running().has(threadId) ? "elsewhere" : null);
  const threads: ThreadIndex = createThreadIndex({ db, env, sources: threadSources, emit, workspaceFolder: workspaces.containing, running });
  threads.refresh();
  const settings = createSettingsService(db, emit);
  const chat: ChatService = createChatService({
    adapters: agentAdapters,
    runtime: (agentId) => agents.runtime(agentId),
    agentName: (agentId) => agentCatalog[agentId].name,
    threads,
    settings: () => settings.read().chat,
    journal: createTurnJournal(db),
    images: createToolImageStore(options.dataDir),
    elsewhere: () => watch.running(),
    emit,
  });
  const watch = createThreadWatch({
    sources: threadSources,
    env,
    ready: stopLeftoverProcesses(appState),
    changed(elsewhere, turns) {
      chat.follow(elsewhere);
      // A turn begun elsewhere may be on a thread not yet listed, and one that ended has a newer title and age.
      if (turns) threads.refresh(true);
    },
  });
  const attachments = createAttachmentStore(options.dataDir);
  const gitEnvironment = async () => (await agents.runtime("claude"))?.env ?? env;
  const info = describeServer(options);
  return {
    serverInfo: () => info,
    agents,
    onboarding: createOnboarding(appState, () => new Date()),
    settings,
    usage,
    threads,
    chat,
    workspaces,
    folders: (path) => listFolders(path ?? homedir()),
    branches: {
      list: async (cwd) => listBranches(cwd, await gitEnvironment()),
      switch: async (cwd, branch) => switchBranch(cwd, branch, await gitEnvironment()),
    },
    saveAttachment: attachments.save,
    lifetime(transport) {
      const lifetime = createServerLifetime({ ...transport, working: chat.working });
      // A turn ending is the other thing, besides a window closing, that can leave the server idle.
      listeners.add((event) => event.name === "chat.changed" && event.payload.change.type === "state" && lifetime.consider());
      return lifetime;
    },
    onEvent(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    close() {
      watch.dispose();
      chat.dispose();
      usage.dispose();
      db.close();
    },
  };
}
