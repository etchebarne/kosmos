import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { applyChatChange, type ChatChanged, type ChatItem, type ChatSnapshot, IDLE_CHAT_STATE, type IdleCompaction, type ServerEvent, type TurnSelection } from "@kosmos/contracts";
import { afterAll, beforeAll, describe, expect, test, vi } from "vitest";
import type { AgentAdapter, SessionSink, StoredConversation, TurnInput, TurnOutcome } from "../src/chat/agent-session.ts";
import { promptParts, splitAttachmentLines } from "../src/chat/attachment-prompt.ts";
import { safeExtension } from "../src/chat/attachment-store.ts";
import { createChatLedger } from "../src/chat/chat-ledger.ts";
import { type ChatServiceOptions, createChatService } from "../src/chat/chat-service.ts";
import { createCommandCatalog } from "../src/chat/command-catalog.ts";
import { turnOutcome } from "../src/chat/claude/claude-session.ts";
import { describeClaudeTool, todoEntries } from "../src/chat/claude/claude-tools.ts";
import { throughLastCompaction } from "../src/chat/claude/claude-compacted-history.ts";
import { createClaudeTranscript } from "../src/chat/claude/claude-transcript.ts";
import { collectConversation, collectItems } from "../src/chat/collected-items.ts";
import { createProjectService, innermostProject } from "../src/projects/project-service.ts";
import { migrate } from "../src/storage/migrations.ts";

const SELECTION: TurnSelection = { model: null, effort: null, access: "full" };
const assistant = (id: string, text: string, streaming = false): ChatItem => ({ kind: "assistant", id, createdAt: 1, text, streaming });

describe("the chat ledger", () => {
  test("streamed text is in the item at once and goes out batched, before whatever follows it", () => {
    vi.useFakeTimers();
    const sent: ChatChanged["change"][] = [];
    const ledger = createChatLedger([], (_, change) => sent.push(change));
    ledger.upsert(assistant("a", "", true));
    ledger.appendText("a", "Hel");
    ledger.appendText("a", "lo");
    expect(ledger.item("a")).toMatchObject({ text: "Hello" });
    expect(sent).toHaveLength(1);
    ledger.setState({ status: "running" });
    expect(sent.map((change) => change.type)).toEqual(["item", "text", "state"]);
    expect(sent[1]).toEqual({ type: "text", itemId: "a", text: "Hello" });
    ledger.appendText("a", "!");
    vi.runAllTimers();
    expect(sent.at(-1)).toEqual({ type: "text", itemId: "a", text: "!" });
    expect(ledger.revision).toBe(4);
    vi.useRealTimers();
  });

  test("a client replaying the changes onto a snapshot ends where the ledger is, skipping ones it already has", () => {
    const changes: ChatChanged[] = [];
    const ledger = createChatLedger([], (revision, change) => changes.push({ threadId: "t", revision, change }));
    ledger.upsert(assistant("a", "", true));
    ledger.appendText("a", "one");
    ledger.flush();
    const snapshot: ChatSnapshot = { threadId: "t", agent: "claude", cwd: "/", revision: ledger.revision, items: [...ledger.items()], state: ledger.state() };
    ledger.appendText("a", " two");
    ledger.upsert({ kind: "tool", id: "x", createdAt: 1, tool: "command", name: "Bash", title: "ls", status: "running", input: null, output: null, diffs: [], exitCode: null, parentId: null });
    ledger.appendOutput("x", "file");
    ledger.flush();
    const replayed = changes.reduce(applyChatChange, snapshot);
    expect(replayed.items).toEqual(ledger.items());
    expect(replayed.revision).toBe(ledger.revision);
  });
});

interface FakeAgent {
  readonly adapter: AgentAdapter;
  readonly turns: TurnInput[];
  sink: SessionSink | null;
  /** Messages put into the running turn, each with the call that says the agent read it. */
  readonly steers: { readonly turn: TurnInput; readonly read: () => void }[];
  finish(outcome: TurnOutcome): void;
  opened: number;
  /** Compactions asked for, as turns of their own. */
  compactions: number;
}

function fakeAgent(history: ChatItem[] = [], steerable = false, compacts = true, stored: Pick<StoredConversation, "usage" | "cacheExpiresAt"> = { usage: null, cacheExpiresAt: null }): FakeAgent {
  let resolveTurn: ((outcome: TurnOutcome) => void) | null = null;
  const agent: FakeAgent = {
    turns: [],
    steers: [],
    sink: null,
    opened: 0,
    compactions: 0,
    finish: (outcome) => resolveTurn?.(outcome),
    adapter: {
      agent: "claude",
      options: async () => ({ agent: "claude", models: [], defaultModel: null, accessModes: ["full"], images: true }),
      history: async () => ({ items: history, ...stored }),
      async open(request) {
        agent.opened++;
        agent.sink = request.sink;
        return {
          nativeId: request.resume ?? "native-1",
          run: (turn) => (agent.turns.push(turn), new Promise((resolve) => (resolveTurn = resolve))),
          ...(steerable ? { steer: async (turn: TurnInput, read: () => void) => void agent.steers.push({ turn, read }) } : {}),
          ...(compacts ? { compact: () => (agent.compactions++, new Promise<TurnOutcome>((resolve) => (resolveTurn = resolve))) } : {}),
          interrupt: async () => resolveTurn?.({ status: "interrupted" }),
          close: () => undefined,
        };
      },
    },
  };
  return agent;
}

function chatWith(agent: FakeAgent, idleCompaction: IdleCompaction = "onReturn", extra: Partial<ChatServiceOptions> = {}) {
  const events: ServerEvent[] = [];
  const tracked: string[] = [];
  const chat = createChatService({
    adapters: { claude: agent.adapter },
    runtime: async () => ({ executable: "/bin/agent", env: {} }),
    agentName: (id) => id,
    threads: {
      find: (id) => (id === "claude:old" ? { id, agent: "claude", nativeId: "old", title: "Old", cwd: "/repo", branch: null, project: null, createdAt: 0, updatedAt: 0, settled: false, running: null } : undefined),
      track: (thread) => void tracked.push(thread.title),
      refresh: () => undefined,
      announce: () => undefined,
    },
    settings: () => ({ idleCompaction, autoCompactAt: null }),
    emit: (event) => events.push(event),
    ...extra,
  });
  const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
  return { chat, events, tracked, settle };
}

describe("the chat service", () => {
  test("a new thread is named by its session, listed at once, and runs its first message", async () => {
    const agent = fakeAgent();
    const { chat, tracked, settle } = chatWith(agent);
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "Fix the bug\nplease", attachments: [], selection: SELECTION });
    await settle();
    expect(threadId).toBe("claude:native-1");
    expect(tracked).toEqual(["Fix the bug"]);
    expect(agent.turns).toHaveLength(1);
    const running = await chat.open(threadId);
    expect(running.state.status).toBe("running");
    expect(running.items).toMatchObject([{ kind: "user", text: "Fix the bug\nplease" }]);
  });

  test("a message sent mid-turn waits, and goes out when the turn ends", async () => {
    const agent = fakeAgent();
    const { chat, settle } = chatWith(agent);
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "first", attachments: [], selection: SELECTION });
    await settle();
    await chat.send(threadId, { text: "second", attachments: [], selection: SELECTION }, "queue");
    expect((await chat.open(threadId)).state.queued).toMatchObject([{ text: "second" }]);
    agent.finish({ status: "completed" });
    await settle();
    expect(agent.turns.map((turn) => turn.text)).toEqual(["first", "second"]);
    expect((await chat.open(threadId)).state).toMatchObject({ status: "running", queued: [] });
  });

  test("stopping holds the queue until the user resumes, or sends one of its messages now", async () => {
    const agent = fakeAgent();
    const { chat, settle } = chatWith(agent);
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "first", attachments: [], selection: SELECTION });
    await settle();
    await chat.send(threadId, { text: "second", attachments: [], selection: SELECTION }, "queue");
    await chat.send(threadId, { text: "third", attachments: [], selection: SELECTION }, "queue");
    await chat.interrupt(threadId);
    await settle();
    expect((await chat.open(threadId)).state).toMatchObject({ status: "idle", queueHeld: true, queued: [{ text: "second" }, { text: "third" }] });

    const third = (await chat.open(threadId)).state.queued[1]!.id;
    await chat.sendNow(threadId, third);
    await settle();
    expect(agent.turns.map((turn) => turn.text)).toEqual(["first", "third"]);
    expect((await chat.open(threadId)).state).toMatchObject({ status: "running", queued: [{ text: "second" }] });
  });

  test("a steer waits unread, then joins the conversation where the agent read it", async () => {
    const agent = fakeAgent([], true);
    const { chat, settle } = chatWith(agent);
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "first", attachments: [], selection: SELECTION });
    await settle();
    await chat.send(threadId, { text: "also this", attachments: [], selection: SELECTION }, "steer");
    const waiting = await chat.open(threadId);
    expect(waiting.state.steering).toMatchObject([{ text: "also this" }]);
    expect(waiting.items).toHaveLength(1);
    agent.sink!.upsert(assistant("a", "working"));
    agent.steers[0]!.read();
    const read = await chat.open(threadId);
    expect(read.state).toMatchObject({ status: "running", steering: [] });
    expect(read.items).toMatchObject([{ kind: "user", steer: false }, { kind: "assistant" }, { kind: "user", text: "also this", steer: true }]);
    expect(agent.turns).toHaveLength(1);
  });

  test("a queued message sent now goes into the running turn", async () => {
    const agent = fakeAgent([], true);
    const { chat, settle } = chatWith(agent);
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "first", attachments: [], selection: SELECTION });
    await settle();
    await chat.send(threadId, { text: "second", attachments: [], selection: SELECTION }, "queue");
    await chat.sendNow(threadId, (await chat.open(threadId)).state.queued[0]!.id);
    expect((await chat.open(threadId)).state).toMatchObject({ queued: [], steering: [{ text: "second" }] });
    expect(agent.steers.map((steer) => steer.turn.text)).toEqual(["second"]);
  });

  test("an agent that takes nothing mid-turn is stopped and goes on with the steers, the run unbroken", async () => {
    const agent = fakeAgent();
    const { chat, settle } = chatWith(agent);
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "first", attachments: [], selection: SELECTION });
    await settle();
    agent.sink!.upsert(assistant("a", "partial", true));
    await chat.send(threadId, { text: "not that", attachments: [], selection: SELECTION }, "steer");
    await settle();
    expect(agent.turns.map((turn) => turn.text)).toEqual(["first", "not that"]);
    const restarted = await chat.open(threadId);
    expect(restarted.state).toMatchObject({ status: "running", steering: [], queueHeld: false });
    expect(restarted.items).toMatchObject([{ kind: "user" }, { kind: "assistant", streaming: false }, { kind: "user", text: "not that", steer: true }]);
  });

  test("a steer the turn ended without reading starts the next turn, or waits if the user stopped", async () => {
    const agent = fakeAgent([], true);
    const { chat, settle } = chatWith(agent);
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "first", attachments: [], selection: SELECTION });
    await settle();
    await chat.send(threadId, { text: "late", attachments: [], selection: SELECTION }, "steer");
    agent.finish({ status: "completed" });
    await settle();
    expect(agent.turns.map((turn) => turn.text)).toEqual(["first", "late"]);

    await chat.send(threadId, { text: "unread", attachments: [], selection: SELECTION }, "steer");
    await chat.interrupt(threadId);
    await settle();
    const stopped = await chat.open(threadId);
    expect(stopped.state).toMatchObject({ status: "idle", steering: [], queueHeld: true, queued: [{ text: "unread" }] });
    expect(stopped.items.at(-1)).toMatchObject({ kind: "notice", ends: "interrupted" });
  });

  test("a message sent behind a held queue lets it go on, in order", async () => {
    const agent = fakeAgent();
    const { chat, settle } = chatWith(agent);
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "first", attachments: [], selection: SELECTION });
    await settle();
    await chat.send(threadId, { text: "second", attachments: [], selection: SELECTION }, "queue");
    agent.finish({ status: "failed", error: "boom" });
    await settle();
    expect((await chat.open(threadId)).state).toMatchObject({ status: "idle", queueHeld: true });
    await chat.send(threadId, { text: "third", attachments: [], selection: SELECTION }, "queue");
    await settle();
    expect(agent.turns.map((turn) => turn.text)).toEqual(["first", "second"]);
    expect((await chat.open(threadId)).state).toMatchObject({ status: "running", queueHeld: false, queued: [{ text: "third" }] });
  });

  test("a turn's end settles what it left mid-flight and withdraws what it was asking", async () => {
    const agent = fakeAgent();
    const { chat, settle } = chatWith(agent);
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "go", attachments: [], selection: SELECTION });
    await settle();
    agent.sink!.upsert(assistant("a", "partial", true));
    const answer = agent.sink!.ask({ kind: "approval", id: "r1", itemId: null, title: "Allow?", detail: null, options: [] });
    expect((await chat.open(threadId)).state.requests).toHaveLength(1);
    agent.finish({ status: "failed", error: "The model is overloaded." });
    await settle();
    expect(await answer).toBeNull();
    const ended = await chat.open(threadId);
    expect(ended.state).toMatchObject({ status: "idle", requests: [] });
    expect(ended.items).toMatchObject([{ kind: "user" }, { kind: "assistant", streaming: false }, { kind: "notice", level: "error", text: "The model is overloaded." }]);
  });

  test("an answer reaches the session that asked and clears the request", async () => {
    const agent = fakeAgent();
    const { chat, settle } = chatWith(agent);
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "go", attachments: [], selection: SELECTION });
    await settle();
    const answer = agent.sink!.ask({ kind: "approval", id: "r1", itemId: null, title: "Allow?", detail: null, options: [] });
    chat.respond(threadId, "r1", { kind: "approval", optionId: "allow" });
    expect(await answer).toEqual({ kind: "approval", optionId: "allow" });
    expect((await chat.open(threadId)).state.requests).toEqual([]);
  });

  test("a compaction is a turn with no prompt, and its line says how it went", async () => {
    const agent = fakeAgent([assistant("h1", "from before")]);
    const { chat, settle } = chatWith(agent);
    await chat.send("claude:old", { text: " /Compact ", attachments: [], selection: SELECTION }, "steer");
    await settle();
    const running = await chat.open("claude:old");
    expect(running.state).toMatchObject({ status: "running", compacting: true });
    expect(running.items.at(-1)).toMatchObject({ kind: "compaction", trigger: "user", status: "running" });
    expect(agent).toMatchObject({ compactions: 1, turns: [] });
    agent.sink!.compaction({ status: "completed", before: 900, after: 100 });
    agent.finish({ status: "completed" });
    await settle();
    const done = await chat.open("claude:old");
    expect(done.state).toMatchObject({ status: "idle", compacting: false });
    expect(done.items.map((item) => item.kind)).toEqual(["assistant", "compaction"]);
    expect(done.items.at(-1)).toMatchObject({ status: "completed", before: 900, after: 100 });
  });

  test("a compaction the agent says nothing about is closed by how its turn ends", async () => {
    const agent = fakeAgent([assistant("h1", "from before")]);
    const { chat, settle } = chatWith(agent);
    await chat.send("claude:old", { text: "/compact", attachments: [], selection: SELECTION }, "queue");
    await settle();
    agent.finish({ status: "failed", error: "out of quota" });
    await settle();
    expect((await chat.open("claude:old")).items.slice(1)).toMatchObject([{ kind: "compaction", status: "failed", detail: "out of quota" }]);

    const mute = fakeAgent([assistant("h1", "from before")], false, false);
    const second = chatWith(mute);
    await second.chat.send("claude:old", { text: "/compact", attachments: [], selection: SELECTION }, "queue");
    await second.settle();
    expect((await second.chat.open("claude:old")).items.at(-1)).toMatchObject({ kind: "compaction", status: "failed", detail: expect.stringContaining("can't compact") });
  });

  test("a command waits for the running turn instead of steering it, and nothing steers a compaction", async () => {
    const agent = fakeAgent([], true);
    const { chat, settle } = chatWith(agent);
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "first", attachments: [], selection: SELECTION });
    await settle();
    await chat.send(threadId, { text: "/compact", attachments: [], selection: SELECTION }, "steer");
    expect((await chat.open(threadId)).state).toMatchObject({ steering: [], queued: [{ text: "/compact" }] });
    agent.finish({ status: "completed" });
    await settle();
    await chat.send(threadId, { text: "next", attachments: [], selection: SELECTION }, "steer");
    expect((await chat.open(threadId)).state).toMatchObject({ compacting: true, steering: [], queued: [{ text: "next" }] });
    expect(agent.steers).toHaveLength(0);
  });

  test("sending a queued message now skips the running compaction for it", async () => {
    const agent = fakeAgent([assistant("h1", "from before")], true);
    const { chat, settle } = chatWith(agent);
    await chat.send("claude:old", { text: "/compact", attachments: [], selection: SELECTION }, "queue");
    await settle();
    await chat.send("claude:old", { text: "one", attachments: [], selection: SELECTION }, "queue");
    await chat.send("claude:old", { text: "two", attachments: [], selection: SELECTION }, "queue");
    await chat.sendNow("claude:old", (await chat.open("claude:old")).state.queued[1]!.id);
    await settle();
    const after = await chat.open("claude:old");
    expect(after.items.slice(1)).toMatchObject([{ kind: "compaction", status: "stopped", detail: "Skipped to send a queued message" }, { kind: "user", text: "two" }]);
    expect(after.state).toMatchObject({ status: "running", compacting: false, queueHeld: false, queued: [{ text: "one" }] });
  });

  test("a queued command sent now moves to the front of the line, and there's nothing to compact in an empty thread", async () => {
    const agent = fakeAgent([], true);
    const { chat, settle } = chatWith(agent);
    await expect(chat.start({ agentId: "claude", cwd: "/repo", text: "/compact", attachments: [], selection: SELECTION })).rejects.toThrow("nothing to compact");
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "first", attachments: [], selection: SELECTION });
    await settle();
    await chat.send(threadId, { text: "later", attachments: [], selection: SELECTION }, "queue");
    await chat.send(threadId, { text: "/review now", attachments: [], selection: SELECTION }, "queue");
    await chat.sendNow(threadId, (await chat.open(threadId)).state.queued[1]!.id);
    expect((await chat.open(threadId)).state.queued).toMatchObject([{ text: "/review now" }, { text: "later" }]);
    expect(agent.steers).toHaveLength(0);
  });

  test("a thread coming back from idle is compacted first when asked, and the message goes out behind it", async () => {
    const agent = fakeAgent([assistant("h1", "from before")], false, true, { usage: { used: 250_000, max: null }, cacheExpiresAt: 5 });
    const { chat, settle } = chatWith(agent);
    expect((await chat.open("claude:old")).state).toMatchObject({ usage: { used: 250_000 }, cacheExpiresAt: 5 });
    await chat.send("claude:old", { text: "carry on", attachments: [], selection: SELECTION }, "steer", true);
    await settle();
    const compacting = await chat.open("claude:old");
    expect(compacting.items.at(-1)).toMatchObject({ kind: "compaction", trigger: "idle", status: "running" });
    expect(compacting.state).toMatchObject({ compacting: true, queued: [{ text: "carry on" }] });
    agent.finish({ status: "completed" });
    await settle();
    expect(agent.turns.map((turn) => turn.text)).toEqual(["carry on"]);
    expect((await chat.open("claude:old")).items.map((item) => item.kind)).toEqual(["assistant", "compaction", "user"]);
  });

  test("a long thread is compacted just before its cache runs out, if that's wanted and nothing happened first", async () => {
    const soon = () => Date.now() + 2 * 60_000 + 40;
    const wait = () => new Promise((resolve) => setTimeout(resolve, 90));
    const finishTurn = async (agent: FakeAgent, settle: () => Promise<unknown>, used: number) => {
      agent.sink!.usage({ used, max: null });
      agent.sink!.cached(soon());
      agent.finish({ status: "completed" });
      await settle();
    };

    const agent = fakeAgent([assistant("h1", "from before")]);
    const { chat, settle } = chatWith(agent, "beforeCacheExpires");
    await chat.send("claude:old", { text: "one", attachments: [], selection: SELECTION }, "queue");
    await settle();
    await finishTurn(agent, settle, 250_000);
    await wait();
    expect((await chat.open("claude:old")).items.at(-1)).toMatchObject({ kind: "compaction", trigger: "idle", status: "running" });
    // Its own end doesn't set off another.
    await finishTurn(agent, settle, 250_000);
    await wait();
    expect(agent.compactions).toBe(1);

    const small = fakeAgent([assistant("h1", "from before")]);
    const second = chatWith(small, "beforeCacheExpires");
    await second.chat.send("claude:old", { text: "one", attachments: [], selection: SELECTION }, "queue");
    await second.settle();
    await finishTurn(small, second.settle, 50_000);
    const unwanted = fakeAgent([assistant("h1", "from before")]);
    const third = chatWith(unwanted, "onReturn");
    await third.chat.send("claude:old", { text: "one", attachments: [], selection: SELECTION }, "queue");
    await third.settle();
    await finishTurn(unwanted, third.settle, 250_000);
    await wait();
    expect([small.compactions, unwanted.compactions]).toEqual([0, 0]);
  });

  test("an existing thread opens from its history and resumes its own session on the first message", async () => {
    const agent = fakeAgent([assistant("h1", "from before")]);
    const { chat, settle } = chatWith(agent);
    expect((await chat.open("claude:old")).items).toMatchObject([{ text: "from before" }]);
    expect(agent.opened).toBe(0);
    await chat.send("claude:old", { text: "again", attachments: [], selection: SELECTION }, "queue");
    await settle();
    expect(agent.opened).toBe(1);
    expect((await chat.open("claude:old")).items.map((item) => item.kind)).toEqual(["assistant", "user"]);
    await expect(chat.open("claude:gone")).rejects.toThrow("no longer");
  });

  test("a session that ended is replaced by a resumed one on the next turn", async () => {
    const agent = fakeAgent();
    const { chat, settle } = chatWith(agent);
    const { threadId } = await chat.start({ agentId: "claude", cwd: "/repo", text: "one", attachments: [], selection: SELECTION });
    await settle();
    agent.finish({ status: "failed", error: "exited", ended: true });
    await settle();
    await chat.send(threadId, { text: "two", attachments: [], selection: SELECTION }, "queue");
    await settle();
    expect(agent.opened).toBe(2);
  });
});

describe("the command catalog", () => {
  const command = (name: string) => ({ name, description: "", argumentHint: "" });

  test("the agent is asked once per folder, and a session's own list replaces the answer and is told", async () => {
    const events: ServerEvent[] = [];
    let asked = 0;
    const catalog = createCommandCatalog({ ask: async () => (asked++, [command("compact"), command("__internal"), command("compact")]), emit: (event) => events.push(event) });
    expect(await catalog.list("claude", "/repo")).toEqual([command("compact")]);
    await catalog.list("claude", "/repo");
    expect(asked).toBe(1);
    catalog.learn("claude", "/repo", [command("review")]);
    expect(await catalog.list("claude", "/repo")).toEqual([command("review")]);
    expect(events).toEqual([{ name: "chat.commandsChanged", payload: { agentId: "claude", cwd: "/repo", commands: [command("review")] } }]);
    expect(await catalog.list("claude", "/other")).toEqual([command("compact")]);
  });

  test("an old answer stands while a fresh one is fetched, and when the agent can't be asked", async () => {
    let at = 0;
    let answer: Promise<ReturnType<typeof command>[]> = Promise.resolve([command("one")]);
    const catalog = createCommandCatalog({ ask: () => answer, emit: () => undefined, now: () => at });
    await catalog.list("codex", "/repo");
    at = 10 * 60_000;
    answer = Promise.resolve([command("two")]);
    expect(await catalog.list("codex", "/repo")).toEqual([command("one")]);
    expect(await catalog.list("codex", "/repo")).toEqual([command("two")]);
    at = 20 * 60_000;
    answer = Promise.reject(new Error("gone"));
    await catalog.list("codex", "/repo");
    expect(await catalog.list("codex", "/repo")).toEqual([command("two")]);
  });
});

describe("Claude Code's messages", () => {
  const stream = (event: object) => ({ type: "stream_event", parent_tool_use_id: null, event });
  const whole = (id: string, uuid: string, content: object[], parent: string | null = null) => ({ type: "assistant", uuid, parent_tool_use_id: parent, message: { id, model: "claude", content, usage: { input_tokens: 10, output_tokens: 5 } } });

  test("streamed text and thinking are settled by their whole blocks, not duplicated", () => {
    const items = collectItems((sink) => {
      const transcript = createClaudeTranscript(sink, () => 5);
      transcript.handle(stream({ type: "message_start", message: { id: "m1" } }));
      transcript.handle(stream({ type: "content_block_start", index: 0, content_block: { type: "thinking" } }));
      transcript.handle(stream({ type: "content_block_delta", index: 0, delta: { type: "thinking_delta", thinking: "hm" } }));
      transcript.handle(stream({ type: "content_block_stop", index: 0 }));
      transcript.handle(whole("m1", "u1", [{ type: "thinking", thinking: "hmm" }]));
      transcript.handle(stream({ type: "content_block_start", index: 1, content_block: { type: "text" } }));
      transcript.handle(stream({ type: "content_block_delta", index: 1, delta: { type: "text_delta", text: "Hi" } }));
      transcript.handle(whole("m1", "u2", [{ type: "text", text: "Hi there" }]));
    });
    expect(items).toMatchObject([
      { kind: "reasoning", text: "hmm", streaming: false },
      { kind: "assistant", text: "Hi there", streaming: false },
    ]);
  });

  test("a tool call takes its result, a subagent's calls point at it, and its words stay out", () => {
    const items = collectItems((sink) => {
      const transcript = createClaudeTranscript(sink, () => 5);
      transcript.handle(whole("m1", "u1", [{ type: "tool_use", id: "agent1", name: "Agent", input: { description: "Look around", prompt: "find it" } }]));
      transcript.handle(whole("m2", "u2", [{ type: "text", text: "inner words" }, { type: "tool_use", id: "t1", name: "Bash", input: { command: "ls" } }], "agent1"));
      transcript.handle({ type: "user", parent_tool_use_id: "agent1", message: { content: [{ type: "tool_result", tool_use_id: "t1", content: [{ type: "text", text: "a.txt" }] }] } });
      transcript.handle({ type: "user", parent_tool_use_id: null, message: { content: [{ type: "tool_result", tool_use_id: "agent1", is_error: true, content: "nope" }] } });
    });
    expect(items).toMatchObject([
      { id: "agent1", tool: "agent", title: "Look around", status: "failed", output: "nope", parentId: null },
      { id: "t1", tool: "command", title: "ls", status: "completed", output: "a.txt", parentId: "agent1" },
    ]);
  });

  test("history brings back prompts with what was attached, marks the steers, and skips Claude's own wrappers", () => {
    const items = collectItems((sink) => {
      const transcript = createClaudeTranscript(sink, () => 0);
      transcript.replay({ type: "user", uuid: "p0", message: { content: "<local-command-stdout>x</local-command-stdout>" } });
      transcript.replay({ type: "user", uuid: "q1", isQueuedCommand: true, message: { content: "and hurry" } });
      transcript.replay({ type: "user", uuid: "p1", message: { content: 'Look at this\n[Attached image "shot.png" is saved at: /tmp/shot.png]' } });
      transcript.replay(whole("m1", "u1", [{ type: "tool_use", id: "todo1", name: "TodoWrite", input: { todos: [{ content: "Step", status: "in_progress" }] } }]));
    });
    expect(items).toMatchObject([
      { kind: "user", text: "and hurry", steer: true },
      { kind: "user", text: "Look at this", steer: false, attachments: [{ name: "shot.png", path: "/tmp/shot.png" }] },
      { kind: "plan", entries: [{ text: "Step", status: "inProgress" }] },
    ]);
  });

  test("a compaction is one line from start to boundary, with the sizes it gives and the context it leaves", () => {
    const usages: unknown[] = [];
    const items = collectItems((sink) => {
      const transcript = createClaudeTranscript({ ...sink, usage: (usage) => void usages.push(usage) }, () => 5);
      transcript.handle({ type: "system", subtype: "status", status: "compacting" });
      transcript.handle({ type: "system", subtype: "status", status: null, compact_result: "success" });
      transcript.handle({ type: "system", subtype: "compact_boundary", uuid: "b1", compact_metadata: { trigger: "auto", pre_tokens: 42_000, post_tokens: 10_000 } });
    });
    expect(items).toMatchObject([{ kind: "compaction", trigger: "agent", status: "completed", before: 42_000, after: 10_000 }]);
    expect(usages).toEqual([{ used: 10_000, max: null }]);
  });

  test("a reply says how full the context is and until when it stays cached, live or read back", () => {
    const reply = (uuid: string, usage: object) => ({ type: "assistant", uuid, parent_tool_use_id: null, message: { id: uuid, model: "claude", content: [{ type: "text", text: uuid }], usage } });
    let at = 1_000;
    const stored = collectConversation((sink) => {
      const transcript = createClaudeTranscript(sink, () => at);
      transcript.replay(reply("a", { input_tokens: 10, cache_creation_input_tokens: 90, cache_creation: { ephemeral_1h_input_tokens: 90 } }));
      at = 5_000;
      // A request that only reads the cache keeps it alive as long as the one that wrote it.
      transcript.replay(reply("b", { input_tokens: 5, cache_read_input_tokens: 100, cache_creation: { ephemeral_1h_input_tokens: 0 } }));
    });
    expect(stored).toMatchObject({ usage: { used: 105, max: null }, cacheExpiresAt: 5_000 + 60 * 60_000 });
    const compacted = collectConversation((sink) => createClaudeTranscript(sink, () => 0).replay({ type: "system", subtype: "compact_boundary", compactMetadata: { preTokens: 900 } }));
    expect(compacted.usage).toBeNull();
  });

  test("a compaction that fails says why once, not again as a reply", () => {
    const items = collectItems((sink) => {
      const transcript = createClaudeTranscript(sink, () => 5);
      transcript.handle({ type: "system", subtype: "status", status: "compacting" });
      transcript.handle({ type: "system", subtype: "status", status: null, compact_result: "failed", compact_error: "Not enough messages to compact." });
      transcript.handle({ type: "assistant", uuid: "s1", parent_tool_use_id: null, message: { id: "s1", model: "<synthetic>", content: [{ type: "text", text: "Not enough messages to compact." }] } });
    });
    expect(items).toMatchObject([{ kind: "compaction", status: "failed", detail: "Not enough messages to compact." }]);
  });

  test("history shows a compaction as itself: not its command, nor the summary it left", () => {
    const items = collectItems((sink) => {
      const transcript = createClaudeTranscript(sink, () => 7);
      transcript.replay({ type: "system", subtype: "compact_boundary", uuid: "b1", compactMetadata: { trigger: "manual", preTokens: 900 } });
      transcript.replay({ type: "user", uuid: "s1", message: { content: "This session is being continued from a previous conversation that ran out of context." } });
      transcript.replay({ type: "user", uuid: "c1", message: { content: "<command-name>/compact</command-name>\n<command-args></command-args>" } });
      transcript.replay({ type: "user", uuid: "c2", message: { content: "<command-name>/compact</command-name>\n<command-args>keep the plan</command-args>" } });
    }, () => 7);
    expect(items).toMatchObject([{ kind: "compaction", trigger: "user", status: "completed", before: 900, after: null, createdAt: 7 }, { kind: "user", text: "/compact keep the plan" }]);
  });

  test("what a transcript held before its last compaction is found by walking back across every boundary", () => {
    const record = (uuid: string, parentUuid: string | null, extra: object) => ({ uuid, parentUuid, ...extra });
    const boundary = (uuid: string, logicalParentUuid: string) => record(uuid, null, { type: "system", subtype: "compact_boundary", logicalParentUuid });
    const records = [
      record("u1", null, { type: "user" }),
      record("a1", "u1", { type: "assistant" }),
      record("side", "u1", { type: "assistant", isSidechain: true }),
      boundary("b1", "a1"),
      record("s1", "b1", { type: "user", isCompactSummary: true }),
      record("u2", "s1", { type: "user" }),
      record("x", "u2", { type: "attachment" }),
      boundary("b2", "x"),
      record("s2", "b2", { type: "user", isCompactSummary: true }),
      record("u3", "s2", { type: "user" }),
    ];
    expect(throughLastCompaction(records).map((entry) => entry["uuid"])).toEqual(["u1", "a1", "b1", "u2", "b2"]);
    expect(throughLastCompaction(records.slice(0, 2))).toEqual([]);
  });

  test("tools read as what they do", () => {
    expect(describeClaudeTool("Edit", { file_path: "/a.ts", old_string: "x", new_string: "y" })).toMatchObject({ tool: "edit", title: "/a.ts", diffs: [{ path: "/a.ts", oldText: "x", newText: "y" }] });
    expect(describeClaudeTool("mcp__linear__create_issue", { title: "t" })).toMatchObject({ tool: "mcp", title: "linear · create_issue" });
    expect(describeClaudeTool("Mystery", {})).toEqual({ tool: "other", title: "Mystery", input: null, diffs: [] });
    expect(todoEntries("Bash", {})).toBeNull();
  });

  test("a result says how its turn ended", () => {
    expect(turnOutcome({ subtype: "success", is_error: false }, false)).toEqual({ status: "completed" });
    expect(turnOutcome({ subtype: "success", is_error: true, result: "API Error: 529" }, false)).toEqual({ status: "failed", error: "API Error: 529" });
    expect(turnOutcome({ subtype: "error_during_execution", errors: ["boom"] }, false)).toEqual({ status: "failed", error: "boom" });
    expect(turnOutcome({ subtype: "error_during_execution", terminal_reason: "aborted_tools" }, false)).toEqual({ status: "interrupted" });
    expect(turnOutcome({ subtype: "error_during_execution" }, true)).toEqual({ status: "interrupted" });
  });
});

describe("attachments", () => {
  test("every attachment is named with its path, and the prompt splits back into both", async () => {
    const attachments = [{ name: "notes.txt", mediaType: "text/plain", path: "/tmp/notes.txt" }];
    const { text, images } = await promptParts("Read it", attachments, true);
    expect(images).toEqual([]);
    expect(splitAttachmentLines(text)).toMatchObject({ text: "Read it", attachments: [{ name: "notes.txt", path: "/tmp/notes.txt" }] });
    expect(splitAttachmentLines("no attachments [here]")).toEqual({ text: "no attachments [here]", attachments: [] });
  });

  test("a stored file keeps only a plain extension from its name", () => {
    expect(safeExtension("Shot 1.PNG")).toBe(".png");
    expect(safeExtension("../../etc/passwd")).toBe("");
    expect(safeExtension("archive.tar.gz/../x")).toBe("");
  });
});

describe("projects", () => {
  let directory: string;
  beforeAll(async () => void (directory = await mkdtemp(join(tmpdir(), "kosmos-projects-"))));
  afterAll(() => rm(directory, { recursive: true, force: true }));

  test("a folder is added once, listed, and forgotten; a missing one is refused", async () => {
    const db = new DatabaseSync(":memory:");
    migrate(db);
    const events: ServerEvent[] = [];
    const projects = createProjectService({ db, emit: (event) => events.push(event), now: () => 7 });
    const added = await projects.add(`${directory}/`);
    expect(added).toEqual({ path: directory, name: directory.split("/").at(-1), addedAt: 7 });
    await projects.add(directory);
    expect(projects.list()).toHaveLength(1);
    await expect(projects.add(join(directory, "missing"))).rejects.toThrow("isn't a folder");
    expect(projects.containing(join(directory, "src"))).toEqual({ path: directory, name: added.name });
    projects.remove(directory);
    expect(projects.list()).toEqual([]);
    expect(events.at(-1)).toEqual({ name: "projects.changed", payload: [] });
  });

  test("the innermost project holds a folder, and a sibling with a shared prefix doesn't", () => {
    const projects = [
      { path: "/work", name: "work", addedAt: 0 },
      { path: "/work/app", name: "app", addedAt: 0 },
    ];
    expect(innermostProject(projects, "/work/app/src")?.name).toBe("app");
    expect(innermostProject(projects, "/work/application")?.name).toBe("work");
    expect(innermostProject(projects, "/workshop")).toBeNull();
  });
});

test("idle is where every thread's state starts", () => {
  expect(createChatLedger([], () => undefined).state()).toBe(IDLE_CHAT_STATE);
});
