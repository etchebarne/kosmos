import {
  type AgentId,
  applyChatChange,
  type ChatAttachment,
  type ChatChanged,
  type ChatResponse,
  type ChatSnapshot,
  type FollowUp,
  type TurnSelection,
} from "@kosmos/contracts";
import { create } from "zustand";
import { onServerReturn, serverClient, type ServerClient } from "../lib/server.ts";

export interface OutgoingMessage {
  readonly text: string;
  readonly attachments: readonly ChatAttachment[];
  readonly selection: TurnSelection;
}

export interface NewThread extends OutgoingMessage {
  readonly agentId: AgentId;
  readonly cwd: string;
}

interface ChatState {
  /** Conversations opened in this window, by thread id. */
  readonly chats: Readonly<Record<string, ChatSnapshot>>;
  /** Why a thread couldn't be opened or a message couldn't be sent, by thread id. */
  readonly errors: Readonly<Partial<Record<string, string>>>;
  /** The first message of each thread whose session is still starting, by the key of the draft it came from. */
  readonly starting: Readonly<Partial<Record<string, NewThread>>>;
  /** Why a thread couldn't start, by the key of its draft. */
  readonly startErrors: Readonly<Partial<Record<string, string>>>;
  open(threadId: string): void;
  /** Resolves with the new thread's id, or null when it couldn't start. `key` names the draft it came from. */
  start(key: string, thread: NewThread): Promise<string | null>;
  /**
   * Resolves false when the message couldn't be sent; the reason is in `errors`. `followUp` is
   * what it does to a running turn; `compactFirst` compacts an idle thread ahead of it.
   */
  send(threadId: string, message: OutgoingMessage, followUp: FollowUp, compactFirst: boolean): Promise<boolean>;
  interrupt(threadId: string): void;
  /** Sends a queued message at once: into the running turn, or as a turn of its own. */
  sendNow(threadId: string, messageId: string): void;
  /** Lets a held queue go on. */
  resume(threadId: string): void;
  respond(threadId: string, requestId: string, response: ChatResponse): void;
  unqueue(threadId: string, messageId: string): void;
}

/** Changes that arrived before their thread's snapshot did; applied once it lands. */
const early = new Map<string, ChatChanged[]>();
let subscribed: Promise<void> | null = null;

export const useChats = create<ChatState>((set, get) => {
  const patch = (threadId: string, update: (chat: ChatSnapshot) => ChatSnapshot) => {
    const chat = get().chats[threadId];
    if (chat) set({ chats: { ...get().chats, [threadId]: update(chat) } });
  };
  const fail = (threadId: string, error: unknown) => set({ errors: { ...get().errors, [threadId]: messageOf(error) } });
  const clearError = (threadId: string) => set({ errors: { ...get().errors, [threadId]: undefined } });

  const receive = (changed: ChatChanged) => {
    if (get().chats[changed.threadId]) return patch(changed.threadId, (chat) => applyChatChange(chat, changed));
    early.set(changed.threadId, [...(early.get(changed.threadId) ?? []), changed]);
  };

  const adopt = (snapshot: ChatSnapshot) => {
    const waiting = early.get(snapshot.threadId) ?? [];
    early.delete(snapshot.threadId);
    set({ chats: { ...get().chats, [snapshot.threadId]: waiting.reduce(applyChatChange, snapshot) } });
  };

  /** Every open conversation, read again: what changed while the server was out of reach was never heard. */
  const reopen = (client: ServerClient) => {
    for (const threadId of Object.keys(get().chats)) {
      void client.call("chat.open", { threadId }).then(adopt, (error: unknown) => fail(threadId, error));
    }
  };

  const subscribe = () => {
    subscribed ??= serverClient().then((client) => {
      client.on("chat.changed", receive);
      onServerReturn(() => reopen(client));
    });
    return subscribed;
  };

  return {
    chats: {},
    errors: {},
    starting: {},
    startErrors: {},
    open(threadId) {
      if (get().chats[threadId]) return;
      void (async () => {
        try {
          await subscribe();
          adopt(await (await serverClient()).call("chat.open", { threadId }));
        } catch (error) {
          fail(threadId, error);
        }
      })();
    },
    async start(key, thread) {
      set({ starting: { ...get().starting, [key]: thread }, startErrors: { ...get().startErrors, [key]: undefined } });
      try {
        await subscribe();
        const client = await serverClient();
        const { threadId } = await client.call("chat.start", { ...thread, attachments: [...thread.attachments] });
        adopt(await client.call("chat.open", { threadId }));
        return threadId;
      } catch (error) {
        set({ startErrors: { ...get().startErrors, [key]: messageOf(error) } });
        return null;
      } finally {
        set({ starting: { ...get().starting, [key]: undefined } });
      }
    },
    async send(threadId, message, followUp, compactFirst) {
      clearError(threadId);
      try {
        await (await serverClient()).call("chat.send", { threadId, ...message, attachments: [...message.attachments], followUp, compactFirst });
        return true;
      } catch (error) {
        fail(threadId, error);
        return false;
      }
    },
    interrupt(threadId) {
      void serverClient().then((client) => client.call("chat.interrupt", { threadId }));
    },
    sendNow(threadId, messageId) {
      void serverClient().then((client) => client.call("chat.sendNow", { threadId, messageId }));
    },
    resume(threadId) {
      void serverClient().then((client) => client.call("chat.resume", { threadId }));
    },
    respond(threadId, requestId, response) {
      // Gone at once; the server's own state change confirms it.
      patch(threadId, (chat) => ({ ...chat, state: { ...chat.state, requests: chat.state.requests.filter((request) => request.id !== requestId) } }));
      void serverClient().then((client) => client.call("chat.respond", { threadId, requestId, response }));
    },
    unqueue(threadId, messageId) {
      patch(threadId, (chat) => ({ ...chat, state: { ...chat.state, queued: chat.state.queued.filter((queued) => queued.id !== messageId) } }));
      void serverClient().then((client) => client.call("chat.unqueue", { threadId, messageId }));
    },
  };
});

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
