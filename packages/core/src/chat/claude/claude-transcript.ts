import { type ChatItem, isCompactCommand, type SlashCommand, type ToolItem } from "@kosmos/contracts";
import { cleanPrompt } from "../../threads/claude-threads.ts";
import type { SessionSink } from "../agent-session.ts";
import { splitAttachmentLines } from "../attachment-prompt.ts";
import { inlineImage } from "../tool-image-store.ts";
import { describeClaudeTool, todoEntries } from "./claude-tools.ts";

/** Any message Claude Code emits or keeps in a transcript, read structurally: its shapes outgrow any type. */
export type ClaudeMessage = Readonly<Record<string, unknown>>;

type Block = Readonly<Record<string, unknown>>;

export interface ClaudeTranscript {
  /** A message from a live session. The user's own prompts are already in the conversation. */
  handle(message: ClaudeMessage): void;
  /** A message from a stored session, prompts included. */
  replay(message: ClaudeMessage): void;
}

interface StreamedBlock {
  readonly itemId: string;
  readonly startedAt: number;
}

/** Claude Code names failed API calls and its own notices as coming from this model. */
export const SYNTHETIC_MODEL = "<synthetic>";

/**
 * Turns Claude Code's messages into conversation items. Text and thinking arrive twice, streamed
 * and then whole, one block per message; the whole one settles what the stream started.
 */
export function createClaudeTranscript(sink: SessionSink, now: () => number): ClaudeTranscript {
  /** Blocks being streamed, by `<message id>:<block index>`. */
  const streaming = new Map<string, StreamedBlock>();
  /** Streamed items not yet settled by their whole message, oldest first, per message and kind. */
  const unsettled = new Map<string, string[]>();
  let streamMessageId = "";
  let contextWindow: number | null = null;
  let contextUsed = 0;
  let planItemId: string | null = null;
  /** Why a compaction just failed, which Claude Code then also says as a reply of its own. */
  let compactionError: string | null = null;
  /** How long Claude Code's requests keep the conversation cached, once one has said. */
  let cacheTtlMs: number | null = null;

  const streamEvent = (event: Block) => {
    const index = Number(event["index"]);
    const key = `${streamMessageId}:${index}`;
    if (event["type"] === "message_start") streamMessageId = text(record(event["message"])["id"]);
    else if (event["type"] === "content_block_start") startBlock(key, text(record(event["content_block"])["type"]));
    else if (event["type"] === "content_block_delta") appendDelta(key, record(event["delta"]));
    else if (event["type"] === "content_block_stop") stopBlock(key);
  };

  const startBlock = (key: string, type: string) => {
    const kind = type === "text" ? "assistant" : type === "thinking" ? "reasoning" : null;
    if (!kind) return;
    const itemId = `${kind}:${key}`;
    streaming.set(key, { itemId, startedAt: now() });
    queueFor(streamMessageId, kind).push(itemId);
    sink.upsert(kind === "assistant" ? assistant(itemId, "", true, now()) : reasoning(itemId, "", true, null, now()));
  };

  const appendDelta = (key: string, delta: Block) => {
    const block = streaming.get(key);
    const piece = delta["type"] === "text_delta" ? delta["text"] : delta["type"] === "thinking_delta" ? delta["thinking"] : null;
    if (block && typeof piece === "string") sink.appendText(block.itemId, piece);
  };

  const stopBlock = (key: string) => {
    const block = streaming.get(key);
    const item = block && sink.item(block.itemId);
    streaming.delete(key);
    if (item?.kind === "assistant") sink.upsert({ ...item, streaming: false });
    if (item?.kind === "reasoning") sink.upsert({ ...item, streaming: false, durationMs: now() - block!.startedAt });
  };

  const queueFor = (messageId: string, kind: string): string[] => {
    const key = `${messageId}:${kind}`;
    let queue = unsettled.get(key);
    if (!queue) unsettled.set(key, (queue = []));
    return queue;
  };

  /** The whole block's text is the last word: it replaces what streamed, or stands alone if nothing did. */
  const settleText = (messageId: string, uuid: string, index: number, kind: "assistant" | "reasoning", value: string) => {
    const streamedId = queueFor(messageId, kind).shift();
    const existing = streamedId ? sink.item(streamedId) : undefined;
    const itemId = streamedId ?? `${kind}:${uuid}:${index}`;
    if (value.trim() === "" && !existing) return;
    const createdAt = existing?.createdAt ?? now();
    if (kind === "assistant") sink.upsert(assistant(itemId, value, false, createdAt));
    else sink.upsert(reasoning(itemId, value, false, existing?.kind === "reasoning" ? existing.durationMs : null, createdAt));
  };

  const toolUse = (block: Block, parentId: string | null) => {
    const id = text(block["id"]);
    const name = text(block["name"]);
    const input = record(block["input"]);
    const todos = todoEntries(name, input);
    if (todos) {
      planItemId ??= `plan:${id}`;
      sink.upsert({ kind: "plan", id: planItemId, createdAt: sink.item(planItemId)?.createdAt ?? now(), entries: todos });
      return;
    }
    const tool: ToolItem = { kind: "tool", id, createdAt: now(), name, status: "running", output: null, images: [], exitCode: null, parentId, ...describeClaudeTool(name, input) };
    sink.upsert(tool);
  };

  const toolResult = (block: Block) => {
    const item = sink.item(text(block["tool_use_id"]));
    if (item?.kind !== "tool") return;
    sink.upsert({ ...item, status: block["is_error"] === true ? "failed" : "completed", output: resultText(block["content"]), images: resultImages(block["content"]) });
  };

  const assistantMessage = (message: ClaudeMessage) => {
    const body = record(message["message"]);
    const parentId = optional(message["parent_tool_use_id"]);
    const messageId = text(body["id"]);
    const uuid = text(message["uuid"]) || messageId;
    if (repeatsCompactionError(body)) return;
    for (const [index, block] of blocks(body["content"]).entries()) {
      if (block["type"] === "tool_use") toolUse(block, parentId);
      // A subagent's own words stay in its tool call's result; only its tool calls are listed.
      else if (parentId !== null) continue;
      else if (block["type"] === "text") settleText(messageId, uuid, index, "assistant", text(block["text"]));
      else if (block["type"] === "thinking") settleText(messageId, uuid, index, "reasoning", text(block["thinking"]));
    }
    if (parentId === null && body["model"] !== SYNTHETIC_MODEL) reportUsage(record(body["usage"]));
  };

  const repeatsCompactionError = (body: Block): boolean => {
    const said = blocks(body["content"]).map((block) => text(block["text"])).join("");
    const repeats = body["model"] === SYNTHETIC_MODEL && compactionError !== null && said === compactionError;
    if (repeats) compactionError = null;
    return repeats;
  };

  const reportUsage = (usage: Block) => {
    const used = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens"].reduce((sum, key) => sum + (Number(usage[key]) || 0), 0);
    if (used === 0) return;
    contextUsed = used;
    sink.usage({ used, max: contextWindow });
    cacheTtlMs = writtenCacheTtl(record(usage["cache_creation"])) ?? cacheTtlMs;
    // Every request reads the cache or writes it, and either way it then lasts that long again.
    if (cacheTtlMs !== null) sink.cached(now() + cacheTtlMs);
  };

  const userMessage = (message: ClaudeMessage, history: boolean) => {
    const content = record(message["message"])["content"];
    for (const block of blocks(content)) if (block["type"] === "tool_result") toolResult(block);
    if (history && message["parent_tool_use_id"] == null && !message["isMeta"]) replayPrompt(text(message["uuid"]), content, message["isQueuedCommand"] === true);
  };

  /** `steer` is Claude Code's own mark on a prompt it took up while a turn was running. */
  const replayPrompt = (uuid: string, content: unknown, steer: boolean) => {
    const typed = typeof content === "string" ? content : blocks(content).filter((block) => block["type"] === "text").map((block) => text(block["text"])).join("\n");
    const prompt = cleanPrompt(typed);
    // A compaction is in the conversation as itself; neither the command nor the summary is something the user said.
    if (prompt === null || prompt.startsWith(COMPACTION_SUMMARY_OPENING) || isCompactCommand({ text: prompt, attachments: [] })) return;
    planItemId = null;
    sink.upsert({ kind: "user", id: `user:${uuid}`, createdAt: now(), steer, ...splitAttachmentLines(prompt) });
  };

  const resultMessage = (message: ClaudeMessage) => {
    const windows = Object.values(record(message["modelUsage"])).map((usage) => Number(record(usage)["contextWindow"]) || 0);
    const window = Math.max(0, ...windows) || contextWindow;
    // The window's size only arrives with the first result; what was used is known before that.
    if (window !== contextWindow && contextUsed > 0) sink.usage({ used: contextUsed, max: window });
    contextWindow = window;
    planItemId = null;
    streaming.clear();
    unsettled.clear();
  };

  const compacted = (boundary: Block, uuid: unknown) => {
    const before = tokens(boundary["pre_tokens"] ?? boundary["preTokens"]);
    const after = tokens(boundary["post_tokens"] ?? boundary["postTokens"]);
    const id = typeof uuid === "string" ? { id: `compaction:${uuid}` } : {};
    sink.compaction({ status: "completed", trigger: boundary["trigger"] === "auto" ? "agent" : "user", before, after, ...id });
    contextUsed = after ?? 0;
    // A stored boundary doesn't say what was left; the next reply will.
    sink.usage(after === null ? null : { used: after, max: contextWindow });
  };

  const status = (message: ClaudeMessage) => {
    if (message["status"] === "compacting") sink.compaction({ status: "running" });
    if (message["compact_result"] !== "failed") return;
    compactionError = text(message["compact_error"]) || null;
    sink.compaction({ status: "failed", detail: compactionError });
  };

  const systemMessage = (message: ClaudeMessage) => {
    if (message["subtype"] === "compact_boundary") compacted(record(message["compact_metadata"] ?? message["compactMetadata"]), message["uuid"]);
    else if (message["subtype"] === "status") status(message);
    else if (message["subtype"] === "commands_changed") sink.commands(claudeCommands(message["commands"]));
  };

  const route = (message: ClaudeMessage, history: boolean) => {
    if (message["type"] === "assistant") assistantMessage(message);
    else if (message["type"] === "user") userMessage(message, history);
    else if (message["type"] === "stream_event" && message["parent_tool_use_id"] == null) streamEvent(record(message["event"]));
    else if (message["type"] === "result") resultMessage(message);
    else if (message["type"] === "system") systemMessage(message);
  };

  return { handle: (message) => route(message, false), replay: (message) => route(message, true) };
}

/** How the summary a compaction leaves behind begins, in the transcript as if the user had sent it. */
const COMPACTION_SUMMARY_OPENING = "This session is being continued from a previous conversation";

/** Claude Code's slash commands, skills included, as the composer lists them. */
export function claudeCommands(commands: unknown): SlashCommand[] {
  return blocks(commands).map((command) => ({ name: text(command["name"]), description: text(command["description"]), argumentHint: text(command["argumentHint"]) }));
}

const CACHE_TTLS_MS = { ephemeral_1h_input_tokens: 60 * 60_000, ephemeral_5m_input_tokens: 5 * 60_000 } as const;

/** How long the cache a request wrote lasts, from which kind it wrote; null when it wrote none. */
function writtenCacheTtl(creation: Block): number | null {
  if (Number(creation["ephemeral_1h_input_tokens"]) > 0) return CACHE_TTLS_MS.ephemeral_1h_input_tokens;
  return Number(creation["ephemeral_5m_input_tokens"]) > 0 ? CACHE_TTLS_MS.ephemeral_5m_input_tokens : null;
}

function tokens(value: unknown): number | null {
  return typeof value === "number" && value > 0 ? value : null;
}

function assistant(id: string, value: string, streaming: boolean, createdAt: number): ChatItem {
  return { kind: "assistant", id, createdAt, text: value, streaming };
}

function reasoning(id: string, value: string, streaming: boolean, durationMs: number | null, createdAt: number): ChatItem {
  return { kind: "reasoning", id, createdAt, text: value, streaming, durationMs };
}

/** A tool result's text; its pictures are read apart, and other blocks in it are left out. */
function resultText(content: unknown): string {
  if (typeof content === "string") return content;
  return blocks(content)
    .filter((block) => block["type"] === "text")
    .map((block) => text(block["text"]))
    .join("\n");
}

/** The pictures in a tool result, such as the one a Read opened or a screenshot a tool took. */
function resultImages(content: unknown): string[] {
  return blocks(content)
    .filter((block) => block["type"] === "image")
    .map((block) => record(block["source"]))
    .filter((source) => source["type"] === "base64")
    .map((source) => inlineImage(text(source["media_type"]), text(source["data"])));
}

function blocks(value: unknown): Block[] {
  return Array.isArray(value) ? value.filter((block): block is Block => typeof block === "object" && block !== null) : [];
}

function record(value: unknown): Block {
  return typeof value === "object" && value !== null ? (value as Block) : {};
}

function text(value: unknown): string {
  return typeof value === "string" ? value : "";
}

function optional(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}
