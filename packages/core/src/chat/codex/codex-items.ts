import type { ChatItem, FileDiff, ToolItem, ToolKind, ToolStatus } from "@kosmos/contracts";
import { splitAttachmentLines } from "../attachment-prompt.ts";
import { inlineImage } from "../tool-image-store.ts";
import { lookup, numeric, optional, record, records, strings, text, type Wire } from "./codex-wire.ts";

export interface ItemContext {
  readonly turnId: string;
  /** When the item began, for one that doesn't say. */
  readonly createdAt: number;
  /** Still being written: its text is streaming, and a call without a status of its own is running. */
  readonly open: boolean;
}

/** Codex's item ids are only promised unique within their turn. */
export function itemId(turnId: string, id: string): string {
  return `${turnId}:${id}`;
}

/** One of Codex's thread items as a conversation item; null for the kinds a conversation doesn't show. */
export function codexChatItem(item: Wire, context: ItemContext): ChatItem | null {
  const map = lookup(ITEMS, text(item["type"]));
  if (!map) return null;
  const base = { id: itemId(context.turnId, text(item["id"])), createdAt: numeric(item["startedAtMs"]) ?? context.createdAt };
  return map(item, base, context.open);
}

interface ItemBase {
  readonly id: string;
  readonly createdAt: number;
}

type ItemMapper = (item: Wire, base: ItemBase, open: boolean) => ChatItem;

const ITEMS: Readonly<Record<string, ItemMapper>> = {
  userMessage: (item, base) => ({ ...base, kind: "user", steer: false, ...splitAttachmentLines(typedText(item)) }),
  agentMessage: (item, base, open) => ({ ...base, kind: "assistant", text: text(item["text"]), streaming: open }),
  // A plan proposed in plan mode is prose, unlike the step list `turn/plan/updated` carries.
  plan: (item, base, open) => ({ ...base, kind: "assistant", text: text(item["text"]), streaming: open }),
  reasoning: (item, base, open) => ({ ...base, kind: "reasoning", text: reasoningText(item), streaming: open, durationMs: open ? null : duration(item) }),
  // Read back from a stored thread, which doesn't say who asked for it; a live one is reported as it happens.
  contextCompaction: (_item, base) => ({ ...base, kind: "compaction", trigger: "agent", status: "completed", before: null, after: null, detail: null }),
  commandExecution: (item, base) =>
    tool(base, "command", "shell", shellCommand(text(item["command"])), status(item["status"]), { output: optional(item["aggregatedOutput"]), exitCode: numeric(item["exitCode"]) }),
  fileChange: (item, base) => {
    const diffs = records(item["changes"]).map(fileDiff);
    return tool(base, "edit", "apply_patch", diffs.map((diff) => diff.path).join(", "), status(item["status"]), { diffs });
  },
  mcpToolCall: (item, base) =>
    tool(base, "mcp", text(item["tool"]), `${text(item["server"])} · ${text(item["tool"])}`, status(item["status"]), { input: prettyArguments(item["arguments"]), output: mcpOutput(item), images: contentImages(record(item["result"])["content"]) }),
  dynamicToolCall: (item, base) =>
    tool(base, "other", text(item["tool"]), text(item["tool"]), status(item["status"]), { input: prettyArguments(item["arguments"]), output: contentText(item["contentItems"]), images: contentImages(item["contentItems"]) }),
  collabAgentToolCall: (item, base) =>
    tool(base, "agent", text(item["tool"]), firstLine(text(item["prompt"])) || text(item["tool"]), status(item["status"]), { input: optional(item["prompt"]) }),
  webSearch: (item, base, open) => tool(base, "search", "web_search", searchTitle(item), openStatus(open), {}),
  imageView: (item, base, open) => tool(base, "read", "view_image", text(item["path"]), openStatus(open), { images: [text(item["path"])].filter(Boolean) }),
};

type ToolDetails = Partial<Pick<ToolItem, "input" | "output" | "images" | "diffs" | "exitCode">>;

function tool(base: ItemBase, kind: ToolKind, name: string, title: string, toolStatus: ToolStatus, details: ToolDetails): ToolItem {
  return { ...base, kind: "tool", tool: kind, name, title, status: toolStatus, input: null, output: null, images: [], diffs: [], exitCode: null, parentId: null, ...details };
}

const STATUSES: Readonly<Record<string, ToolStatus>> = { inProgress: "running", completed: "completed", failed: "failed", declined: "declined" };

function status(value: unknown): ToolStatus {
  return lookup(STATUSES, text(value)) ?? "completed";
}

function openStatus(open: boolean): ToolStatus {
  return open ? "running" : "completed";
}

/** The text the user typed: a message's text parts, without the images sent along. */
function typedText(item: Wire): string {
  return records(item["content"])
    .filter((part) => part["type"] === "text")
    .map((part) => text(part["text"]))
    .join("\n");
}

/** The summary is what Codex means to be read; the raw reasoning stands in when there is none. */
function reasoningText(item: Wire): string {
  const summary = strings(item["summary"]).join("\n\n");
  return summary || strings(item["content"]).join("\n\n");
}

function duration(item: Wire): number | null {
  const started = numeric(item["startedAtMs"]);
  const completed = numeric(item["completedAtMs"]);
  return started !== null && completed !== null ? Math.max(0, completed - started) : null;
}

const SHELL_WRAPPER = /^(?:\S*\/)?(?:ba|z)?sh -l?c '([^']*)'$/;

/** Codex runs every command through a login shell; the line worth reading is the one inside. */
export function shellCommand(command: string): string {
  return SHELL_WRAPPER.exec(command)?.[1] ?? command;
}

/** A change's `diff` is a patch only for an update: a new or deleted file carries its whole content there. */
function fileDiff(change: Wire): FileDiff {
  const path = text(change["path"]);
  const body = text(change["diff"]);
  const kind = text(record(change["kind"])["type"]);
  if (kind === "add") return { path, oldText: null, newText: body, patch: null };
  if (kind === "delete") return { path, oldText: body, newText: null, patch: null };
  return { path, oldText: null, newText: null, patch: body };
}

function prettyArguments(value: unknown): string | null {
  if (value === null || value === undefined) return null;
  if (typeof value === "object" && Object.keys(value).length === 0) return null;
  return typeof value === "string" ? value : JSON.stringify(value, null, 2);
}

function mcpOutput(item: Wire): string | null {
  const error = optional(record(item["error"])["message"]);
  return error ?? contentText(record(item["result"])["content"]);
}

/** The text blocks of a tool's result; its pictures are read apart, and other blocks in it are left out. */
function contentText(content: unknown): string | null {
  const parts = records(content)
    .map((block) => block["text"])
    .filter((part): part is string => typeof part === "string");
  return parts.length === 0 ? null : parts.join("\n");
}

/** The pictures in a tool's result: MCP's own image blocks, and the ones Codex's tools hand back as data URLs. */
function contentImages(content: unknown): string[] {
  return records(content).flatMap((block) => {
    if (block["type"] === "image" && typeof block["data"] === "string") return [inlineImage(text(block["mimeType"]), block["data"])];
    const url = text(block["imageUrl"] ?? block["image_url"]);
    return url.startsWith("data:") ? [url] : [];
  });
}

function searchTitle(item: Wire): string {
  const action = record(item["action"]);
  return text(item["query"]) || text(action["query"]) || text(action["url"]) || "Web search";
}

function firstLine(value: string): string {
  return value.trim().split("\n")[0] ?? "";
}

/** An assistant or reasoning item with nothing in it, which a conversation has no use for. */
export function isBlank(item: ChatItem): boolean {
  return (item.kind === "assistant" || item.kind === "reasoning") && item.text.trim() === "";
}
