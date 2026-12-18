import { DatabaseSync } from "node:sqlite";
import type { ChatItem, ServerEvent, TurnSelection } from "@kosmos/contracts";
import { describe, expect, test, vi } from "vitest";
import type { AgentAdapter, TurnOutcome } from "../src/chat/agent-session.ts";
import { createChatService } from "../src/chat/chat-service.ts";
import { collectConversation } from "../src/chat/collected-items.ts";
import { createTurnJournal } from "../src/chat/turn-journal.ts";
import { parseProcessStat } from "../src/host/process-table.ts";
import { createServerLifetime } from "../src/server-lifetime.ts";
import { migrate } from "../src/storage/migrations.ts";
import { busyClaudeProcess } from "../src/threads/claude-running.ts";
import { lastMarkerIn } from "../src/threads/codex-running.ts";
import { createThreadIndex } from "../src/threads/thread-index.ts";
import { createSettlementStore } from "../src/threads/thread-settlement.ts";
import { createThreadWatch, type RunningElsewhere } from "../src/threads/thread-watch.ts";

const SELECTION: TurnSelection = { model: null, effort: null, access: "full" };
const said = (id: string, text: string): ChatItem => ({ kind: "user", id, createdAt: 1, text, attachments: [], steer: false });
const answered = (id: string, text: string): ChatItem => ({ kind: "assistant", id, createdAt: 1, text, streaming: false });
const call = (id: string, status: "running" | "completed"): ChatItem => ({ kind: "tool", id, createdAt: 1, tool: "command", name: "Bash", title: "ls", status, input: null, output: null, images: [], diffs: [], exitCode: null, parentId: null });
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

function database(): DatabaseSync {
  const db = new DatabaseSync(":memory:");
  migrate(db);
  return db;
}

/** A chat over one stored thread, `claude:old`, whose history and whether it's running elsewhere the test sets. */
function chatOver(history: { items: ChatItem[] }, options: { db?: DatabaseSync; elsewhere?: () => RunningElsewhere } = {}) {
  const events: ServerEvent[] = [];
  const reads: boolean[] = [];
  let finish: (outcome: TurnOutcome) => void = () => undefined;
  let closed = 0;
  const adapter: AgentAdapter = {
    agent: "claude",
    options: async () => ({ agent: "claude", models: [], defaultModel: null, accessModes: ["full"], images: true }),
    history: async (request) => (reads.push(request.live), { items: [...history.items], usage: null, cacheExpiresAt: null }),
    open: async (request) => ({
      nativeId: request.resume ?? "new",
      run: () => new Promise((resolve) => (finish = resolve)),
      interrupt: async () => finish({ status: "interrupted" }),
      close: () => void closed++,
    }),
  };
  const chat = createChatService({
    adapters: { claude: adapter },
    runtime: async () => ({ executable: "/bin/agent", env: {} }),
    agentName: (id) => id,
    threads: {
      find: (id) => ({ id, agent: "claude", nativeId: "old", title: "Old", cwd: "/repo", branch: null, project: null, createdAt: 0, updatedAt: 0, settled: false, running: null }),
      whenScanned: async () => undefined,
      track: () => undefined,
      refresh: () => undefined,
      announce: () => undefined,
    },
    settings: () => ({ idleCompaction: "off", autoCompactAt: null }),
    ...(options.db ? { journal: createTurnJournal(options.db, () => 500) } : {}),
    ...(options.elsewhere ? { elsewhere: options.elsewhere } : {}),
    emit: (event) => events.push(event),
  });
  return { chat, events, reads, finish: (outcome: TurnOutcome) => finish(outcome), closed: () => closed };
}

const message = (text: string) => ({ text, attachments: [], selection: SELECTION });

describe("a server with no window attached", () => {
  test("leaves once nothing is running, and not before", () => {
    vi.useFakeTimers();
    let attached = 1;
    let working = true;
    const leave = vi.fn();
    const lifetime = createServerLifetime({ attached: () => attached, working: () => working, leave, lingerMs: 100 });
    lifetime.consider();
    attached = 0;
    lifetime.consider();
    vi.advanceTimersByTime(1_000);
    expect(leave).not.toHaveBeenCalled();
    working = false;
    lifetime.consider();
    vi.advanceTimersByTime(99);
    expect(leave).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(leave).toHaveBeenCalledOnce();
    vi.useRealTimers();
  });

  test("stays for a window that comes back within the linger", () => {
    vi.useFakeTimers();
    let attached = 0;
    const leave = vi.fn();
    const lifetime = createServerLifetime({ attached: () => attached, working: () => false, leave, lingerMs: 100 });
    lifetime.consider();
    vi.advanceTimersByTime(50);
    attached = 1;
    lifetime.consider();
    vi.advanceTimersByTime(500);
    expect(leave).not.toHaveBeenCalled();
    vi.useRealTimers();
  });
});

describe("a server that stopped mid-work", () => {
  test("leaves the turn it cut marked and the queue held, for the next server to bring back", async () => {
    const db = database();
    const history = { items: [said("u1", "first")] };
    const before = chatOver(history, { db });
    await before.chat.send("claude:old", message("go"), "queue");
    await before.chat.send("claude:old", message("and then this"), "queue");
    await settle();

    const after = chatOver(history, { db });
    const opened = await after.chat.open("claude:old");
    expect(opened.items.at(-1)).toMatchObject({ kind: "notice", ends: "interrupted", text: "Interrupted when Kosmos stopped", createdAt: 500 });
    expect(opened.state).toMatchObject({ status: "idle", queueHeld: true, queued: [{ text: "and then this" }] });

    after.chat.resume("claude:old");
    await settle();
    expect((await after.chat.open("claude:old")).state).toMatchObject({ status: "running", queued: [] });
  });

  test("says nothing of a turn that ended, or of a thread that moved on since", async () => {
    const db = database();
    const history = { items: [said("u1", "first")] };
    const before = chatOver(history, { db });
    await before.chat.send("claude:old", message("go"), "queue");
    await settle();
    before.finish({ status: "completed" });
    await settle();
    expect(createTurnJournal(db).unfinished("claude:old")).toBeNull();

    await before.chat.send("claude:old", message("again"), "queue");
    await settle();
    const after = chatOver(history, { db });
    await after.chat.send("claude:old", message("on we go"), "queue");
    await settle();
    expect(createTurnJournal(db, () => 900).unfinished("claude:old")).toEqual({ cutAt: 900, waiting: [] });
  });
});

describe("a thread another app is running", () => {
  test("opens as watched, with its unfinished end left running", async () => {
    const history = { items: [said("u1", "go"), call("t1", "running")] };
    const { chat, reads } = chatOver(history, { elsewhere: () => new Map([["claude:old", "r1"]]) });
    const opened = await chat.open("claude:old");
    expect(reads).toEqual([true]);
    expect(opened.state).toMatchObject({ status: "idle", elsewhere: true });
    await expect(chat.send("claude:old", message("hi"), "queue")).rejects.toThrow("Another app is running this thread");
  });

  test("is read again as its history grows, sending only what's new, and is Kosmos's again once the turn ends", async () => {
    const history = { items: [said("u1", "go")] };
    const { chat, events, reads } = chatOver(history);
    await chat.open("claude:old");
    history.items.push(call("t1", "running"));
    chat.follow(new Map([["claude:old", "r1"]]));
    await settle();
    expect((await chat.open("claude:old")).state.elsewhere).toBe(true);
    expect(events.flatMap((event) => (event.name === "chat.changed" && event.payload.change.type === "item" ? [event.payload.change.item.id] : []))).toEqual(["t1"]);

    history.items[1] = call("t1", "completed");
    history.items.push(answered("a1", "done"));
    chat.follow(new Map([["claude:old", "r2"]]));
    chat.follow(new Map([["claude:old", "r2"]]));
    await settle();
    chat.follow(new Map());
    await settle();
    const ended = await chat.open("claude:old");
    expect(reads).toEqual([false, true, true, false]);
    expect(ended.state.elsewhere).toBe(false);
    expect(ended.items).toEqual(history.items);
    await chat.send("claude:old", message("now me"), "queue");
    expect((await chat.open("claude:old")).state.status).toBe("running");
  });

  test("gives up the session Kosmos held and takes the history's reading over its own", async () => {
    const history = { items: [said("u1", "first")] };
    const { chat, finish, closed } = chatOver(history);
    await chat.send("claude:old", message("go"), "queue");
    await settle();
    finish({ status: "completed" });
    await settle();
    history.items.push(said("u2", "go"), answered("a2", "done"), said("u3", "typed in a terminal"));
    chat.follow(new Map([["claude:old", "r1"]]));
    await settle();
    expect(closed()).toBe(1);
    expect((await chat.open("claude:old")).items).toEqual(history.items);
  });

  test("is left alone while Kosmos runs its turn, whatever the agent's store says", async () => {
    const history = { items: [said("u1", "first")] };
    const { chat } = chatOver(history);
    await chat.send("claude:old", message("go"), "queue");
    await settle();
    chat.follow(new Map([["claude:old", "r1"]]));
    await settle();
    expect((await chat.open("claude:old")).state).toMatchObject({ status: "running", elsewhere: false });
  });

  test("a live history keeps what follows its last prompt as found, and settles what came before", () => {
    const items = [call("t0", "running"), said("u1", "go"), call("t1", "running")];
    const replay = (sink: { upsert(item: ChatItem): void }) => items.forEach((item) => sink.upsert(item));
    expect(collectConversation(replay, undefined, true).items.map((item) => item.kind === "tool" && item.status)).toEqual(["completed", false, "running"]);
    expect(collectConversation(replay).items.map((item) => item.kind === "tool" && item.status)).toEqual(["completed", false, "completed"]);
  });
});

describe("the watch for threads running elsewhere", () => {
  test("reports a turn beginning, its history growing and its end, forgiving one missed look", async () => {
    vi.useFakeTimers();
    const looks: { nativeId: string; revision: string }[][] = [[{ nativeId: "a", revision: "1" }], [{ nativeId: "a", revision: "1" }], [{ nativeId: "a", revision: "2" }], [], []];
    const reported: [string[], boolean][] = [];
    const watch = createThreadWatch({
      sources: [{ agent: "claude", list: async () => [], running: async () => looks.shift() ?? [] }],
      env: {},
      changed: (running, turns) => reported.push([[...running].map(([id, revision]) => `${id}@${revision}`), turns]),
      pollMs: 10,
    });
    await vi.advanceTimersByTimeAsync(100);
    expect(reported).toEqual([
      [["claude:a@1"], true],
      [["claude:a@2"], false],
      [[], true],
    ]);
    watch.dispose();
    vi.useRealTimers();
  });
});

describe("what the agents' stores say of running turns", () => {
  test("a Claude Code process is at a turn when its record says anything but idle", () => {
    const record = { sessionId: "s1", pid: 42, procStart: "9001", status: "busy" };
    expect(busyClaudeProcess(JSON.stringify(record))).toEqual({ sessionId: "s1", pid: 42, startTime: "9001" });
    expect(busyClaudeProcess(JSON.stringify({ ...record, status: "idle" }))).toBeNull();
    expect(busyClaudeProcess(JSON.stringify({ sessionId: "s1", pid: 42 }))).toBeNull();
    expect(busyClaudeProcess("{cut")).toBeNull();
  });

  test("a Codex rollout's last turn marker counts, not one quoted inside a record", () => {
    const record = (type: string, extra = "") => `{"timestamp":"t","type":"event_msg","payload":{"type":"${type}"${extra}}}`;
    expect(lastMarkerIn([record("task_started"), record("token_count")].join("\n"))).toBe("task_started");
    expect(lastMarkerIn([record("task_started"), record("task_complete")].join("\n"))).toBe("task_complete");
    expect(lastMarkerIn([record("task_started"), record("turn_aborted")].join("\n"))).toBe("turn_aborted");
    const quoted = record("item_completed", `,"text":${JSON.stringify(record("task_complete"))}`);
    expect(lastMarkerIn([record("task_started"), quoted].join("\n"))).toBe("task_started");
    expect(lastMarkerIn(record("token_count"))).toBeNull();
  });

  test("a process's parent and start time are read past a name with spaces and brackets", () => {
    const stat = `77 (tmux: server (1)) S 12 77 60 0 -1 4194560 1 0 0 0 0 0 0 0 20 0 1 0 210775 1 2`;
    expect(parseProcessStat(stat)).toEqual({ parent: 12, session: 60, startTime: "210775" });
  });
});

test("a thread at work is listed as running and never shelved", async () => {
  const db = database();
  const now = 1_000_000;
  createSettlementStore(db).firstScanAt(now);
  let running: "here" | "elsewhere" | null = "elsewhere";
  const index = createThreadIndex({
    db,
    env: {},
    sources: [{ agent: "claude", list: async () => [{ nativeId: "a", title: "A", cwd: "/nowhere", branch: null, createdAt: 1, updatedAt: 1 }] }],
    emit: () => undefined,
    running: () => running,
    now: () => now,
  });
  index.refresh();
  await vi.waitFor(() => expect(index.snapshot().scanning).toBe(false));
  expect(index.snapshot().threads[0]).toMatchObject({ running: "elsewhere", settled: false });
  running = null;
  expect(index.snapshot().threads[0]).toMatchObject({ running: null, settled: true });
});
