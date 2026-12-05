import type { ChatItem, PlanEntry } from "@kosmos/contracts";
import type { SessionSink } from "../agent-session.ts";
import { codexChatItem, isBlank, itemId } from "./codex-items.ts";
import { lookup, numeric, record, records, text, type Wire } from "./codex-wire.ts";

export interface CodexTranscript {
  /** One notification about the session's own thread. Ones that say nothing to a conversation are ignored. */
  handle(method: string, params: Wire): void;
}

const PLAN_STATUSES: Readonly<Record<string, PlanEntry["status"]>> = { pending: "pending", inProgress: "inProgress", completed: "completed" };

/**
 * Turns a live turn's notifications into conversation items. Each item is announced, streamed in
 * deltas, then sent whole; the whole one settles what the stream started.
 */
export function createCodexTranscript(sink: SessionSink, now: () => number): CodexTranscript {
  const started = (params: Wire) => {
    const item = record(params["item"]);
    // The user's prompt is already in the conversation, and reasoning waits for its first word:
    // most of it is announced and then never summarized.
    if (item["type"] === "userMessage" || item["type"] === "reasoning") return;
    if (item["type"] === "contextCompaction") return sink.compaction({ status: "running" });
    const mapped = codexChatItem(item, { turnId: text(params["turnId"]), createdAt: now(), open: true });
    if (mapped) sink.upsert(mapped);
  };

  const completed = (params: Wire) => {
    const item = record(params["item"]);
    if (item["type"] === "userMessage") return;
    if (item["type"] === "contextCompaction") return sink.compaction({ status: "completed" });
    const turnId = text(params["turnId"]);
    const existing = sink.item(itemId(turnId, text(item["id"])));
    const mapped = codexChatItem(item, { turnId, createdAt: existing?.createdAt ?? now(), open: false });
    if (!mapped) return;
    const settled = keepStreamed(mapped, existing);
    if (existing || !isBlank(settled)) sink.upsert(settled);
  };

  const appendReasoning = (params: Wire, piece: string) => {
    const id = idOf(params);
    if (!sink.item(id)) sink.upsert({ kind: "reasoning", id, createdAt: now(), text: "", streaming: true, durationMs: null });
    sink.appendText(id, piece);
  };

  const summaryPart = (params: Wire) => {
    const existing = sink.item(idOf(params));
    if (existing?.kind === "reasoning" && existing.text !== "") sink.appendText(existing.id, "\n\n");
  };

  const plan = (params: Wire) => {
    const id = itemId(text(params["turnId"]), "plan");
    const entries = records(params["plan"]).map((step) => ({ text: text(step["step"]), status: lookup(PLAN_STATUSES, text(step["status"])) ?? "pending" }));
    sink.upsert({ kind: "plan", id, createdAt: sink.item(id)?.createdAt ?? now(), entries });
  };

  const usage = (params: Wire) => {
    const tokens = record(params["tokenUsage"]);
    const used = numeric(record(tokens["last"])["totalTokens"]);
    if (used !== null && used > 0) sink.usage({ used, max: numeric(tokens["modelContextWindow"]) });
  };

  const handlers: Readonly<Record<string, (params: Wire) => void>> = {
    "item/started": started,
    "item/completed": completed,
    "item/agentMessage/delta": (params) => sink.appendText(idOf(params), text(params["delta"])),
    "item/plan/delta": (params) => sink.appendText(idOf(params), text(params["delta"])),
    "item/reasoning/summaryTextDelta": (params) => appendReasoning(params, text(params["delta"])),
    "item/reasoning/textDelta": (params) => appendReasoning(params, text(params["delta"])),
    "item/reasoning/summaryPartAdded": summaryPart,
    "item/commandExecution/outputDelta": (params) => sink.appendOutput(idOf(params), text(params["delta"])),
    "item/fileChange/outputDelta": (params) => sink.appendOutput(idOf(params), text(params["delta"])),
    "turn/plan/updated": plan,
    "thread/tokenUsage/updated": usage,
  };

  return { handle: (method, params) => lookup(handlers, method)?.(params) };
}

/** The conversation item a delta or request is about. */
function idOf(params: Wire): string {
  return itemId(text(params["turnId"]), text(params["itemId"]));
}

/** A whole item that left out what was streamed (reasoning nobody summarized, output sent only in deltas) keeps it. */
function keepStreamed(whole: ChatItem, streamed: ChatItem | undefined): ChatItem {
  if (whole.kind === "reasoning" && streamed?.kind === "reasoning" && whole.text === "") return { ...whole, text: streamed.text };
  if (whole.kind === "tool" && streamed?.kind === "tool" && whole.output === null) return { ...whole, output: streamed.output };
  return whole;
}
