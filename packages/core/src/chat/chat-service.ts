import { randomUUID } from "node:crypto";
import {
  type AgentChatOptions,
  type AgentId,
  type ChatAttachment,
  type ChatItem,
  type ChatRequest,
  type ChatResponse,
  type ChatSettings,
  type ChatSnapshot,
  type ChatState,
  type CompactionTrigger,
  type FollowUp,
  IDLE_CHAT_STATE,
  IDLE_COMPACTION_MIN_TOKENS,
  type QueuedMessage,
  type ServerEvent,
  isCompactCommand,
  isSlashCommand,
  type SlashCommand,
  type TurnSelection,
} from "@kosmos/contracts";
import type { AgentRuntime } from "../agents/agent-service.ts";
import { titleFromPrompt, UNTITLED } from "../threads/native-thread.ts";
import type { ThreadIndex } from "../threads/thread-index.ts";
import type { RunningElsewhere } from "../threads/thread-watch.ts";
import type { AgentAdapter, AgentSession, SessionSink, StoredConversation, TurnInput, TurnOutcome } from "./agent-session.ts";
import { type ChatLedger, createChatLedger } from "./chat-ledger.ts";
import { createCommandCatalog } from "./command-catalog.ts";
import { type CompactionLog, createCompactionLog } from "./compaction-log.ts";
import { type ImageFile, readImageFile } from "./image-file.ts";
import { forgetfulImageStore, type ToolImageStore } from "./tool-image-store.ts";
import { forgetfulJournal, type TurnJournal, type Unfinished } from "./turn-journal.ts";

/** A session nobody has talked to for this long gives its process back. */
const IDLE_SESSION_MS = 15 * 60_000;
/** Conversations kept in memory after being opened; ones with a live session always stay. */
const MAX_RESTING_THREADS = 24;
/** An idle thread is compacted this long before its cache runs out, so the compaction itself still reads from it. */
const CACHE_LEAD_MS = 2 * 60_000;

export interface ChatMessage {
  readonly text: string;
  readonly attachments: readonly ChatAttachment[];
  readonly selection: TurnSelection;
}

export interface NewThread extends ChatMessage {
  readonly agentId: AgentId;
  readonly cwd: string;
}

export interface ChatService {
  options(agentId: AgentId): Promise<AgentChatOptions>;
  /** The slash commands the agent offers in a folder. */
  commands(agentId: AgentId, cwd: string): Promise<SlashCommand[]>;
  open(threadId: string): Promise<ChatSnapshot>;
  start(thread: NewThread): Promise<{ threadId: string }>;
  /**
   * `followUp` says what the message does to a turn already running: join it, or wait for its end.
   * `compactFirst` compacts an idle thread before the message, which then goes out behind it.
   */
  send(threadId: string, message: ChatMessage, followUp: FollowUp, compactFirst?: boolean): Promise<void>;
  interrupt(threadId: string): Promise<void>;
  respond(threadId: string, requestId: string, response: ChatResponse): void;
  unqueue(threadId: string, messageId: string): void;
  /** Sends a queued message at once: into the running turn, or as a turn of its own. */
  sendNow(threadId: string, messageId: string): Promise<void>;
  /** Lets a held queue go on. */
  resume(threadId: string): void;
  /** A picture the thread's conversation shows, by the path a reply or a tool call gives it. */
  image(threadId: string, source: string): Promise<ImageFile>;
  /** Whether Kosmos itself is running a turn on the thread. */
  runs(threadId: string): boolean;
  /**
   * Takes in which threads other apps are running a turn on. The opened ones among them are read
   * again as their history grows; one whose turn ended is read a last time and becomes Kosmos's to use.
   */
  follow(elsewhere: RunningElsewhere): void;
  /** Whether a turn is running, or a compaction is due on its own, that should go on with no window attached. */
  working(): boolean;
  /** Closes every session; call once, on the way out. */
  dispose(): void;
}

export interface ChatServiceOptions {
  readonly adapters: Readonly<Partial<Record<AgentId, AgentAdapter>>>;
  readonly runtime: (agentId: AgentId) => Promise<AgentRuntime | null>;
  readonly agentName: (agentId: AgentId) => string;
  readonly threads: Pick<ThreadIndex, "find" | "whenScanned" | "track" | "refresh" | "announce">;
  /** The threads other apps are running a turn on right now; none when absent. */
  readonly elsewhere?: () => RunningElsewhere;
  readonly settings: () => Pick<ChatSettings, "idleCompaction" | "autoCompactAt">;
  /** Where running turns and queued messages are kept for a server that stops mid-work; nowhere when absent. */
  readonly journal?: TurnJournal;
  /** Where the pictures tool calls return are kept; they're left out when absent. */
  readonly images?: ToolImageStore;
  readonly emit: (event: ServerEvent) => void;
  readonly now?: () => number;
}

interface ThreadRecord {
  /** Empty until a new thread's session has named itself. */
  id: string;
  readonly agent: AgentId;
  nativeId: string;
  readonly cwd: string;
  readonly ledger: ChatLedger;
  readonly compactions: CompactionLog;
  readonly sink: SessionSink;
  /** Requests waiting on the user, by id. */
  readonly asked: Map<string, (response: ChatResponse | null) => void>;
  /** Answers a waiting request, or withdraws it with null. */
  readonly settle: (requestId: string, response: ChatResponse | null) => void;
  session: AgentSession | null;
  /** What each waiting message runs with, queued or steering; the messages are in the ledger's state. */
  readonly selections: Map<string, TurnSelection>;
  /** The user stopped the running turn, so nothing follows it on its own. */
  stopped: boolean;
  /** The running compaction is being stopped for a queued message that was sent now. */
  skipped: boolean;
  /** What the last turn ran with, for a compaction Kosmos begins on its own. */
  selection: TurnSelection | null;
  /** Kosmos has run a turn on it since it was read, so its items aren't the ones its history would give. */
  ranHere: boolean;
  /** The history revision last read while another app runs the thread; null when none does. */
  followed: string | null;
  /** A reading of the history is under way, and whether it's already out of date. */
  rereading: boolean;
  reread: boolean;
  /** The waiting messages as last written to the journal, to write them only when they change. */
  journaled: Pick<ChatState, "queued" | "steering">;
  /** Compacts the thread just before its cache runs out, unless something happens first. */
  compactTimer: ReturnType<typeof setTimeout> | null;
  idleTimer: ReturnType<typeof setTimeout> | null;
  touchedAt: number;
}

export function createChatService(options: ChatServiceOptions): ChatService {
  const now = options.now ?? Date.now;
  const journal = options.journal ?? forgetfulJournal;
  const images = options.images ?? forgetfulImageStore;
  const records = new Map<string, ThreadRecord>();
  const loading = new Map<string, Promise<ThreadRecord>>();
  const optionsByAgent = new Map<AgentId, Promise<AgentChatOptions>>();

  const commands = createCommandCatalog({
    ask: async (agentId, cwd) => (await adapterFor(agentId).commands?.(await runtimeFor(agentId), cwd)) ?? [],
    emit: options.emit,
    now,
  });

  const adapterFor = (agentId: AgentId): AgentAdapter => {
    const adapter = options.adapters[agentId];
    if (!adapter) throw new Error(`${options.agentName(agentId)} can't run threads in Kosmos yet.`);
    return adapter;
  };

  const runtimeFor = async (agentId: AgentId): Promise<AgentRuntime> => {
    const runtime = await options.runtime(agentId);
    if (!runtime) throw new Error(`${options.agentName(agentId)} isn't installed.`);
    return runtime;
  };

  const newRecord = (agent: AgentId, cwd: string, items: readonly ChatItem[]): ThreadRecord => {
    const asked = new Map<string, (response: ChatResponse | null) => void>();
    const ledger = createChatLedger(items, (revision, change) => {
      if (!record.id) return;
      if (change.type === "state") journalWaiting(record);
      options.emit({ name: "chat.changed", payload: { threadId: record.id, revision, change } });
    });
    const settle = (requestId: string, response: ChatResponse | null) => {
      const resolve = asked.get(requestId);
      if (!resolve) return;
      asked.delete(requestId);
      ledger.setState({ requests: ledger.state().requests.filter((request) => request.id !== requestId) });
      resolve(response);
    };
    const compactions = createCompactionLog(ledger, now);
    const sink: SessionSink = {
      upsert: (item) => ledger.upsert(images.keep(item)),
      item: ledger.item,
      appendText: ledger.appendText,
      appendOutput: ledger.appendOutput,
      ask: (request: ChatRequest) =>
        new Promise((resolve) => {
          asked.set(request.id, resolve);
          ledger.setState({ requests: [...ledger.state().requests, request] });
        }),
      withdraw: (requestId) => settle(requestId, null),
      usage: (usage) => ledger.setState({ usage }),
      cached: (cacheExpiresAt) => ledger.setState({ cacheExpiresAt }),
      compaction: compactions.report,
      commands: (offered) => commands.learn(agent, cwd, offered),
    };
    const record: ThreadRecord = {
      id: "",
      agent,
      nativeId: "",
      cwd,
      ledger,
      compactions,
      sink,
      asked,
      settle,
      session: null,
      selections: new Map(),
      stopped: false,
      skipped: false,
      selection: null,
      ranHere: false,
      followed: null,
      rereading: false,
      reread: false,
      journaled: NOTHING_WAITING,
      compactTimer: null,
      idleTimer: null,
      touchedAt: now(),
    };
    return record;
  };

  /** Keeps what waits on a thread where a restart can find it, the unread steers first as they would be after a stop. */
  const journalWaiting = (record: ThreadRecord) => {
    const { queued, steering } = record.ledger.state();
    if (queued === record.journaled.queued && steering === record.journaled.steering) return;
    record.journaled = { queued, steering };
    const waiting = [...steering, ...queued].flatMap((message) => {
      const selection = record.selections.get(message.id);
      return selection ? [{ ...message, selection }] : [];
    });
    journal.waiting(record.id, waiting);
  };

  /** Brings back what a stopped server left: a word on the turn it cut, and the queue, held for the user to let go. */
  const restore = (record: ThreadRecord, left: Unfinished) => {
    if (left.cutAt !== null) record.ledger.upsert(notice(`cut-${left.cutAt}`, "interrupted", "Interrupted when Kosmos stopped", left.cutAt));
    if (left.waiting.length === 0) return;
    for (const { selection, id } of left.waiting) record.selections.set(id, selection);
    const queued = left.waiting.map(({ id, text, attachments }) => ({ id, text, attachments }));
    record.ledger.setState({ queued, queueHeld: true });
  };

  const snapshot = (record: ThreadRecord): ChatSnapshot => {
    record.ledger.flush();
    return {
      threadId: record.id,
      agent: record.agent,
      cwd: record.cwd,
      revision: record.ledger.revision,
      items: [...record.ledger.items()],
      state: record.ledger.state(),
    };
  };

  /** The thread's record, reading its past from the agent's history the first time. */
  const load = (threadId: string): Promise<ThreadRecord> => {
    const known = records.get(threadId);
    if (known) {
      known.touchedAt = now();
      return Promise.resolve(known);
    }
    let pending = loading.get(threadId);
    if (!pending) {
      pending = readThread(threadId).finally(() => loading.delete(threadId));
      loading.set(threadId, pending);
    }
    return pending;
  };

  /** A window restored at start opens its threads before the first scan has listed them. */
  const findThread = async (threadId: string) => {
    const listed = options.threads.find(threadId);
    if (listed) return listed;
    await options.threads.whenScanned();
    return options.threads.find(threadId);
  };

  const readThread = async (threadId: string): Promise<ThreadRecord> => {
    const thread = await findThread(threadId);
    if (!thread) throw new Error("That thread is no longer in its agent's history.");
    const revision = options.elsewhere?.().get(threadId) ?? null;
    const stored = await readHistory(thread.agent, thread.nativeId, thread.cwd, revision !== null).catch(unreadable(thread.nativeId));
    const record = newRecord(thread.agent, thread.cwd, stored.items);
    record.followed = revision;
    record.ledger.setState({ usage: stored.usage, cacheExpiresAt: stored.cacheExpiresAt, elsewhere: revision !== null });
    record.id = threadId;
    record.nativeId = thread.nativeId;
    const left = journal.unfinished(threadId);
    if (left) restore(record, left);
    records.set(threadId, record);
    dropRestingThreads();
    return record;
  };

  const readHistory = async (agent: AgentId, nativeId: string, cwd: string, live: boolean): Promise<StoredConversation> => {
    const stored = await adapterFor(agent).history({ runtime: await runtimeFor(agent), nativeId, cwd, live });
    return { ...stored, items: stored.items.map(images.keep) };
  };

  /** Begins, goes on or stops watching a thread, by whether another app is running it and how far its history has got. */
  const followRecord = (record: ThreadRecord, revision: string | null) => {
    // A turn Kosmos runs is its own, whatever the agent's store makes of the process running it.
    if (record.ledger.state().status === "running" || record.followed === revision) return;
    if (record.followed === null) takenElsewhere(record);
    record.followed = revision;
    void rereadHistory(record);
  };

  /** The session here knows nothing of what the other app says next, so the next turn here starts from the history. */
  const takenElsewhere = (record: ThreadRecord) => {
    forgetIdleCompaction(record);
    closeSession(record);
    record.ledger.setState({ elsewhere: true });
  };

  /** Reads the history until a reading is of its latest revision, then says so if the other app's turn is over. */
  const rereadHistory = async (record: ThreadRecord) => {
    record.reread = true;
    if (record.rereading) return;
    record.rereading = true;
    while (record.reread) {
      record.reread = false;
      // A reading that fails is only missed: the next change to the history brings another.
      const stored = await readHistory(record.agent, record.nativeId, record.cwd, record.followed !== null).catch(() => null);
      if (stored) takeIn(record, stored);
    }
    record.rereading = false;
    if (record.followed === null) record.ledger.setState({ elsewhere: false });
  };

  /** Brings the conversation up to a new reading of it, sending only the items that differ. */
  const takeIn = (record: ThreadRecord, stored: StoredConversation) => {
    // Items made by a turn run here carry other ids than the history's, so they can't be told apart one by one.
    if (record.ranHere) record.ledger.replace(stored.items);
    else for (const item of stored.items) if (!sameItem(item, record.ledger.item(item.id))) record.ledger.upsert(item);
    record.ranHere = false;
    const { usage, cacheExpiresAt } = record.ledger.state();
    if (!sameUsage(usage, stored.usage) || cacheExpiresAt !== stored.cacheExpiresAt) record.ledger.setState({ usage: stored.usage, cacheExpiresAt: stored.cacheExpiresAt });
  };

  const dropRestingThreads = () => {
    const resting = [...records.values()].filter((record) => !record.session && record.followed === null && record.ledger.state().status === "idle");
    const excess = resting.toSorted((a, b) => a.touchedAt - b.touchedAt).slice(0, Math.max(0, resting.length - MAX_RESTING_THREADS));
    for (const record of excess) records.delete(record.id);
  };

  const openSession = async (record: ThreadRecord, selection: TurnSelection): Promise<AgentSession> => {
    record.session ??= await adapterFor(record.agent).open({
      runtime: await runtimeFor(record.agent),
      cwd: record.cwd,
      resume: record.nativeId || null,
      selection,
      autoCompactAt: options.settings().autoCompactAt,
      sink: record.sink,
    });
    return record.session;
  };

  const closeSession = (record: ThreadRecord) => {
    if (record.idleTimer) clearTimeout(record.idleTimer);
    record.idleTimer = null;
    record.session?.close();
    record.session = null;
  };

  const restWhenIdle = (record: ThreadRecord) => {
    record.idleTimer = setTimeout(() => closeSession(record), IDLE_SESSION_MS);
    record.idleTimer.unref();
  };

  const beginTurn = (record: ThreadRecord, message: ChatMessage, compactionTrigger: CompactionTrigger = "user") => {
    if (record.idleTimer) clearTimeout(record.idleTimer);
    record.idleTimer = null;
    forgetIdleCompaction(record);
    record.selection = message.selection;
    record.ranHere = true;
    record.touchedAt = now();
    record.stopped = false;
    record.skipped = false;
    const compacting = isCompactCommand(message);
    // A compaction is the thing happening, where any other turn opens with what was said.
    if (compacting) record.compactions.begin(compactionTrigger);
    else record.ledger.upsert(userItem(message, false, now()));
    record.ledger.setState({ status: "running", turnStartedAt: now(), compacting });
    journal.began(record.id);
    options.threads.announce();
  };

  const runTurn = async (record: ThreadRecord, message: ChatMessage): Promise<void> => {
    const outcome = await runSession(record, message);
    const steers = unreadSteers(record, outcome);
    if (steers) return runTurn(record, continueWith(record, steers, outcome));
    endTurn(record, outcome);
    const { queued, queueHeld } = record.ledger.state();
    if (queued[0] && !queueHeld) void sendQueued(record, queued[0]);
  };

  /** Steers the turn ended without reading, when the run should go on for them: it wasn't stopped and didn't fail. */
  const unreadSteers = (record: ThreadRecord, outcome: TurnOutcome): readonly QueuedMessage[] | null => {
    const { steering } = record.ledger.state();
    return steering.length === 0 || record.stopped || outcome.status === "failed" ? null : steering;
  };

  /** Closes the turn that was cut short for the steers and makes them the prompt of the one that follows, the run unbroken. */
  const continueWith = (record: ThreadRecord, steers: readonly QueuedMessage[], outcome: TurnOutcome): ChatMessage => {
    settleTurn(record);
    record.compactions.settle("stopped", null);
    if (outcome.ended) closeSession(record);
    const selection = record.selections.get(steers.at(-1)!.id)!;
    for (const steer of steers) {
      record.selections.delete(steer.id);
      record.ledger.upsert(userItem(steer, true, now()));
    }
    record.ledger.setState({ steering: [] });
    return { text: steers.map((steer) => steer.text).filter(Boolean).join("\n\n"), attachments: steers.flatMap((steer) => steer.attachments), selection };
  };

  /** Nothing is left asking or mid-flight once a turn is over. */
  const settleTurn = (record: ThreadRecord) => {
    for (const requestId of record.asked.keys()) record.settle(requestId, null);
    for (const item of record.ledger.items()) {
      const settled = settleItem(item);
      if (settled) record.ledger.upsert(settled);
    }
  };

  const runSession = async (record: ThreadRecord, turn: TurnInput): Promise<TurnOutcome> => {
    try {
      const session = await openSession(record, turn.selection);
      return await (isCompactCommand(turn) ? compact(record, session, turn.selection) : session.run(turn));
    } catch (error) {
      return { status: "failed", error: messageOf(error), ended: true };
    }
  };

  const compact = (record: ThreadRecord, session: AgentSession, selection: TurnSelection): Promise<TurnOutcome> => {
    const unable = `${options.agentName(record.agent)} can't compact a conversation here. Start a new thread to continue with a fresh context.`;
    return session.compact?.(selection) ?? Promise.resolve({ status: "failed", error: unable });
  };

  /** Says how the turn ended, unless it was a compaction whose own line now says it. */
  const noteEnding = (record: ThreadRecord, outcome: TurnOutcome) => {
    const detail = outcome.status === "failed" ? (outcome.error ?? null) : record.skipped ? "Skipped to send a queued message" : null;
    const said = record.compactions.settle(COMPACTION_ENDINGS[outcome.status], detail);
    if (record.ledger.state().compacting && (said || outcome.status !== "failed")) return;
    if (outcome.status === "failed") record.ledger.upsert(notice(`notice-${randomUUID()}`, "failed", outcome.error ?? "The turn failed.", now()));
    if (outcome.status === "interrupted") record.ledger.upsert(notice(`notice-${randomUUID()}`, "interrupted", "Interrupted", now()));
  };

  const forgetIdleCompaction = (record: ThreadRecord) => {
    if (record.compactTimer) clearTimeout(record.compactTimer);
    record.compactTimer = null;
  };

  /** Compacts the thread for having sat idle, with what its last turn ran with. */
  const compactIdle = (record: ThreadRecord, selection: TurnSelection) => {
    const compaction: ChatMessage = { text: "/compact", attachments: [], selection };
    beginTurn(record, compaction, "idle");
    void runTurn(record, compaction);
  };

  /**
   * A long thread whose cache is about to run out is compacted while it can still be read cheaply,
   * so the next message doesn't pay for the whole context again.
   */
  const compactBeforeCacheExpires = (record: ThreadRecord) => {
    const { usage, cacheExpiresAt } = record.ledger.state();
    const wanted = options.settings().idleCompaction === "beforeCacheExpires" && record.session?.compact !== undefined;
    if (!wanted || cacheExpiresAt === null || (usage?.used ?? 0) < IDLE_COMPACTION_MIN_TOKENS) return;
    const wait = cacheExpiresAt - CACHE_LEAD_MS - now();
    if (wait <= 0) return;
    record.compactTimer = setTimeout(() => compactIfStillIdle(record), wait);
    record.compactTimer.unref();
  };

  const compactIfStillIdle = (record: ThreadRecord) => {
    record.compactTimer = null;
    const { status, queued } = record.ledger.state();
    const wanted = options.settings().idleCompaction === "beforeCacheExpires";
    if (wanted && status === "idle" && queued.length === 0 && record.selection) compactIdle(record, record.selection);
  };

  const endTurn = (record: ThreadRecord, outcome: TurnOutcome) => {
    settleTurn(record);
    noteEnding(record, outcome);
    const { queued, steering, queueHeld, compacting } = record.ledger.state();
    // What the agent never read goes back to wait, ahead of what was already waiting.
    const waiting = [...steering, ...queued];
    // A turn that failed would likely fail the queue too; it waits for the user instead, as it does when they stop.
    const held = waiting.length > 0 && (queueHeld || record.stopped || outcome.status === "failed");
    record.ledger.setState({ status: "idle", turnStartedAt: null, compacting: false, steering: [], queued: waiting, queueHeld: held });
    journal.ended(record.id);
    if (outcome.ended) closeSession(record);
    else restWhenIdle(record);
    if (outcome.status === "completed" && !compacting && waiting.length === 0) compactBeforeCacheExpires(record);
    options.threads.refresh(true);
  };

  const sendQueued = (record: ThreadRecord, queued: QueuedMessage): Promise<void> => {
    // The queue waits out a turn another app is running, as it would one running here.
    if (record.ledger.state().elsewhere) return Promise.resolve();
    const message = takeQueued(record, queued);
    if (!message) return Promise.resolve();
    beginTurn(record, message);
    return runTurn(record, message);
  };

  /** The queued message as one to send, no longer in the queue. */
  const takeQueued = (record: ThreadRecord, queued: QueuedMessage): ChatMessage | null => {
    const selection = record.selections.get(queued.id);
    removeQueued(record, queued.id);
    return selection ? { text: queued.text, attachments: queued.attachments, selection } : null;
  };

  const removeQueued = (record: ThreadRecord, messageId: string) => {
    record.selections.delete(messageId);
    const queued = record.ledger.state().queued.filter((message) => message.id !== messageId);
    record.ledger.setState({ queued, queueHeld: record.ledger.state().queueHeld && queued.length > 0 });
  };

  const release = (record: ThreadRecord) => {
    const next = record.ledger.state().queued[0];
    record.ledger.setState({ queueHeld: false });
    if (next) void sendQueued(record, next);
  };

  /** Puts a queued message first in line. */
  const moveToFront = (record: ThreadRecord, queued: QueuedMessage) => {
    record.ledger.setState({ queued: [queued, ...record.ledger.state().queued.filter((message) => message !== queued)] });
  };

  /** Stops the running compaction so the queued message runs instead of waiting it out. */
  const skipCompactionFor = (record: ThreadRecord, queued: QueuedMessage) => {
    moveToFront(record, queued);
    record.skipped = true;
    void record.session?.interrupt();
  };

  /** A command is a turn of its own and a compaction reads nothing mid-flight, so either way the message waits. */
  const followUpFor = (record: ThreadRecord, message: ChatMessage, asked: FollowUp): FollowUp => {
    return record.ledger.state().compacting || isSlashCommand(message) ? "queue" : asked;
  };

  /** The message as one that waits, its selection kept aside for when it goes. */
  const waiting = (record: ThreadRecord, message: ChatMessage): QueuedMessage => {
    const held = { id: randomUUID(), text: message.text, attachments: message.attachments.slice() };
    record.selections.set(held.id, message.selection);
    return held;
  };

  const enqueue = (record: ThreadRecord, message: ChatMessage) => {
    record.ledger.setState({ queued: [...record.ledger.state().queued, waiting(record, message)] });
  };

  /** Sends the message into the running turn, by the agent's own means or else by restarting the turn with it. */
  const steer = (record: ThreadRecord, message: ChatMessage) => {
    const steered = waiting(record, message);
    record.ledger.setState({ steering: [...record.ledger.state().steering, steered] });
    const sent = record.session?.steer?.(message, () => readSteer(record, steered.id)) ?? Promise.reject(new Error("This agent takes no messages mid-turn."));
    sent.catch(() => restartFor(record, steered.id));
  };

  /** The agent has the message now, so it joins the conversation where it was read. */
  const readSteer = (record: ThreadRecord, messageId: string) => {
    const { steering } = record.ledger.state();
    const read = steering.find((message) => message.id === messageId);
    if (!read) return;
    record.selections.delete(messageId);
    record.ledger.upsert(userItem(read, true, now()));
    record.ledger.setState({ steering: steering.filter((message) => message !== read) });
  };

  /** Stops the turn for a steer the agent couldn't take; the turn that follows carries it. */
  const restartFor = (record: ThreadRecord, messageId: string) => {
    const { status, steering } = record.ledger.state();
    if (status === "running" && steering.some((message) => message.id === messageId)) void record.session?.interrupt();
  };

  return {
    commands: (agentId, cwd) => commands.list(agentId, cwd),
    options(agentId) {
      let known = optionsByAgent.get(agentId);
      if (!known) {
        known = runtimeFor(agentId).then((runtime) => adapterFor(agentId).options(runtime));
        optionsByAgent.set(agentId, known);
        // A failure isn't an answer: the next ask tries again, for an agent signed in since.
        known.catch(() => optionsByAgent.delete(agentId));
      }
      return known;
    },
    async open(threadId) {
      return snapshot(await load(threadId));
    },
    async image(threadId, source) {
      const thread = records.get(threadId) ?? (await findThread(threadId));
      if (!thread) throw new Error("That thread is no longer in its agent's history.");
      return readImageFile(thread.cwd, source);
    },
    async start(thread) {
      if (isCompactCommand(thread)) throw new Error(NOTHING_TO_COMPACT);
      const record = newRecord(thread.agentId, thread.cwd, []);
      const session = await openSession(record, thread.selection);
      record.nativeId = session.nativeId;
      record.id = `${thread.agentId}:${session.nativeId}`;
      records.set(record.id, record);
      options.threads.track({ agent: thread.agentId, nativeId: session.nativeId, cwd: thread.cwd, title: titleFromPrompt(thread.text) ?? UNTITLED, at: now() });
      beginTurn(record, thread);
      void runTurn(record, thread);
      return { threadId: record.id };
    },
    async send(threadId, message, followUp, compactFirst = false) {
      const record = await load(threadId);
      const { status, queued, elsewhere } = record.ledger.state();
      if (elsewhere) throw new Error(RUNNING_ELSEWHERE);
      if (status === "running") return followUpFor(record, message, followUp) === "steer" ? steer(record, message) : enqueue(record, message);
      if (isCompactCommand(message) && record.ledger.items().length === 0) throw new Error(NOTHING_TO_COMPACT);
      // Behind a held queue the message waits its turn, and sending it lets the queue go on.
      if (queued.length > 0) return (enqueue(record, message), release(record));
      // The message waits behind the compaction, and goes out when that's done.
      if (compactFirst && record.ledger.items().length > 0) return (enqueue(record, message), compactIdle(record, message.selection));
      beginTurn(record, message);
      void runTurn(record, message);
    },
    async interrupt(threadId) {
      const record = records.get(threadId);
      if (!record || record.ledger.state().status !== "running") return;
      // Stopping means stop: what's waiting stays until the user says to go on.
      record.stopped = true;
      const { queued, steering } = record.ledger.state();
      if (queued.length + steering.length > 0) record.ledger.setState({ queueHeld: true });
      await record.session?.interrupt();
    },
    async sendNow(threadId, messageId) {
      const record = records.get(threadId);
      const queued = record?.ledger.state().queued.find((message) => message.id === messageId);
      if (!record || !queued) return;
      if (record.ledger.state().status === "idle") return void sendQueued(record, queued);
      if (record.ledger.state().compacting) return skipCompactionFor(record, queued);
      if (isSlashCommand(queued)) return moveToFront(record, queued);
      const message = takeQueued(record, queued);
      if (message) steer(record, message);
    },
    resume(threadId) {
      const record = records.get(threadId);
      if (record?.ledger.state().status === "idle") release(record);
    },
    respond(threadId, requestId, response) {
      records.get(threadId)?.settle(requestId, response);
    },
    unqueue(threadId, messageId) {
      const record = records.get(threadId);
      if (record) removeQueued(record, messageId);
    },
    runs: (threadId) => records.get(threadId)?.ledger.state().status === "running",
    follow(elsewhere) {
      for (const record of records.values()) followRecord(record, elsewhere.get(record.id) ?? null);
    },
    working: () => [...records.values()].some((record) => record.ledger.state().status === "running" || record.compactTimer !== null),
    dispose() {
      for (const record of records.values()) {
        forgetIdleCompaction(record);
        closeSession(record);
      }
    },
  };
}

const NOTHING_WAITING: Pick<ChatState, "queued" | "steering"> = { queued: IDLE_CHAT_STATE.queued, steering: IDLE_CHAT_STATE.steering };

const RUNNING_ELSEWHERE = "Another app is running this thread. You can send once its turn ends.";

const NOTHING_TO_COMPACT = "There's nothing to compact yet.";

/** How a compaction left running reads once its turn has ended. */
const COMPACTION_ENDINGS = { completed: "completed", interrupted: "stopped", failed: "failed" } as const;

/** What an item left mid-flight becomes once its turn is over; null for one already settled. */
function settleItem(item: ChatItem): ChatItem | null {
  if ((item.kind === "assistant" || item.kind === "reasoning") && item.streaming) return { ...item, streaming: false };
  if (item.kind === "tool" && item.status === "running") return { ...item, status: "failed" };
  return null;
}

function userItem(message: Pick<ChatMessage, "text" | "attachments">, steer: boolean, createdAt: number): ChatItem {
  return { kind: "user", id: `user-${randomUUID()}`, createdAt, text: message.text, attachments: [...message.attachments], steer };
}

function notice(id: string, ends: "interrupted" | "failed" | null, text: string, createdAt: number): ChatItem {
  return { kind: "notice", id, createdAt, level: ends === "interrupted" ? "info" : "error", ends, text };
}

/** A thread that can't be read still opens, saying why. */
function unreadable(nativeId: string): (error: unknown) => StoredConversation {
  return (error) => ({ items: [notice(`history-${nativeId}`, null, `Couldn't read this thread's history: ${messageOf(error)}`, 0)], usage: null, cacheExpiresAt: null });
}

function sameItem(item: ChatItem, known: ChatItem | undefined): boolean {
  return known !== undefined && JSON.stringify(item) === JSON.stringify(known);
}

function sameUsage(a: ChatState["usage"], b: ChatState["usage"]): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
