import type { ChatItem, ChatUsage } from "@kosmos/contracts";
import type { SessionSink, StoredConversation } from "./agent-session.ts";
import { createCompactionLog } from "./compaction-log.ts";

/**
 * Runs a replay of stored history against a sink that only gathers, and returns the conversation
 * settled: nothing in a stored one is still streaming or running. `now` dates the items the sink
 * makes itself. A `live` history is one another program is still writing, so what follows its last
 * prompt is left as found: a call without a result there is running, not cut off.
 */
export function collectConversation(replay: (sink: SessionSink) => void, now: () => number = () => 0, live = false): StoredConversation {
  const items = new Map<string, ChatItem>();
  let usage: ChatUsage | null = null;
  let cacheExpiresAt: number | null = null;
  const patch = (id: string, change: (item: ChatItem) => ChatItem) => {
    const item = items.get(id);
    if (item) items.set(id, change(item));
  };
  const upsert = (item: ChatItem) => void items.set(item.id, item);
  const find = (id: string) => items.get(id);
  replay({
    upsert,
    item: find,
    appendText: (id, text) => patch(id, (item) => (item.kind === "assistant" || item.kind === "reasoning" ? { ...item, text: item.text + text } : item)),
    appendOutput: (id, text) => patch(id, (item) => (item.kind === "tool" ? { ...item, output: (item.output ?? "") + text } : item)),
    ask: () => Promise.resolve(null),
    withdraw: () => undefined,
    usage: (reported) => void (usage = reported),
    cached: (until) => void (cacheExpiresAt = until),
    compaction: createCompactionLog({ upsert, item: find }, now).report,
    commands: () => undefined,
  });
  const collected = [...items.values()];
  const settledBefore = live ? collected.findLastIndex((item) => item.kind === "user") : collected.length;
  return { items: collected.map((item, index) => (index < settledBefore ? settled(item) : item)), usage, cacheExpiresAt };
}

/** The items alone, for a history that says nothing else. */
export function collectItems(replay: (sink: SessionSink) => void, now?: () => number): ChatItem[] {
  return collectConversation(replay, now).items;
}

function settled(item: ChatItem): ChatItem {
  if ((item.kind === "assistant" || item.kind === "reasoning") && item.streaming) return { ...item, streaming: false };
  // A call with no recorded result was cut off; history can't tell how, only that it isn't running.
  if (item.kind === "tool" && item.status === "running") return { ...item, status: "completed" };
  if (item.kind === "compaction" && item.status === "running") return { ...item, status: "stopped" };
  return item;
}
