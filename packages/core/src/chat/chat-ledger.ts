import { type ChatChange, type ChatItem, type ChatState, IDLE_CHAT_STATE } from "@kosmos/contracts";

/** Streamed text is sent in batches this far apart: smooth to read, and far fewer events than tokens. */
const STREAM_FLUSH_MS = 40;

/**
 * One thread's conversation and session state, with every change numbered. Streamed text lands in
 * the item at once, so reads are always current, but goes out batched.
 */
export interface ChatLedger {
  readonly revision: number;
  items(): readonly ChatItem[];
  item(id: string): ChatItem | undefined;
  state(): ChatState;
  upsert(item: ChatItem): void;
  /** Swaps the whole conversation for another reading of it. */
  replace(items: readonly ChatItem[]): void;
  appendText(itemId: string, text: string): void;
  appendOutput(itemId: string, text: string): void;
  setState(patch: Partial<ChatState>): void;
  /** Sends any streamed text still waiting, so a snapshot taken now matches its revision. */
  flush(): void;
}

type Emit = (revision: number, change: ChatChange) => void;

type Stream = "text" | "output";

export function createChatLedger(initial: readonly ChatItem[], emit: Emit): ChatLedger {
  let items = [...initial];
  let indexes = new Map(items.map((item, index) => [item.id, index]));
  // Insertion order, so batched text goes out in the order it was streamed.
  const pending = new Map<string, { itemId: string; stream: Stream; text: string }>();
  let state = IDLE_CHAT_STATE;
  let revision = 0;
  let timer: ReturnType<typeof setTimeout> | null = null;

  const send = (change: ChatChange) => emit(++revision, change);

  const flush = () => {
    if (timer) clearTimeout(timer);
    timer = null;
    for (const { itemId, stream, text } of pending.values()) send({ type: stream, itemId, text });
    pending.clear();
  };

  const append = (itemId: string, stream: Stream, text: string) => {
    const index = indexes.get(itemId);
    if (index === undefined || text === "") return;
    const appended = appendTo(items[index]!, stream, text);
    if (!appended) return;
    items[index] = appended;
    const key = `${stream}:${itemId}`;
    pending.set(key, { itemId, stream, text: (pending.get(key)?.text ?? "") + text });
    timer ??= setTimeout(flush, STREAM_FLUSH_MS);
  };

  return {
    get revision() {
      return revision;
    },
    items: () => items,
    item: (id) => items[indexes.get(id) ?? -1],
    state: () => state,
    upsert(item) {
      flush();
      const index = indexes.get(item.id);
      if (index === undefined) indexes.set(item.id, items.push(item) - 1);
      else items[index] = item;
      send({ type: "item", item });
    },
    replace(replacement) {
      flush();
      items = [...replacement];
      indexes = new Map(items.map((item, index) => [item.id, index]));
      send({ type: "items", items });
    },
    appendText: (itemId, text) => append(itemId, "text", text),
    appendOutput: (itemId, text) => append(itemId, "output", text),
    setState(patch) {
      flush();
      state = { ...state, ...patch };
      send({ type: "state", state });
    },
    flush,
  };
}

function appendTo(item: ChatItem, stream: Stream, text: string): ChatItem | null {
  if (stream === "text") return item.kind === "assistant" || item.kind === "reasoning" ? { ...item, text: item.text + text } : null;
  return item.kind === "tool" ? { ...item, output: (item.output ?? "") + text } : null;
}
