import { z } from "zod";
import { AgentIdSchema } from "./agents.ts";
import { defineEvent } from "./event.ts";
import { defineMethod } from "./method.ts";

/**
 * How much an agent may do without asking, the same four steps for every agent; each adapter maps
 * them onto its own permission settings.
 */
export const AccessModeSchema = z.enum(["supervised", "acceptEdits", "auto", "full"]);
export type AccessMode = z.infer<typeof AccessModeSchema>;

/** A file sent along with a message, already on this machine. */
export const ChatAttachmentSchema = z.object({
  name: z.string(),
  mediaType: z.string(),
  path: z.string(),
});
export type ChatAttachment = z.infer<typeof ChatAttachmentSchema>;

/** What a turn runs with. A null model or effort leaves the choice to the agent. */
export const TurnSelectionSchema = z.object({
  model: z.string().nullable(),
  effort: z.string().nullable(),
  access: AccessModeSchema,
});
export type TurnSelection = z.infer<typeof TurnSelectionSchema>;

/** Something the agent does when a message begins with a slash and its name. */
export const SlashCommandSchema = z.object({
  /** Without the slash. */
  name: z.string(),
  description: z.string(),
  /** What it takes after its name, such as `<file>`; empty when nothing. */
  argumentHint: z.string(),
});
export type SlashCommand = z.infer<typeof SlashCommandSchema>;

export const EffortOptionSchema = z.object({ id: z.string(), name: z.string() });
export type EffortOption = z.infer<typeof EffortOptionSchema>;

export const ModelOptionSchema = z.object({
  id: z.string(),
  name: z.string(),
  description: z.string().nullable(),
  /** Empty when the model's reasoning can't be set. */
  efforts: z.array(EffortOptionSchema),
  defaultEffort: z.string().nullable(),
});
export type ModelOption = z.infer<typeof ModelOptionSchema>;

/** What the composer can offer for one agent, asked of the agent itself. */
export const AgentChatOptionsSchema = z.object({
  agent: AgentIdSchema,
  models: z.array(ModelOptionSchema),
  defaultModel: z.string().nullable(),
  /** The access modes this agent can honor, loosest last. */
  accessModes: z.array(AccessModeSchema),
  images: z.boolean(),
});
export type AgentChatOptions = z.infer<typeof AgentChatOptionsSchema>;

const itemBase = {
  /** Unique within its thread. */
  id: z.string(),
  /** Unix ms; 0 when the agent's history doesn't say. */
  createdAt: z.number(),
};

export const UserItemSchema = z.object({
  ...itemBase,
  kind: z.literal("user"),
  text: z.string(),
  attachments: z.array(ChatAttachmentSchema),
  /** Sent into a turn already running, rather than starting one. */
  steer: z.boolean(),
});
export type UserItem = z.infer<typeof UserItemSchema>;

export const AssistantItemSchema = z.object({
  ...itemBase,
  kind: z.literal("assistant"),
  text: z.string(),
  streaming: z.boolean(),
});
export type AssistantItem = z.infer<typeof AssistantItemSchema>;

export const ReasoningItemSchema = z.object({
  ...itemBase,
  kind: z.literal("reasoning"),
  text: z.string(),
  streaming: z.boolean(),
  /** How long the thinking took, once it's over and when it was timed. */
  durationMs: z.number().nullable(),
});
export type ReasoningItem = z.infer<typeof ReasoningItemSchema>;

/** What a tool call does, so every agent's tools read the same; `other` keeps the agent's own name. */
export const ToolKindSchema = z.enum(["command", "read", "edit", "search", "fetch", "agent", "mcp", "other"]);
export type ToolKind = z.infer<typeof ToolKindSchema>;

export const ToolStatusSchema = z.enum(["running", "completed", "failed", "declined"]);
export type ToolStatus = z.infer<typeof ToolStatusSchema>;

/** One file's change: the text before and after, or a unified patch when that's all the agent gives. */
export const FileDiffSchema = z.object({
  path: z.string(),
  oldText: z.string().nullable(),
  newText: z.string().nullable(),
  patch: z.string().nullable(),
});
export type FileDiff = z.infer<typeof FileDiffSchema>;

export const ToolItemSchema = z.object({
  ...itemBase,
  kind: z.literal("tool"),
  tool: ToolKindSchema,
  /** The agent's own name for the tool (`Bash`, `apply_patch`). */
  name: z.string(),
  /** The one line that says what this call does: the command, the file, the query. */
  title: z.string(),
  status: ToolStatusSchema,
  /** The call's arguments as text worth reading, when the title doesn't already say it all. */
  input: z.string().nullable(),
  output: z.string().nullable(),
  /** Pictures the call returned or looked at, as files on the server's machine; `chat.image` reads one. */
  images: z.array(z.string()),
  diffs: z.array(FileDiffSchema),
  exitCode: z.number().nullable(),
  /** The `agent` tool item this call ran under, for a subagent's work. */
  parentId: z.string().nullable(),
});
export type ToolItem = z.infer<typeof ToolItemSchema>;

export const PlanEntrySchema = z.object({
  text: z.string(),
  status: z.enum(["pending", "inProgress", "completed"]),
});
export type PlanEntry = z.infer<typeof PlanEntrySchema>;

/** The agent's own to-do list for the task, replaced whole each time it changes. */
export const PlanItemSchema = z.object({
  ...itemBase,
  kind: z.literal("plan"),
  entries: z.array(PlanEntrySchema),
});
export type PlanItem = z.infer<typeof PlanItemSchema>;

/** Something that happened to the conversation rather than in it: a failed turn, a stop. */
export const NoticeItemSchema = z.object({
  ...itemBase,
  kind: z.literal("notice"),
  level: z.enum(["info", "warning", "error"]),
  /** Set when the notice ends its turn early: the user stopped it, or it failed. */
  ends: z.enum(["interrupted", "failed"]).nullable(),
  text: z.string(),
});
export type NoticeItem = z.infer<typeof NoticeItemSchema>;

/** Who set a compaction off: the user, the agent on its own, or Kosmos for a thread left idle. */
export const CompactionTriggerSchema = z.enum(["user", "agent", "idle"]);
export type CompactionTrigger = z.infer<typeof CompactionTriggerSchema>;

/** The agent summarizing the conversation so far, to make room in its context. */
export const CompactionItemSchema = z.object({
  ...itemBase,
  kind: z.literal("compaction"),
  trigger: CompactionTriggerSchema,
  status: z.enum(["running", "completed", "failed", "stopped"]),
  /** The context's size in tokens going in and coming out, where the agent says. */
  before: z.number().nullable(),
  after: z.number().nullable(),
  /** Why it failed or stopped. */
  detail: z.string().nullable(),
});
export type CompactionItem = z.infer<typeof CompactionItemSchema>;

export const ChatItemSchema = z.discriminatedUnion("kind", [
  UserItemSchema,
  AssistantItemSchema,
  ReasoningItemSchema,
  ToolItemSchema,
  PlanItemSchema,
  NoticeItemSchema,
  CompactionItemSchema,
]);
export type ChatItem = z.infer<typeof ChatItemSchema>;

export const ApprovalOptionSchema = z.object({
  id: z.string(),
  label: z.string(),
  intent: z.enum(["allow", "allowAlways", "deny"]),
});
export type ApprovalOption = z.infer<typeof ApprovalOptionSchema>;

/** The agent wants to do something its access mode doesn't cover. */
export const ApprovalRequestSchema = z.object({
  kind: z.literal("approval"),
  id: z.string(),
  /** The tool item this is about, when there is one. */
  itemId: z.string().nullable(),
  title: z.string(),
  /** The command, path or explanation being approved. */
  detail: z.string().nullable(),
  options: z.array(ApprovalOptionSchema),
});
export type ApprovalRequest = z.infer<typeof ApprovalRequestSchema>;

export const QuestionSchema = z.object({
  id: z.string(),
  header: z.string().nullable(),
  question: z.string(),
  options: z.array(z.object({ label: z.string(), description: z.string().nullable() })),
  multiSelect: z.boolean(),
});
export type Question = z.infer<typeof QuestionSchema>;

/** The agent is asking the user to choose before it goes on. */
export const QuestionRequestSchema = z.object({
  kind: z.literal("question"),
  id: z.string(),
  questions: z.array(QuestionSchema),
});
export type QuestionRequest = z.infer<typeof QuestionRequestSchema>;

export const ChatRequestSchema = z.discriminatedUnion("kind", [ApprovalRequestSchema, QuestionRequestSchema]);
export type ChatRequest = z.infer<typeof ChatRequestSchema>;

export const ChatResponseSchema = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("approval"), optionId: z.string() }),
  /** Each question's chosen labels, or what the user typed instead, by question id. */
  z.object({ kind: z.literal("question"), answers: z.record(z.string(), z.array(z.string())) }),
]);
export type ChatResponse = z.infer<typeof ChatResponseSchema>;

/** How full the model's context is, in tokens. */
export const ChatUsageSchema = z.object({ used: z.number(), max: z.number().nullable() });
export type ChatUsage = z.infer<typeof ChatUsageSchema>;

/** What a message sent while a turn runs does: join that turn, or wait for it to end. */
export const FollowUpSchema = z.enum(["steer", "queue"]);
export type FollowUp = z.infer<typeof FollowUpSchema>;

/** A message sent while a turn was running, not yet in the conversation. */
export const QueuedMessageSchema = z.object({
  id: z.string(),
  text: z.string(),
  attachments: z.array(ChatAttachmentSchema),
});
export type QueuedMessage = z.infer<typeof QueuedMessageSchema>;

/** Everything about a thread's session that isn't a conversation item; small, so it's sent whole. */
export const ChatStateSchema = z.object({
  status: z.enum(["idle", "running"]),
  /** Unix ms, while a turn runs. */
  turnStartedAt: z.number().nullable(),
  requests: z.array(ChatRequestSchema),
  queued: z.array(QueuedMessageSchema),
  /** Sent into the running turn, which hasn't read them yet; the agent reads between steps. */
  steering: z.array(QueuedMessageSchema),
  /** The queue waits for the user: they stopped a turn, or one failed, with messages still queued. */
  queueHeld: z.boolean(),
  /**
   * Another app is running a turn on this thread. Its work shows as it's written to the agent's
   * history, but the turn isn't Kosmos's to steer, stop or add to until it ends.
   */
  elsewhere: z.boolean(),
  /** The running turn is a compaction the user asked for, which takes no steers. */
  compacting: z.boolean(),
  usage: ChatUsageSchema.nullable(),
  /** Unix ms until which the agent keeps the conversation cached, where it says; past it, the whole context is paid for again. */
  cacheExpiresAt: z.number().nullable(),
});
export type ChatState = z.infer<typeof ChatStateSchema>;

export const ChatSnapshotSchema = z.object({
  threadId: z.string(),
  agent: AgentIdSchema,
  cwd: z.string(),
  /** Counts every change to this thread; a change at or below a snapshot's revision is already in it. */
  revision: z.number().int().nonnegative(),
  items: z.array(ChatItemSchema),
  state: ChatStateSchema,
});
export type ChatSnapshot = z.infer<typeof ChatSnapshotSchema>;

export const ChatChangeSchema = z.discriminatedUnion("type", [
  /** Adds the item, or replaces the one with its id. */
  z.object({ type: z.literal("item"), item: ChatItemSchema }),
  /** Streamed text to append to an assistant or reasoning item. */
  z.object({ type: z.literal("text"), itemId: z.string(), text: z.string() }),
  /** Streamed output to append to a tool item. */
  z.object({ type: z.literal("output"), itemId: z.string(), text: z.string() }),
  z.object({ type: z.literal("state"), state: ChatStateSchema }),
  /** The whole conversation, read again from the agent's history after another app took the thread on. */
  z.object({ type: z.literal("items"), items: z.array(ChatItemSchema) }),
]);
export type ChatChange = z.infer<typeof ChatChangeSchema>;

export const ChatChangedSchema = z.object({
  threadId: z.string(),
  revision: z.number().int().nonnegative(),
  change: ChatChangeSchema,
});
export type ChatChanged = z.infer<typeof ChatChangedSchema>;

const MessageSchema = z.object({
  text: z.string().max(1024 * 1024),
  attachments: z.array(ChatAttachmentSchema).max(50),
  selection: TurnSelectionSchema,
});

const NoResultSchema = z.object({});

export const chatOptions = defineMethod({
  name: "chat.options",
  params: z.object({ agentId: AgentIdSchema }),
  result: AgentChatOptionsSchema,
});

/** The folder's slash commands for an agent, as far as they're known before a session there says. */
export const chatCommands = defineMethod({
  name: "chat.commands",
  params: z.object({ agentId: AgentIdSchema, cwd: z.string() }),
  result: z.object({ commands: z.array(SlashCommandSchema) }),
});

/** The thread's conversation so far, read from the agent's history unless its session is live here. */
export const chatOpen = defineMethod({
  name: "chat.open",
  params: z.object({ threadId: z.string() }),
  result: ChatSnapshotSchema,
});

/** Starts a new thread in a folder with its first message; answers once the agent has named the session. */
export const chatStart = defineMethod({
  name: "chat.start",
  params: MessageSchema.extend({ agentId: AgentIdSchema, cwd: z.string() }),
  result: z.object({ threadId: z.string() }),
});

/**
 * Sends a message to a thread, resuming its session if needed; `followUp` says what it does to a
 * turn already running. `compactFirst` compacts an idle thread and sends the message after.
 */
export const chatSend = defineMethod({
  name: "chat.send",
  params: MessageSchema.extend({ threadId: z.string(), followUp: FollowUpSchema, compactFirst: z.boolean() }),
  result: NoResultSchema,
});

export const chatInterrupt = defineMethod({
  name: "chat.interrupt",
  params: z.object({ threadId: z.string() }),
  result: NoResultSchema,
});

export const chatRespond = defineMethod({
  name: "chat.respond",
  params: z.object({ threadId: z.string(), requestId: z.string(), response: ChatResponseSchema }),
  result: NoResultSchema,
});

export const chatUnqueue = defineMethod({
  name: "chat.unqueue",
  params: z.object({ threadId: z.string(), messageId: z.string() }),
  result: NoResultSchema,
});

/** Sends a queued message at once: into the running turn, or as a turn of its own. */
export const chatSendNow = defineMethod({
  name: "chat.sendNow",
  params: z.object({ threadId: z.string(), messageId: z.string() }),
  result: NoResultSchema,
});

/** Lets a held queue go on. */
export const chatResume = defineMethod({
  name: "chat.resume",
  params: z.object({ threadId: z.string() }),
  result: NoResultSchema,
});

/** Keeps bytes that have no path of their own (a pasted image) so they can be attached. */
export const attachmentsSave = defineMethod({
  name: "attachments.save",
  params: z.object({
    name: z.string().max(255),
    mediaType: z.string().max(255),
    /** Base64. */
    data: z.string().max(64 * 1024 * 1024),
  }),
  result: ChatAttachmentSchema,
});

/**
 * A picture a conversation shows, read from the server's machine: one a reply points at, or one a
 * tool call holds. Only a file that is a picture is read.
 */
export const chatImage = defineMethod({
  name: "chat.image",
  params: z.object({
    threadId: z.string(),
    /** As the conversation has it: an absolute path, one relative to the thread's folder, or a `file:` URL. */
    source: z.string().max(4096),
  }),
  result: z.object({
    mediaType: z.string(),
    /** Base64. */
    data: z.string(),
  }),
});

export const chatChanged = defineEvent({ name: "chat.changed", payload: ChatChangedSchema });

/** An agent's slash commands in a folder, said by a session running there. */
export const chatCommandsChanged = defineEvent({
  name: "chat.commandsChanged",
  payload: z.object({ agentId: AgentIdSchema, cwd: z.string(), commands: z.array(SlashCommandSchema) }),
});

/** Below this much context, a thread left idle isn't worth compacting: sending it whole again costs little. */
export const IDLE_COMPACTION_MIN_TOKENS = 200_000;

const COMPACT_COMMAND = /^\/compact$/i;
const SLASH_COMMAND = /^\/[\w:-]+(\s|$)/;

/** The message runs a slash command, which is a turn of its own rather than something to say to a running one. */
export function isSlashCommand(message: { readonly text: string; readonly attachments: readonly unknown[] }): boolean {
  return message.attachments.length === 0 && SLASH_COMMAND.test(message.text.trim());
}

/** The message is the bare compact command: a compaction of the thread rather than something said in it. */
export function isCompactCommand(message: { readonly text: string; readonly attachments: readonly unknown[] }): boolean {
  return message.attachments.length === 0 && COMPACT_COMMAND.test(message.text.trim());
}

/** The state of a thread nobody has talked to here yet. */
export const IDLE_CHAT_STATE: ChatState = { status: "idle", turnStartedAt: null, requests: [], queued: [], steering: [], queueHeld: false, elsewhere: false, compacting: false, usage: null, cacheExpiresAt: null };

/** The snapshot with one change applied; the single definition of what each change means. */
export function applyChatChange(snapshot: ChatSnapshot, changed: ChatChanged): ChatSnapshot {
  if (changed.revision <= snapshot.revision) return snapshot;
  const next = { ...snapshot, revision: changed.revision };
  const { change } = changed;
  switch (change.type) {
    case "item":
      return { ...next, items: upsertItem(snapshot.items, change.item) };
    case "text":
      return { ...next, items: snapshot.items.map((item) => (item.id === change.itemId ? withText(item, change.text) : item)) };
    case "output":
      return { ...next, items: snapshot.items.map((item) => (item.id === change.itemId ? withOutput(item, change.text) : item)) };
    case "state":
      return { ...next, state: change.state };
    case "items":
      return { ...next, items: change.items };
  }
}

function upsertItem(items: readonly ChatItem[], item: ChatItem): ChatItem[] {
  const index = items.findIndex((existing) => existing.id === item.id);
  return index === -1 ? [...items, item] : items.with(index, item);
}

function withText(item: ChatItem, text: string): ChatItem {
  return item.kind === "assistant" || item.kind === "reasoning" ? { ...item, text: item.text + text } : item;
}

function withOutput(item: ChatItem, text: string): ChatItem {
  return item.kind === "tool" ? { ...item, output: (item.output ?? "") + text } : item;
}
