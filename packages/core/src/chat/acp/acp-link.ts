import type { AccessMode } from "@kosmos/contracts";
import type { AgentRuntime } from "../../agents/agent-service.ts";
import { type AcpConfig, type AcpCall, readConfig } from "./acp-config.ts";
import { type AcpConnection, AcpError, type AcpPeer, openAcpConnection } from "./acp-connection.ts";
import { failureMessage } from "./acp-failure.ts";
import type { AcpFlavor } from "./acp-flavor.ts";
import { type Json, record, text } from "./acp-message.ts";

/** How long an agent gets to start, and to create or load a session, before it counts as stuck. */
const SETUP_TIMEOUT_MS = 120_000;

// No file system or terminal capabilities: the agent then works with its own tools.
const INITIALIZE: Json = { protocolVersion: 1, clientCapabilities: {}, clientInfo: { name: "kosmos", version: "0.0.0" } };

export interface AcpLinkPeer {
  /** A session update from the conversation as it happens. */
  updated(update: Json): void;
  /** One from the stored conversation, which an agent plays back while it loads a session. */
  replayed(update: Json): void;
  requested(method: string, params: Json): Promise<unknown>;
}

export interface AcpLinkRequest {
  readonly flavor: AcpFlavor;
  readonly runtime: AgentRuntime;
  readonly cwd: string;
  /** The session to load, or null to create one. */
  readonly resume: string | null;
  readonly access: AccessMode;
  /** The stored conversation is what's wanted, so only a way of loading that plays it back will do. */
  readonly replay?: boolean;
}

/** A running agent with one session ready on it. */
export interface AcpLink {
  readonly connection: AcpConnection;
  readonly sessionId: string;
  /** What `initialize` answered. */
  readonly agent: Json;
  readonly config: AcpConfig;
  /** Whether prompts may carry pictures. */
  readonly images: boolean;
}

/** Starts the agent and creates or loads a session on it. Closes the agent again if that fails. */
export async function openAcpLink(request: AcpLinkRequest, peer: AcpLinkPeer): Promise<AcpLink> {
  const { flavor, runtime } = request;
  let loading = true;
  const connection = startAgent(flavor, runtime, request.cwd, {
    notified(method, params) {
      if (method !== "session/update") return;
      const update = record(params["update"]);
      // What the session offers is about the session, whenever it's said; the rest said while loading is its past.
      if (update["sessionUpdate"] === "available_commands_update") peer.updated(update);
      // Grok also marks what it plays back, should any of it arrive after the session has loaded.
      else if (loading || record(params["_meta"])["isReplay"] === true) peer.replayed(update);
      else peer.updated(update);
    },
    requested: peer.requested,
  });
  try {
    const agent = await inTime(connection.request("initialize", INITIALIZE), flavor.name);
    const call = sessionCall(request, record(agent["agentCapabilities"]));
    const session = await inTime(connection.request(call.method, call.params), flavor.name);
    loading = false;
    return {
      connection,
      sessionId: request.resume ?? text(session["sessionId"]),
      agent,
      config: readConfig(session),
      images: record(record(agent["agentCapabilities"])["promptCapabilities"])["image"] === true,
    };
  } catch (error) {
    connection.close();
    throw new Error(failureMessage(error, flavor.name), { cause: error });
  }
}

/** Starts the agent only to hear what it says about itself, then closes it. */
export async function askAcpAgent(flavor: AcpFlavor, runtime: AgentRuntime, cwd: string): Promise<Json> {
  const connection = startAgent(flavor, runtime, cwd, { notified: () => undefined, requested: () => Promise.reject(new AcpError("Not available.")) });
  try {
    return await inTime(connection.request("initialize", INITIALIZE), flavor.name);
  } catch (error) {
    throw new Error(failureMessage(error, flavor.name), { cause: error });
  } finally {
    connection.close();
  }
}

function startAgent(flavor: AcpFlavor, runtime: AgentRuntime, cwd: string, peer: AcpPeer): AcpConnection {
  return openAcpConnection({ name: flavor.name, executable: runtime.executable, args: flavor.args, env: flavor.environment?.(runtime.env) ?? runtime.env, cwd }, peer);
}

/**
 * How to get the session: a new one, or a stored one by `session/load`, which plays its
 * conversation back, or by `session/resume`, which doesn't.
 */
export function sessionCall(request: Pick<AcpLinkRequest, "flavor" | "cwd" | "resume" | "access" | "replay">, capabilities: Json): AcpCall {
  const { flavor, resume } = request;
  const meta = flavor.sessionMeta?.(request.access);
  const params = { cwd: request.cwd, mcpServers: [], ...(meta ? { _meta: meta } : {}) };
  if (resume === null) return { method: "session/new", params };
  if (capabilities["loadSession"] === true) return { method: "session/load", params: { sessionId: resume, ...params } };
  if (!request.replay && record(capabilities["sessionCapabilities"])["resume"] !== undefined) return { method: "session/resume", params: { sessionId: resume, ...params } };
  throw new Error(request.replay ? `${flavor.name} can't play a thread's history back.` : `${flavor.name} can't continue an earlier thread.`);
}

function inTime(answer: Promise<Json>, agentName: string): Promise<Json> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`${agentName} didn't answer in time.`)), SETUP_TIMEOUT_MS);
    answer.then(resolve, reject).finally(() => clearTimeout(timer));
  });
}
