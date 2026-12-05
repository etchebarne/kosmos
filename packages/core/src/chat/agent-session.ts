import type {
  AgentChatOptions,
  AgentId,
  ChatAttachment,
  ChatItem,
  ChatRequest,
  ChatResponse,
  ChatUsage,
  SlashCommand,
  TurnSelection,
} from "@kosmos/contracts";
import type { AgentRuntime } from "../agents/agent-service.ts";
import type { CompactionReport } from "./compaction-log.ts";

/**
 * Where a session writes what its agent does. Every adapter speaks only this, so the chat service
 * never knows which agent it is driving.
 */
export interface SessionSink {
  /** Adds the item, or replaces the one with its id. Item ids are unique within the thread. */
  upsert(item: ChatItem): void;
  /** The item as it stands, streamed text included, so a session can finish what it started. */
  item(id: string): ChatItem | undefined;
  /** Appends streamed text to an assistant or reasoning item. */
  appendText(itemId: string, text: string): void;
  /** Appends streamed output to a tool item. */
  appendOutput(itemId: string, text: string): void;
  /** Asks the user. Resolves with their answer, or null once the request is withdrawn or its turn ends. */
  ask(request: ChatRequest): Promise<ChatResponse | null>;
  /** Takes back a request the agent settled on its own. */
  withdraw(requestId: string): void;
  /** How full the context is now; null once that's no longer known. */
  usage(usage: ChatUsage | null): void;
  /** The agent keeps the conversation cached until then, Unix ms. */
  cached(until: number): void;
  /** Where a compaction of the conversation stands; the agent's own or one it was asked for. */
  compaction(report: CompactionReport): void;
  /** The slash commands the session offers, whenever it says. */
  commands(commands: readonly SlashCommand[]): void;
}

export interface TurnInput {
  readonly text: string;
  readonly attachments: readonly ChatAttachment[];
  readonly selection: TurnSelection;
}

export interface TurnOutcome {
  readonly status: "completed" | "interrupted" | "failed";
  /** Why it failed, in words for the user. */
  readonly error?: string;
  /** The session can't take another turn; the next one resumes the thread in a new session. */
  readonly ended?: boolean;
}

/** One live conversation with an agent, usually a process of its own. */
export interface AgentSession {
  /** The agent's own id for this conversation, the one its history and `resume` use. */
  readonly nativeId: string;
  /** Runs one turn to its end, writing what happens to the sink. Never rejects. */
  run(turn: TurnInput): Promise<TurnOutcome>;
  /**
   * Puts a message into the running turn, for the agent to read between steps; `read` is called
   * when it has, before anything it does in answer is written. A turn that ends first forgets
   * the message unread. Rejects when it couldn't be put in; absent where the agent has no way to.
   */
  steer?(turn: TurnInput, read: () => void): Promise<void>;
  /**
   * Compacts the conversation as a turn of its own, reporting it to the sink as far as the agent
   * says how it goes. Never rejects; absent where the agent has no way to.
   */
  compact?(selection: TurnSelection): Promise<TurnOutcome>;
  /** Stops the running turn; `run` then resolves as interrupted. */
  interrupt(): Promise<void>;
  close(): void;
}

export interface OpenRequest {
  readonly runtime: AgentRuntime;
  readonly cwd: string;
  /** The session to continue, or null to begin a new one. Its past items are never written to the sink. */
  readonly resume: string | null;
  readonly selection: TurnSelection;
  /** The context size to compact at on its own, for an agent that can be told; null leaves it to the agent. */
  readonly autoCompactAt: number | null;
  readonly sink: SessionSink;
}

export interface HistoryRequest {
  readonly runtime: AgentRuntime;
  readonly nativeId: string;
  readonly cwd: string;
  /** Another program is running a turn on it, so its unfinished end is work under way, not work cut off. */
  readonly live: boolean;
}

/** A thread as its agent's history holds it. */
export interface StoredConversation {
  readonly items: ChatItem[];
  /** How full the context was left, where the history says. */
  readonly usage: ChatUsage | null;
  readonly cacheExpiresAt: number | null;
}

/** How Kosmos talks to one agent: what it offers, a thread's past, and live sessions. */
export interface AgentAdapter {
  readonly agent: AgentId;
  options(runtime: AgentRuntime): Promise<AgentChatOptions>;
  /** The slash commands on offer in a folder, asked without a session; absent where only a session can say. */
  commands?(runtime: AgentRuntime, cwd: string): Promise<SlashCommand[]>;
  open(request: OpenRequest): Promise<AgentSession>;
  /** A thread's conversation so far, from the agent's own history. */
  history(request: HistoryRequest): Promise<StoredConversation>;
}
