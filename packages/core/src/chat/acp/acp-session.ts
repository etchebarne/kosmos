import { randomUUID } from "node:crypto";
import type { SlashCommand, TurnSelection } from "@kosmos/contracts";
import type { AgentSession, OpenRequest, TurnInput, TurnOutcome } from "../agent-session.ts";
import { promptParts } from "../attachment-prompt.ts";
import { type AcpSettingKind, offers, readConfig, settingCall, withConfigOptions, withCurrent } from "./acp-config.ts";
import { AcpError, METHOD_NOT_FOUND } from "./acp-connection.ts";
import { failureMessage } from "./acp-failure.ts";
import type { AcpFlavor } from "./acp-flavor.ts";
import { type AcpLinkPeer, openAcpLink } from "./acp-link.ts";
import { type Json, list, optional, record, text } from "./acp-message.ts";
import { approvalRequest, isDenial, permissionOutcome, selectedOutcome, settledOption } from "./acp-permissions.ts";
import { createAcpTranscript } from "./acp-transcript.ts";

/** How long a cancelled turn gets to say it stopped before its process is ended for it. */
const INTERRUPT_TIMEOUT_MS = 10_000;

/** How long a session just opened gets to say what commands it has before it counts as having none. */
const COMMANDS_TIMEOUT_MS = 3_000;

const STOP_FAILURES: Readonly<Record<string, string>> = {
  max_tokens: "The model ran out of output tokens before it finished.",
  max_turn_requests: "The agent reached its limit of model requests for one turn.",
  refusal: "The model refused to continue.",
};

/**
 * One agent process holding one ACP session, kept open across turns. A turn is a `session/prompt`
 * request: everything the agent does arrives as updates while it's pending, and its answer ends the turn.
 */
export async function openAcpSession(flavor: AcpFlavor, request: OpenRequest): Promise<AgentSession> {
  const { sink } = request;
  const scope = randomUUID().slice(0, 8);
  const transcript = createAcpTranscript(sink, { scope, stored: false, now: Date.now });
  /** Approvals waiting on the user. */
  const asking = new Set<string>();
  let config = readConfig({});
  let access = request.selection.access;
  let asked = 0;
  let running = false;
  let interrupting = false;
  let ended = false;
  let killTimer: ReturnType<typeof setTimeout> | null = null;
  let offered: readonly SlashCommand[] = [];
  const commandsKnown = Promise.withResolvers<void>();

  const offer = (commands: readonly SlashCommand[]) => {
    offered = commands;
    sink.commands(commands);
    commandsKnown.resolve();
  };

  /** Agents list their commands just after a session opens, so one asked for at once waits a moment for the list. */
  const hasCommand = async (name: string): Promise<boolean> => {
    await Promise.race([commandsKnown.promise, new Promise((resolve) => setTimeout(resolve, COMMANDS_TIMEOUT_MS).unref())]);
    return offered.some((command) => command.name === name);
  };

  const permission = async (params: Json): Promise<Json> => {
    const call = record(params["toolCall"]);
    const itemId = optional(call["toolCallId"]) === null ? null : transcript.toolCall(call);
    const settled = settledOption(access, params);
    if (settled !== null) return selectedOutcome(settled);
    const item = itemId === null ? undefined : sink.item(itemId);
    const approval = approvalRequest(`approval:${scope}:${++asked}`, itemId, item?.kind === "tool" ? item.title || null : null, params);
    // Outside a turn nobody is there to answer, and nothing would ever take the question back.
    if (!running || interrupting) return permissionOutcome(approval, null);
    asking.add(approval.id);
    const response = await sink.ask(approval);
    asking.delete(approval.id);
    if (isDenial(approval, response)) transcript.declined(text(call["toolCallId"]));
    return permissionOutcome(approval, response);
  };

  const peer: AcpLinkPeer = {
    updated(update) {
      if (update["sessionUpdate"] === "config_option_update") config = withConfigOptions(config, update["configOptions"]);
      else if (update["sessionUpdate"] === "current_mode_update") config = withCurrent(config, "mode", text(update["currentModeId"]));
      else if (update["sessionUpdate"] === "available_commands_update") offer(acpCommands(update["availableCommands"]));
      else transcript.handle(update);
    },
    // The chat already has the stored conversation, from `history`.
    replayed: () => undefined,
    requested: (method, params) => (method === "session/request_permission" ? permission(params) : Promise.reject(new AcpError(`Kosmos doesn't offer ${method}.`, METHOD_NOT_FOUND))),
  };

  const sessionMeta = () => JSON.stringify(flavor.sessionMeta?.(access) ?? null);
  const connect = (resume: string | null) => openAcpLink({ flavor, runtime: request.runtime, cwd: request.cwd, resume, access }, peer);

  let link = await connect(request.resume);
  let linkedMeta = sessionMeta();
  const nativeId = link.sessionId;
  config = link.config;

  /** Loads the session again when the turn's access mode needs fields the loaded one wasn't given. */
  const relink = async () => {
    if (sessionMeta() === linkedMeta) return;
    link.connection.close();
    link = await connect(nativeId);
    linkedMeta = sessionMeta();
    config = link.config;
  };

  const set = async (kind: AcpSettingKind, value: string | null) => {
    const call = settingCall(nativeId, kind, config[kind], value);
    if (!call || value === null) return;
    const result = await link.connection.request(call.method, call.params);
    config = withCurrent(withConfigOptions(config, result["configOptions"]), kind, value);
  };

  /** Moves the session to the turn's model, effort and access where they differ from what it has. */
  const applySelection = async (selection: TurnSelection) => {
    await set("model", selection.model);
    // A model's reasoning levels are only known once it is the session's model.
    if (offers(config.effort, selection.effort)) await set("effort", selection.effort);
    const mode = flavor.modes?.[selection.access] ?? null;
    // An agent may refuse a mode (Gemini, a loose one in a folder it doesn't trust). Permission
    // requests are answered by the access mode either way, so the turn goes on without it.
    if (offers(config.mode, mode)) await set("mode", mode).catch(() => undefined);
  };

  const prompt = async (input: TurnInput): Promise<TurnOutcome> => {
    await relink();
    await applySelection(input.selection);
    const blocks = await promptBlocks(input, link.images);
    if (interrupting) return { status: "interrupted" };
    const result = await link.connection.request("session/prompt", { sessionId: nativeId, prompt: blocks });
    const used = record(result["_meta"])["totalTokens"];
    // Grok reports the context's size with the turn's answer instead of as updates.
    if (typeof used === "number") sink.usage({ used, max: null });
    return turnOutcome(text(result["stopReason"]), interrupting);
  };

  const endTurn = () => {
    if (killTimer) clearTimeout(killTimer);
    killTimer = null;
    transcript.endTurn();
    running = false;
    interrupting = false;
  };

  const run = async (input: TurnInput): Promise<TurnOutcome> => {
    if (ended) return { status: "failed", error: "The session has ended.", ended: true };
    running = true;
    access = input.selection.access;
    try {
      return await prompt(input);
    } catch (error) {
      ended ||= !link.connection.alive();
      return interrupting ? { status: "interrupted", ended } : { status: "failed", error: failureMessage(error, flavor.name), ended };
    } finally {
      endTurn();
    }
  };

  return {
    nativeId,
    run,
    // Compacting is the agent's own command where it has one; how it went is all the turn's end says.
    async compact(selection) {
      if (await hasCommand("compact")) return run({ text: "/compact", attachments: [], selection });
      return { status: "failed", error: `${flavor.name} has no command for compacting a conversation. Start a new thread to continue with a fresh context.` };
    },
    async interrupt() {
      if (!running || interrupting) return;
      interrupting = true;
      for (const requestId of asking) sink.withdraw(requestId);
      link.connection.notify("session/cancel", { sessionId: nativeId });
      // The pending prompt answers `cancelled`; an agent that never does is ended instead.
      killTimer = setTimeout(() => link.connection.close(), INTERRUPT_TIMEOUT_MS);
      killTimer.unref();
    },
    close() {
      ended = true;
      link.connection.close();
    },
  };
}

/** The commands an `available_commands_update` lists. */
export function acpCommands(available: unknown): SlashCommand[] {
  return list(available).map((command) => ({ name: text(command["name"]).replace(/^\//, ""), description: text(command["description"]), argumentHint: text(record(command["input"])["hint"]) }));
}

async function promptBlocks(input: TurnInput, inlineImages: boolean): Promise<Json[]> {
  const parts = await promptParts(input.text, input.attachments, inlineImages);
  return [{ type: "text", text: parts.text }, ...parts.images.map((image) => ({ type: "image", data: image.data, mimeType: image.mediaType }))];
}

/** How a turn ended, from the reason its prompt stopped for. */
export function turnOutcome(stopReason: string, interrupting: boolean): TurnOutcome {
  if (interrupting || stopReason === "cancelled") return { status: "interrupted" };
  if (stopReason === "end_turn") return { status: "completed" };
  return { status: "failed", error: STOP_FAILURES[stopReason] ?? `The turn stopped early (${stopReason || "no reason given"}).` };
}
