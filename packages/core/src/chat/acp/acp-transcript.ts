import type { PlanEntry } from "@kosmos/contracts";
import type { SessionSink } from "../agent-session.ts";
import { splitAttachmentLines } from "../attachment-prompt.ts";
import { type Json, list, optional, record, text } from "./acp-message.ts";
import { mergeToolCall, newToolItem, toolItemId } from "./acp-tool-call.ts";

export interface AcpTranscriptOptions {
  /** Starts the ids of the items it makes, so a stored conversation's never meet a live session's. */
  readonly scope: string;
  /** A stored conversation being read back: the user's prompts are part of it, and nothing is timed. */
  readonly stored: boolean;
  readonly now: () => number;
}

export interface AcpTranscript {
  /** One `session/update`. */
  handle(update: Json): void;
  /** A tool call as a permission request describes it, which can be the first word of it. Returns its item's id. */
  toolCall(call: Json): string;
  /** The user said no to this call; when the agent then fails it, it reads as declined. */
  declined(toolCallId: string): void;
  /** Settles what the turn left streaming. */
  endTurn(): void;
}

type TextKind = "user" | "assistant" | "reasoning";

interface OpenText {
  readonly kind: TextKind;
  readonly itemId: string;
  readonly messageId: string | null;
  readonly startedAt: number;
  /** A prompt as sent, attachment lines and all. */
  prompt: string;
}

const CHUNK_KINDS: Readonly<Record<string, TextKind>> = { user_message_chunk: "user", agent_message_chunk: "assistant", agent_thought_chunk: "reasoning" };
const PLAN_STATUS: Readonly<Record<string, PlanEntry["status"]>> = { pending: "pending", in_progress: "inProgress", completed: "completed" };

/**
 * Turns an agent's session updates into conversation items. Text comes in chunks with nothing to
 * mark where a message ends, so a run of chunks is one item until anything else happens.
 */
export function createAcpTranscript(sink: SessionSink, options: AcpTranscriptOptions): AcpTranscript {
  const declined = new Set<string>();
  let open: OpenText | null = null;
  let planItemId: string | null = null;
  let made = 0;

  const newId = (kind: string) => `${options.scope}:${kind}:${++made}`;

  const closeText = () => {
    const item = open && sink.item(open.itemId);
    if (item?.kind === "assistant") sink.upsert({ ...item, streaming: false });
    if (item?.kind === "reasoning") sink.upsert({ ...item, streaming: false, durationMs: options.stored ? null : options.now() - open!.startedAt });
    open = null;
  };

  const startText = (kind: TextKind, messageId: string | null, piece: string) => {
    closeText();
    open = { kind, itemId: newId(kind), messageId, startedAt: options.now(), prompt: piece };
    const base = { id: open.itemId, createdAt: options.now() };
    if (kind === "user") sink.upsert({ ...base, kind, steer: false, ...splitAttachmentLines(piece) });
    else if (kind === "assistant") sink.upsert({ ...base, kind, text: piece, streaming: true });
    else sink.upsert({ ...base, kind, text: piece, streaming: true, durationMs: null });
  };

  const growPrompt = (current: OpenText, piece: string) => {
    current.prompt += piece;
    sink.upsert({ kind: "user", id: current.itemId, createdAt: options.now(), steer: false, ...splitAttachmentLines(current.prompt) });
  };

  const chunk = (kind: TextKind, update: Json) => {
    // A live session's prompts are already in the conversation: the chat puts them there itself.
    if (kind === "user" && !options.stored) return;
    const piece = chunkText(record(update["content"]));
    const messageId = optional(update["messageId"]);
    if (open?.kind !== kind || open.messageId !== messageId) {
      if (piece) startText(kind, messageId, piece);
    } else if (kind === "user") growPrompt(open, piece);
    else sink.appendText(open.itemId, piece);
    if (kind === "user") planItemId = null;
  };

  const toolCall = (call: Json): string => {
    closeText();
    const toolCallId = text(call["toolCallId"]);
    const id = toolItemId(toolCallId);
    const existing = sink.item(id);
    const merged = mergeToolCall(existing?.kind === "tool" ? existing : newToolItem(id, options.now()), call);
    sink.upsert(declined.has(toolCallId) && merged.status === "failed" ? { ...merged, status: "declined" } : merged);
    return id;
  };

  const plan = (update: Json) => {
    closeText();
    planItemId ??= newId("plan");
    const entries = list(update["entries"]).map((entry) => ({ text: text(entry["content"]), status: PLAN_STATUS[text(entry["status"])] ?? "pending" }));
    sink.upsert({ kind: "plan", id: planItemId, createdAt: sink.item(planItemId)?.createdAt ?? options.now(), entries });
  };

  const usage = (update: Json) => {
    if (options.stored || typeof update["used"] !== "number") return;
    sink.usage({ used: update["used"], max: typeof update["size"] === "number" ? update["size"] : null });
  };

  return {
    handle(update) {
      const type = text(update["sessionUpdate"]);
      const chunkKind = CHUNK_KINDS[type];
      if (chunkKind) chunk(chunkKind, update);
      else if (type === "tool_call" || type === "tool_call_update") toolCall(update);
      else if (type === "plan") plan(update);
      else if (type === "usage_update") usage(update);
    },
    toolCall,
    declined: (toolCallId) => void declined.add(toolCallId),
    endTurn() {
      closeText();
      planItemId = null;
    },
  };
}

/** A chunk's text. Pictures and other content in a message have no place in a conversation item yet. */
function chunkText(content: Json): string {
  return content["type"] === "text" ? text(content["text"]) : "";
}
