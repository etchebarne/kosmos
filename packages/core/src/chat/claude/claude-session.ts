import { randomUUID } from "node:crypto";
import { type CanUseTool, type Options, type PermissionMode, type PermissionResult, type Query, query, type SDKUserMessage } from "@anthropic-ai/claude-agent-sdk";
import type { AccessMode, ApprovalOption, ChatRequest, Question, TurnSelection } from "@kosmos/contracts";
import type { AgentSession, OpenRequest, SessionSink, TurnInput, TurnOutcome } from "../agent-session.ts";
import { promptParts } from "../attachment-prompt.ts";
import { claudeEnvironment } from "./claude-environment.ts";
import { describeClaudeTool } from "./claude-tools.ts";
import { claudeCommands, type ClaudeMessage, createClaudeTranscript, SYNTHETIC_MODEL } from "./claude-transcript.ts";

/** How long a stopped turn gets to say it stopped before its process is ended for it. */
const INTERRUPT_TIMEOUT_MS = 10_000;

const PERMISSION_MODES: Readonly<Record<AccessMode, PermissionMode>> = {
  supervised: "default",
  acceptEdits: "acceptEdits",
  auto: "auto",
  full: "bypassPermissions",
};

const EFFORTS = ["low", "medium", "high", "xhigh", "max"] as const;
type Effort = (typeof EFFORTS)[number];

const ALLOW: ApprovalOption = { id: "allow", label: "Allow", intent: "allow" };
const ALLOW_ALWAYS: ApprovalOption = { id: "always", label: "Always allow this session", intent: "allowAlways" };
const DENY: ApprovalOption = { id: "deny", label: "Deny", intent: "deny" };

/** A message put into the running turn that Claude Code hasn't taken up yet. */
interface UnreadSteer {
  readonly uuid: string;
  readonly read: () => void;
}

/**
 * One Claude Code process kept open across turns through the Agent SDK. Prompts go in on a queue;
 * everything it says comes back on one stream, where each `result` ends a turn. A message pushed
 * while a turn runs is a steer: Claude Code folds it in between steps, or answers it as a turn of
 * its own right after, and either way echoes its uuid when it does.
 */
export async function openClaudeSession(request: OpenRequest): Promise<AgentSession> {
  const nativeId = request.resume ?? randomUUID();
  const prompts = createPromptQueue();
  const transcript = createClaudeTranscript(request.sink, Date.now);
  let applied = request.selection;
  let turn: ((outcome: TurnOutcome) => void) | null = null;
  let steers: UnreadSteer[] = [];
  /** The running turn took a steer, so a reply cut short is the steer landing and not the turn's end. */
  let steered = false;
  /** How the turn ended while a steer was still unread; it stands if Claude Code drops that steer. */
  let held: TurnOutcome | null = null;
  /** Seen to echo prompt uuids. Without that a steer could never be told read, so none is sent. */
  let echoes = false;
  let interrupting = false;
  /** The running turn is a compaction. */
  let compacting = false;
  let interruptTimer: ReturnType<typeof setTimeout> | null = null;
  let ended = false;
  let stderr = "";

  const claude = query({
    prompt: prompts.stream,
    options: {
      ...launchOptions(request, nativeId),
      canUseTool: createPermissionCallback(request.sink),
      stderr: (data) => {
        stderr = (stderr + data).slice(-2_000);
      },
    },
  });

  // Skills and commands can differ by folder, so a session's own list is the one to offer there.
  void claude.supportedCommands().then((commands) => request.sink.commands(claudeCommands(commands)), () => undefined);

  const endTurn = (outcome: TurnOutcome) => {
    const resolve = turn;
    turn = null;
    interrupting = false;
    compacting = false;
    if (interruptTimer) clearTimeout(interruptTimer);
    interruptTimer = null;
    // Left alone, Claude Code would answer an unread steer as a turn nobody is running.
    const abandoned = steers.length > 0 && !ended;
    if (abandoned) close();
    steers = [];
    steered = false;
    held = null;
    resolve?.(abandoned ? { ...outcome, ended: true } : outcome);
  };

  const close = () => {
    ended = true;
    prompts.end();
    claude.close();
  };

  const acknowledge = (message: ClaudeMessage) => {
    const read = startedPrompts(message);
    echoes ||= read.length > 0;
    for (const steer of steers.filter((candidate) => read.includes(candidate.uuid))) {
      // Its answer's result is the one that ends the turn now.
      held = null;
      steer.read();
    }
    steers = steers.filter((steer) => !read.includes(steer.uuid) && steer.uuid !== droppedPrompt(message));
    if (steers.length === 0 && held) endTurn(held);
  };

  const settle = (result: ClaudeMessage) => {
    const outcome = turnOutcome(result, interrupting);
    if (!interrupting && steered && isSteerCut(result)) return;
    if (outcome.status === "completed" && steers.length > 0) held = outcome;
    else endTurn(outcome);
  };

  const end = (error: string) => {
    ended = true;
    endTurn(interrupting ? { status: "interrupted", ended: true } : { status: "failed", error, ended: true });
  };

  void (async () => {
    try {
      for await (const message of claude) {
        const frame = message as unknown as ClaudeMessage;
        acknowledge(frame);
        // Stopped mid-compaction, Claude Code calls it a failure and says so in a reply; it was only stopped.
        if (!(compacting && interrupting && tellsOfFailedCompaction(frame))) transcript.handle(frame);
        if (message.type === "result") settle(frame);
      }
      end(lastLine(stderr) || "Claude Code exited.");
    } catch (error) {
      end(lastLine(stderr) || (error instanceof Error ? error.message : String(error)));
    }
  })();

  const run = async (input: TurnInput): Promise<TurnOutcome> => {
    if (ended) return { status: "failed", error: "The session has ended.", ended: true };
    try {
      await applySelection(claude, applied, input.selection);
      applied = input.selection;
      prompts.push(await userMessage(input));
    } catch (error) {
      return { status: "failed", error: error instanceof Error ? error.message : String(error), ended };
    }
    return new Promise((resolve) => {
      turn = resolve;
    });
  };

  return {
    nativeId,
    run,
    // Claude Code compacts on its own command, and says how it goes in status messages on the way.
    compact(selection) {
      compacting = true;
      return run({ text: "/compact", attachments: [], selection });
    },
    async steer(input, read) {
      const running = turn;
      if (!running || interrupting || !echoes) throw new Error("This turn takes no steers.");
      const uuid = randomUUID();
      const message: SDKUserMessage = { ...(await userMessage(input)), uuid, priority: "next" };
      // The turn can end while the attachments are read.
      if (turn !== running || interrupting) throw new Error("The turn ended first.");
      steers.push({ uuid, read });
      steered = true;
      prompts.push(message);
    },
    async interrupt() {
      if (!turn || interrupting) return;
      interrupting = true;
      // Ends the process if the turn never reports back; the turn ending clears it.
      interruptTimer = setTimeout(() => claude.close(), INTERRUPT_TIMEOUT_MS);
      interruptTimer.unref();
      await claude.interrupt().catch(() => undefined);
    },
    close,
  };
}

function tellsOfFailedCompaction(message: ClaudeMessage): boolean {
  if (message["type"] === "system") return message["compact_result"] === "failed";
  return message["type"] === "assistant" && (message["message"] as ClaudeMessage | undefined)?.["model"] === SYNTHETIC_MODEL;
}

/** The prompts this message says Claude Code has begun answering, by the uuids they were sent with. */
function startedPrompts(message: ClaudeMessage): string[] {
  if (message["type"] === "command_lifecycle") return message["state"] === "started" && typeof message["command_uuid"] === "string" ? [message["command_uuid"]] : [];
  const many = message["user_message_uuids"];
  if (Array.isArray(many)) return many.filter((uuid) => typeof uuid === "string");
  return typeof message["user_message_uuid"] === "string" ? [message["user_message_uuid"]] : [];
}

const DROPPED_STATES = ["cancelled", "discarded", "refused"];

/** The prompt this message says Claude Code let go of without answering. */
function droppedPrompt(message: ClaudeMessage): string | null {
  const dropped = message["type"] === "command_lifecycle" && DROPPED_STATES.includes(String(message["state"]));
  return dropped && typeof message["command_uuid"] === "string" ? message["command_uuid"] : null;
}

/** A steer landing mid-reply ends that reply with a result of its own; the turn goes on after it. */
function isSteerCut(result: ClaudeMessage): boolean {
  return result["terminal_reason"] === "aborted_streaming" || result["terminal_reason"] === "aborted_tools";
}

function launchOptions(request: OpenRequest, nativeId: string): Options {
  const { model, effort, access } = request.selection;
  const { autoCompactAt } = request;
  return {
    pathToClaudeCodeExecutable: request.runtime.executable,
    cwd: request.cwd,
    env: claudeEnvironment(request.runtime.env),
    systemPrompt: { type: "preset", preset: "claude_code" },
    includePartialMessages: true,
    permissionMode: PERMISSION_MODES[access],
    // Lets a session started in another mode move to full access later.
    allowDangerouslySkipPermissions: true,
    thinking: { type: "adaptive", display: "summarized" },
    settings: { showThinkingSummaries: true, ...(autoCompactAt ? { autoCompactWindow: autoCompactAt } : {}) },
    ...(model ? { model } : {}),
    ...(isEffort(effort) ? { effort } : {}),
    ...(request.resume ? { resume: nativeId } : { sessionId: nativeId }),
  };
}

/** Moves the running process to the turn's model, effort and access where they changed. */
async function applySelection(claude: Query, from: TurnSelection, to: TurnSelection): Promise<void> {
  if (to.model !== from.model) await claude.setModel(to.model ?? undefined);
  if (to.effort !== from.effort) await claude.applyFlagSettings({ effortLevel: isEffort(to.effort) ? to.effort : null });
  if (to.access !== from.access) await claude.setPermissionMode(PERMISSION_MODES[to.access]);
}

function isEffort(effort: string | null): effort is Effort {
  return EFFORTS.includes(effort as Effort);
}

async function userMessage(input: TurnInput): Promise<SDKUserMessage> {
  const { text, images } = await promptParts(input.text, input.attachments, true);
  const imageBlocks = images.map((image) => ({ type: "image" as const, source: { type: "base64" as const, media_type: image.mediaType as "image/png", data: image.data } }));
  const content = imageBlocks.length === 0 ? text : [...imageBlocks, { type: "text" as const, text }];
  return { type: "user", message: { role: "user", content }, parent_tool_use_id: null, uuid: randomUUID() };
}

/** How the turn a `result` closes ended. A success can still carry an API error. */
export function turnOutcome(result: ClaudeMessage, interrupting: boolean): TurnOutcome {
  if (interrupting || String(result["terminal_reason"]).startsWith("aborted_")) return { status: "interrupted" };
  if (result["subtype"] === "success" && result["is_error"] !== true) return { status: "completed" };
  const errors = Array.isArray(result["errors"]) ? result["errors"].filter((error) => typeof error === "string") : [];
  const error = typeof result["result"] === "string" && result["result"] ? result["result"] : errors.join("\n");
  return { status: "failed", error: error || "Claude Code stopped the turn early." };
}

/**
 * Claude Code asks here whenever its permission mode doesn't settle a tool call by itself, and
 * for its own question tool, whose answers go back as the tool's input.
 */
function createPermissionCallback(sink: SessionSink): CanUseTool {
  return async (toolName, input, options) => {
    const request = toolName === "AskUserQuestion" ? questionRequest(options.toolUseID, input) : approvalRequest(toolName, input, options);
    options.signal.addEventListener("abort", () => sink.withdraw(request.id), { once: true });
    const response = await sink.ask(request);
    if (request.kind === "question" && response?.kind === "question") return { behavior: "allow", updatedInput: { ...input, answers: answersByQuestion(request, response.answers) }, toolUseID: options.toolUseID };
    return permissionResult(response?.kind === "approval" ? response.optionId : null, toolName, input, options);
  };
}

type PermissionOptions = Parameters<CanUseTool>[2];

function approvalRequest(toolName: string, input: Record<string, unknown>, options: PermissionOptions): ChatRequest & { kind: "approval" } {
  const { title } = describeClaudeTool(toolName, input);
  return {
    kind: "approval",
    id: options.toolUseID,
    itemId: options.toolUseID,
    title: options.title ?? `Allow ${options.displayName ?? toolName}?`,
    detail: title || options.description || options.decisionReason || null,
    options: options.suppressAlwaysAllowRule ? [ALLOW, DENY] : [ALLOW, ALLOW_ALWAYS, DENY],
  };
}

function permissionResult(optionId: string | null, toolName: string, input: Record<string, unknown>, options: PermissionOptions): PermissionResult {
  const toolUseID = options.toolUseID;
  if (optionId === ALLOW.id) return { behavior: "allow", updatedInput: input, toolUseID, decisionClassification: "user_temporary" };
  if (optionId === ALLOW_ALWAYS.id) {
    const suggested = options.suggestions?.map((suggestion) => ({ ...suggestion, destination: "session" as const }));
    const updatedPermissions = suggested?.length ? suggested : [{ type: "addRules" as const, rules: [{ toolName }], behavior: "allow" as const, destination: "session" as const }];
    return { behavior: "allow", updatedInput: input, toolUseID, decisionClassification: "user_permanent", updatedPermissions };
  }
  if (optionId === DENY.id) return { behavior: "deny", message: "User declined tool execution.", toolUseID, decisionClassification: "user_reject" };
  return { behavior: "deny", message: "User cancelled tool execution.", toolUseID, interrupt: true };
}

function questionRequest(toolUseID: string, input: Record<string, unknown>): ChatRequest & { kind: "question" } {
  const asked = Array.isArray(input["questions"]) ? (input["questions"] as Record<string, unknown>[]) : [];
  return { kind: "question", id: toolUseID, questions: asked.map(question) };
}

function question(asked: Record<string, unknown>, index: number): Question {
  const options = Array.isArray(asked["options"]) ? (asked["options"] as Record<string, unknown>[]) : [];
  return {
    id: String(index),
    header: typeof asked["header"] === "string" ? asked["header"] : null,
    question: String(asked["question"] ?? ""),
    options: options.map((option) => ({ label: String(option["label"] ?? ""), description: typeof option["description"] === "string" ? option["description"] : null })),
    multiSelect: asked["multiSelect"] === true,
  };
}

/** Claude Code reads answers keyed by the question's own text, several choices joined into one. */
function answersByQuestion(request: ChatRequest & { kind: "question" }, answers: Readonly<Record<string, string[]>>): Record<string, string> {
  return Object.fromEntries(request.questions.map((asked) => [asked.question, (answers[asked.id] ?? []).join(", ")]));
}

interface PromptQueue {
  readonly stream: AsyncIterable<SDKUserMessage>;
  push(message: SDKUserMessage): void;
  end(): void;
}

/** The session's input: an async stream that waits for the next prompt until it's ended. */
function createPromptQueue(): PromptQueue {
  const waiting: SDKUserMessage[] = [];
  let wake: (() => void) | null = null;
  let ended = false;
  const next = async (): Promise<IteratorResult<SDKUserMessage>> => {
    while (waiting.length === 0 && !ended) await new Promise<void>((resolve) => (wake = resolve));
    const message = waiting.shift();
    return message ? { value: message, done: false } : { value: undefined, done: true };
  };
  const signal = () => {
    wake?.();
    wake = null;
  };
  return {
    stream: { [Symbol.asyncIterator]: () => ({ next }) },
    push(message) {
      waiting.push(message);
      signal();
    },
    end() {
      ended = true;
      signal();
    },
  };
}

function lastLine(text: string): string {
  return text.trim().split("\n").at(-1)?.trim() ?? "";
}
