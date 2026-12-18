import type { FileDiff, ToolItem, ToolKind, ToolStatus } from "@kosmos/contracts";
import { inlineImage } from "../tool-image-store.ts";
import { type Json, list, optional, record, text } from "./acp-message.ts";

const TOOL_KINDS: Readonly<Record<string, ToolKind>> = {
  read: "read",
  edit: "edit",
  delete: "edit",
  move: "edit",
  search: "search",
  execute: "command",
  fetch: "fetch",
  think: "other",
  other: "other",
};

const STATUSES: Readonly<Record<string, ToolStatus>> = { pending: "running", in_progress: "running", completed: "completed", failed: "failed" };

/** Where a call's arguments name what it works on, for a call whose title is only the tool's name. */
const SUBJECT_KEYS = ["path", "file_path", "filePath", "target_file", "absolute_path", "url", "pattern", "query"];

/** ACP's kind for a call. Grok leaves it off a call's first report and names it in its own metadata. */
export function toolCallKind(call: Json): string | null {
  return optional(call["kind"]) ?? optional(grokTool(call)["kind"]);
}

export function toolItemId(toolCallId: string): string {
  return `tool:${toolCallId}`;
}

export function newToolItem(id: string, createdAt: number): ToolItem {
  return { kind: "tool", id, createdAt, tool: "other", name: "", title: "", status: "running", input: null, output: null, images: [], diffs: [], exitCode: null, parentId: null };
}

/**
 * The tool item after a `tool_call` or `tool_call_update`. Both say only what changed, so anything
 * a report leaves out stays as it was.
 */
export function mergeToolCall(item: ToolItem, call: Json): ToolItem {
  const kind = toolCallKind(call);
  const tool = (kind === null ? undefined : TOOL_KINDS[kind]) ?? item.tool;
  const name = item.name || text(call["name"]) || text(grokTool(call)["name"]) || text(call["title"]);
  const input = record(call["rawInput"]);
  const status = nextStatus(item.status, optional(call["status"]));
  const content = Array.isArray(call["content"]) ? list(call["content"]) : null;
  return {
    ...item,
    tool,
    name,
    title: toolTitle(item, tool, name, optional(call["title"]), input),
    input: tool === "other" && Object.keys(input).length > 0 ? JSON.stringify(input, null, 2) : tool === "other" ? item.input : null,
    status,
    output: content ? contentOutput(content, item.output) : item.output,
    images: content ? contentImages(content, item.images) : item.images,
    diffs: content ? contentDiffs(content, item.diffs) : item.diffs,
    exitCode: status === "running" ? item.exitCode : (exitCode(record(call["rawOutput"])) ?? item.exitCode),
  };
}

function grokTool(call: Json): Json {
  return record(record(call["_meta"])["x.ai/tool"]);
}

/** Agents report a call again after it ended (Grok does); an ended call never goes back to running. */
function nextStatus(current: ToolStatus, reported: string | null): ToolStatus {
  const next = reported === null ? undefined : STATUSES[reported];
  if (!next || current === "declined") return current;
  return next === "running" && current !== "running" ? current : next;
}

/** The one line for a call: its command, else the agent's title unless that only repeats the tool's name. */
function toolTitle(item: ToolItem, tool: ToolKind, name: string, title: string | null, input: Json): string {
  const command = tool === "command" ? commandLine(input["command"]) : null;
  if (command) return command;
  const known = item.title && item.title !== name ? item.title : null;
  if (tool === "command" && known) return known;
  if (title && title !== name) return title;
  return subject(input) ?? known ?? title ?? item.title;
}

function commandLine(command: unknown): string | null {
  if (typeof command === "string") return command || null;
  return Array.isArray(command) && command.length > 0 ? command.map(String).join(" ") : null;
}

function subject(input: Json): string | null {
  for (const key of SUBJECT_KEYS) if (typeof input[key] === "string" && input[key]) return input[key];
  return null;
}

/** A report's content replaces what came before: Grok sends the whole output again as it grows. */
function contentOutput(content: readonly Json[], before: string | null): string | null {
  const texts = content.filter((entry) => entry["type"] === "content" && record(entry["content"])["type"] === "text").map((entry) => text(record(entry["content"])["text"]));
  return texts.length === 0 ? before : texts.join("\n") || null;
}

function contentImages(content: readonly Json[], before: string[]): string[] {
  const pictures = content.filter((entry) => entry["type"] === "content").map((entry) => record(entry["content"])).filter((shown) => shown["type"] === "image");
  return pictures.length === 0 ? before : pictures.map((shown) => inlineImage(text(shown["mimeType"]), text(shown["data"])));
}

function contentDiffs(content: readonly Json[], before: FileDiff[]): FileDiff[] {
  const diffs = content.filter((entry) => entry["type"] === "diff").map((entry) => ({ path: text(entry["path"]), oldText: optional(entry["oldText"]), newText: optional(entry["newText"]), patch: null }));
  return diffs.length === 0 ? before : diffs;
}

/** Where each agent puts a command's exit code in its own result. */
function exitCode(rawOutput: Json): number | null {
  const code = rawOutput["exit_code"] ?? rawOutput["exitCode"] ?? record(rawOutput["metadata"])["exit"];
  return typeof code === "number" ? code : null;
}
