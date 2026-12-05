import { type ChildProcess, spawn } from "node:child_process";
import type { Environment } from "../../host/child-environment.ts";
import { type Json, record } from "./acp-message.ts";

const STDERR_TAIL_CHARS = 2_000;
/** How long a closed agent gets to leave by itself before it is killed. */
const KILL_GRACE_MS = 2_000;

export const METHOD_NOT_FOUND = -32601;
const INTERNAL_ERROR = -32603;

/** A request the other side turned down, or one that could never be answered. */
export class AcpError extends Error {
  readonly code: number | null;
  readonly data: unknown;

  constructor(message: string, code: number | null = null, data: unknown = null) {
    super(message);
    this.code = code;
    this.data = data;
  }
}

export interface AcpCommand {
  /** The agent's name, for saying that it exited. */
  readonly name: string;
  readonly executable: string;
  readonly args: readonly string[];
  readonly env: Environment;
  readonly cwd: string;
}

/** What the agent sends without being asked. */
export interface AcpPeer {
  notified(method: string, params: Json): void;
  /** Resolves with the answer to the agent's request; a rejection is sent back as its error. */
  requested(method: string, params: Json): Promise<unknown>;
}

export interface AcpConnection {
  /** Rejects with an `AcpError` when the agent refuses, exits, or is closed. */
  request(method: string, params: Json): Promise<Json>;
  notify(method: string, params: Json): void;
  /** False once the agent has exited or was closed. */
  alive(): boolean;
  /** Ends the agent's process and everything it started. */
  close(): void;
}

interface PendingRequest {
  readonly resolve: (result: Json) => void;
  readonly reject: (error: AcpError) => void;
}

/** One agent process speaking ACP: JSON-RPC, a message per line, over its stdin and stdout. */
export function openAcpConnection(command: AcpCommand, peer: AcpPeer): AcpConnection {
  // Its own process group, so closing takes the commands it is running with it.
  const child = spawn(command.executable, command.args, { cwd: command.cwd, env: command.env, stdio: ["pipe", "pipe", "pipe"], detached: true });
  const pending = new Map<number, PendingRequest>();
  let lastId = 0;
  let stderr = "";
  let gone: string | null = null;

  const send = (message: Json) => {
    if (gone === null && child.stdin.writable) child.stdin.write(`${JSON.stringify(message)}\n`);
  };

  const end = (reason: string) => {
    gone ??= reason;
    for (const request of pending.values()) request.reject(new AcpError(gone));
    pending.clear();
  };

  const settle = (id: number, message: Json) => {
    const request = pending.get(id);
    if (!request) return;
    pending.delete(id);
    if (message["error"] === undefined) request.resolve(record(message["result"]));
    else request.reject(responseError(record(message["error"])));
  };

  const answer = async (id: unknown, method: string, params: Json) => {
    try {
      send({ jsonrpc: "2.0", id, result: (await peer.requested(method, params)) ?? null });
    } catch (error) {
      send({ jsonrpc: "2.0", id, error: { code: error instanceof AcpError && error.code !== null ? error.code : INTERNAL_ERROR, message: error instanceof Error ? error.message : String(error) } });
    }
  };

  const receive = (message: Json) => {
    const { method, id } = message;
    if (typeof method === "string" && id !== undefined && id !== null) void answer(id, method, record(message["params"]));
    else if (typeof method === "string") peer.notified(method, record(message["params"]));
    else if (typeof id === "number") settle(id, message);
  };

  readLines(child.stdout, (line) => {
    const message = parseMessage(line);
    if (!message) return;
    try {
      receive(message);
    } catch {
      // One message nobody could make sense of must not take the whole server down with it.
    }
  });
  child.stderr.on("data", (chunk: Buffer) => {
    stderr = (stderr + chunk.toString("utf8")).slice(-STDERR_TAIL_CHARS);
  });
  // A write to an agent that just exited fails here; its exit is what gets reported.
  child.stdin.on("error", () => undefined);
  child.once("error", (error) => end(`${command.name} couldn't start: ${error.message}`));
  child.once("exit", () => end(lastWords(stderr) || `${command.name} exited.`));

  return {
    request(method, params) {
      if (gone !== null) return Promise.reject(new AcpError(gone));
      const id = ++lastId;
      return new Promise((resolve, reject) => {
        pending.set(id, { resolve, reject });
        send({ jsonrpc: "2.0", id, method, params });
      });
    },
    notify(method, params) {
      send({ jsonrpc: "2.0", method, params });
    },
    alive: () => gone === null,
    close() {
      end(`${command.name} was closed.`);
      child.stdin.end();
      endProcessGroup(child);
    },
  };
}

function readLines(stream: NodeJS.ReadableStream, onLine: (line: string) => void): void {
  let buffered = "";
  stream.setEncoding("utf8");
  stream.on("data", (chunk: string) => {
    const lines = (buffered + chunk).split("\n");
    buffered = lines.pop() ?? "";
    for (const line of lines) onLine(line);
  });
}

/** Null for anything that isn't a message: agents also print banners and logs on stdout. */
export function parseMessage(line: string): Json | null {
  if (!line.trimStart().startsWith("{")) return null;
  try {
    return record(JSON.parse(line));
  } catch {
    return null;
  }
}

function responseError(error: Json): AcpError {
  return new AcpError(typeof error["message"] === "string" ? error["message"] : "The agent refused the request.", typeof error["code"] === "number" ? error["code"] : null, error["data"] ?? null);
}

/** The last line of stderr that says something: agents end their error dumps with bare brackets. */
export function lastWords(stderr: string): string {
  const lines = stderr.split("\n").map((line) => line.trim());
  return lines.findLast((line) => /[A-Za-z]{3}/.test(line)) ?? "";
}

function endProcessGroup(child: ChildProcess): void {
  signalGroup(child, "SIGTERM");
  if (child.exitCode !== null || child.signalCode !== null) return;
  const timer = setTimeout(() => signalGroup(child, "SIGKILL"), KILL_GRACE_MS);
  timer.unref();
  child.once("exit", () => clearTimeout(timer));
}

function signalGroup(child: ChildProcess, signal: NodeJS.Signals): void {
  if (child.pid === undefined) return;
  try {
    process.kill(-child.pid, signal);
  } catch {
    // Already gone, group and all.
  }
}
