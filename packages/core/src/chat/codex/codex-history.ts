import type { ChatItem } from "@kosmos/contracts";
import type { HistoryRequest, StoredConversation } from "../agent-session.ts";
import { collectConversation } from "../collected-items.ts";
import { withCodexAppServer } from "./codex-app-server.ts";
import { codexChatItem, isBlank, itemId } from "./codex-items.ts";
import { numeric, optional, record, records, text, type Wire } from "./codex-wire.ts";

/** A stored thread's conversation, read back by Codex itself from its rollout. */
export async function codexHistory(request: HistoryRequest): Promise<StoredConversation> {
  const result = await withCodexAppServer(request.runtime, (server) => server.request("thread/read", { threadId: request.nativeId, includeTurns: true }));
  const turns = records(record(record(result)["thread"])["turns"]);
  return collectConversation((sink) => {
    for (const item of turns.flatMap(turnItems)) sink.upsert(item);
  }, undefined, request.live);
}

/** A stored turn's items, followed by why it failed if it did. */
export function turnItems(turn: Wire): ChatItem[] {
  const turnId = text(turn["id"]);
  const startedAt = numeric(turn["startedAt"]);
  const context = { turnId, createdAt: startedAt === null ? 0 : startedAt * 1000, open: false };
  const items = records(turn["items"])
    .map((item) => codexChatItem(item, context))
    .filter((item): item is ChatItem => item !== null && !isBlank(item));
  const failure = turn["status"] === "failed" ? optional(record(turn["error"])["message"]) : null;
  return failure ? [...items, { kind: "notice", id: itemId(turnId, "failure"), createdAt: context.createdAt, level: "error", ends: "failed", text: failure }] : items;
}
