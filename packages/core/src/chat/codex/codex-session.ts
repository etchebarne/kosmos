import type { AccessMode } from "@kosmos/contracts";
import type { AgentSession, OpenRequest, TurnInput, TurnOutcome } from "../agent-session.ts";
import { promptParts } from "../attachment-prompt.ts";
import { turnPolicies } from "./codex-access.ts";
import { type CodexAppServer, connectCodexAppServer, type RequestId } from "./codex-app-server.ts";
import { APPROVED, type CodexAsk, codexAsk, requestKey } from "./codex-asks.ts";
import { createCodexTranscript } from "./codex-transcript.ts";
import { optional, record, text, type Wire } from "./codex-wire.ts";

/** How long a stopped turn gets to say it stopped before its process is ended for it. */
const INTERRUPT_TIMEOUT_MS = 10_000;

interface RunningTurn {
  readonly resolve: (outcome: TurnOutcome) => void;
  /** Unknown until Codex acknowledges the turn or announces it, whichever comes first. */
  id: string | null;
  /** The last error Codex reported and won't retry. */
  error: string | null;
  /** Its own prompt has been announced; any user message after that is a steer being read. */
  prompted: boolean;
  /** Steers Codex was given and hasn't read yet, oldest first. */
  readonly steers: (() => void)[];
  interrupting: boolean;
  interruptTimer: ReturnType<typeof setTimeout> | null;
}

/**
 * One `codex app-server` process holding one thread. A turn is started with a request and lives
 * in notifications from then on, until `turn/completed` says how it ended.
 */
export async function openCodexSession(request: OpenRequest): Promise<AgentSession> {
  const { sink, cwd } = request;
  const transcript = createCodexTranscript(sink, Date.now);
  let threadId = "";
  let access: AccessMode = request.selection.access;
  let turn: RunningTurn | null = null;
  let ended = false;

  const endTurn = (outcome: TurnOutcome) => {
    const running = turn;
    turn = null;
    if (running?.interruptTimer) clearTimeout(running.interruptTimer);
    running?.resolve(outcome);
  };

  const sendInterrupt = (turnId: string) => server.request("turn/interrupt", { threadId, turnId }).catch(() => undefined);

  const nameTurn = (running: RunningTurn, id: string) => {
    if (running.id || !id) return;
    running.id = id;
    // Stopped before it had an id to stop by.
    if (running.interrupting) void sendInterrupt(id);
  };

  const startedTurn = (started: Wire) => {
    if (turn) nameTurn(turn, text(started["id"]));
  };

  /** Codex announces each user message as it takes it up: the turn's prompt, then its steers in order. */
  const userMessageStarted = () => {
    if (!turn) return;
    if (turn.prompted) turn.steers.shift()?.();
    turn.prompted = true;
  };

  const reportError = (params: Wire) => {
    if (turn && params["willRetry"] !== true) turn.error = errorText(record(params["error"]));
  };

  const completeTurn = (completed: Wire) => {
    const id = text(completed["id"]);
    if (!turn || (turn.id && id && id !== turn.id)) return;
    endTurn(turnOutcome(completed, turn.error));
  };

  const notification = (method: string, raw: unknown) => {
    const params = record(raw);
    // A subagent's thread reports on the same connection; only this thread is the conversation.
    if (typeof params["threadId"] === "string" && params["threadId"] !== threadId) return;
    if (method === "turn/started") startedTurn(record(params["turn"]));
    else if (method === "turn/completed") completeTurn(record(params["turn"]));
    else if (method === "error") reportError(params);
    else if (method === "serverRequest/resolved") sink.withdraw(requestKey(params["requestId"] as RequestId));
    else {
      if (method === "item/started" && record(params["item"])["type"] === "userMessage") userMessageStarted();
      transcript.handle(method, params);
    }
  };

  const settleAsk = async (ask: CodexAsk): Promise<unknown> => {
    if (!ask.request) return ask.answer(null);
    // Full access has already said yes to whatever Codex still thinks to ask about.
    if (access === "full" && ask.request.kind === "approval") return ask.answer(APPROVED);
    return ask.answer(await sink.ask(ask.request));
  };

  const exit = (reason: string) => {
    ended = true;
    endTurn(turn?.interrupting ? { status: "interrupted", ended: true } : { status: "failed", error: reason, ended: true });
  };

  const server = await connectCodexAppServer(request.runtime, cwd, {
    notification,
    request: (method, params, id) => {
      const ask = codexAsk(method, record(params), id);
      return ask && settleAsk(ask);
    },
    exit,
  });
  threadId = await openThread(server, request).catch((error: unknown) => {
    server.close();
    throw error;
  });

  /** Runs a turn that `start` asks Codex for, to the end Codex reports; `start` answers with the turn's id where it's known that early. */
  const runTurn = (start: () => Promise<string>): Promise<TurnOutcome> => {
    if (ended) return Promise.resolve({ status: "failed", error: "The session has ended.", ended: true });
    return new Promise((resolve) => {
      const running: RunningTurn = { resolve, id: null, error: null, prompted: false, steers: [], interrupting: false, interruptTimer: null };
      turn = running;
      start().then(
        (id) => nameTurn(running, id),
        (error: unknown) => turn === running && endTurn({ status: "failed", error: error instanceof Error ? error.message : String(error), ended }),
      );
    });
  };

  const startTurn = async (input: TurnInput): Promise<string> => {
    const started = await server.request("turn/start", { threadId, cwd, input: await userInput(input), summary: "auto", ...turnSettings(input) });
    return text(record(record(started)["turn"])["id"]);
  };

  /** A compaction is a turn Codex names only when it announces it. */
  const startCompaction = async (): Promise<string> => {
    await server.request("thread/compact/start", { threadId });
    return "";
  };

  return {
    nativeId: threadId,
    run(input) {
      access = input.selection.access;
      return runTurn(() => startTurn(input));
    },
    compact: () => runTurn(startCompaction),
    async steer(input, read) {
      const running = turn;
      if (!running?.id || running.interrupting) throw new Error("This turn takes no steers.");
      const steer = await userInput(input);
      // Listed before it's sent: Codex can read it before saying it took it.
      running.steers.push(read);
      await server.request("turn/steer", { threadId, expectedTurnId: running.id, input: steer }).catch((error: unknown) => {
        running.steers.splice(running.steers.indexOf(read), 1);
        throw error;
      });
    },
    async interrupt() {
      if (!turn || turn.interrupting) return;
      turn.interrupting = true;
      turn.interruptTimer = setTimeout(() => server.close(), INTERRUPT_TIMEOUT_MS);
      turn.interruptTimer.unref();
      if (turn.id) await sendInterrupt(turn.id);
    },
    close() {
      ended = true;
      server.close();
    },
  };
}

/** Begins the thread, or loads the one to continue without its past turns. Answers with its id. */
async function openThread(server: CodexAppServer, request: OpenRequest): Promise<string> {
  const settings = { cwd: request.cwd, ...(request.selection.model ? { model: request.selection.model } : {}) };
  const opened = request.resume
    ? await server.request("thread/resume", { threadId: request.resume, excludeTurns: true, ...settings })
    : await server.request("thread/start", settings);
  const id = text(record(record(opened)["thread"])["id"]);
  if (!id) throw new Error("Codex didn't name the thread.");
  return id;
}

/** A message as Codex takes one, to start a turn or to steer it. */
async function userInput(input: TurnInput) {
  const { text: prompt, images } = await promptParts(input.text, input.attachments, true);
  return [{ type: "text", text: prompt, text_elements: [] }, ...images.map((image) => ({ type: "image", url: `data:${image.mediaType};base64,${image.data}` }))];
}

/** Codex takes the model, effort and access on every turn, so a change needs nothing but the next turn. */
function turnSettings(input: TurnInput) {
  const { model, effort, access } = input.selection;
  return { ...(model ? { model } : {}), ...(effort ? { effort } : {}), ...turnPolicies(access) };
}

/** How the turn `turn/completed` closes ended; `reported` is the error Codex gave while it ran. */
export function turnOutcome(turn: Wire, reported: string | null): TurnOutcome {
  if (turn["status"] === "interrupted") return { status: "interrupted" };
  if (turn["status"] !== "failed") return { status: "completed" };
  return { status: "failed", error: errorText(record(turn["error"])) ?? reported ?? "Codex stopped the turn early." };
}

function errorText(error: Wire): string | null {
  const message = optional(error["message"]);
  const details = optional(error["additionalDetails"]);
  return message && details ? `${message}\n${details}` : message;
}
