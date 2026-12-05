import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import type { AgentRuntime } from "../../agents/agent-service.ts";

/** Long enough for a large thread to load; a request still unanswered then never will be. */
const REQUEST_TIMEOUT_MS = 60_000;

const METHOD_NOT_FOUND = -32601;
const INTERNAL_ERROR = -32603;

export type RequestId = string | number;

/** One line of the app-server's output, sorted into what it is. */
export type AppServerMessage =
  | { readonly kind: "result"; readonly id: RequestId; readonly result: unknown }
  | { readonly kind: "failure"; readonly id: RequestId; readonly message: string }
  | { readonly kind: "request"; readonly id: RequestId; readonly method: string; readonly params: unknown }
  | { readonly kind: "notification"; readonly method: string; readonly params: unknown };

export interface AppServerHandlers {
  notification(method: string, params: unknown): void;
  /** Codex asking the client something. Null for a method this client doesn't know. */
  request(method: string, params: unknown, id: RequestId): Promise<unknown> | null;
  /** The process is gone, with why in words for the user. */
  exit(reason: string): void;
}

export interface CodexAppServer {
  /** Rejects with Codex's own error text, or when the process ends first. */
  request(method: string, params: unknown): Promise<unknown>;
  close(): void;
}

interface Pending {
  readonly resolve: (result: unknown) => void;
  readonly reject: (error: Error) => void;
  readonly timer: ReturnType<typeof setTimeout>;
}

/** Starts `codex app-server` in a folder and completes its handshake. */
export async function connectCodexAppServer(runtime: AgentRuntime, cwd: string | null, handlers: AppServerHandlers): Promise<CodexAppServer> {
  const { server, notify } = startAppServer(runtime, cwd, handlers);
  try {
    await server.request("initialize", { clientInfo: { name: "kosmos", title: "Kosmos", version: "1.0.0" }, capabilities: { experimentalApi: true } });
    notify("initialized");
    return server;
  } catch (error) {
    server.close();
    throw error;
  }
}

/** Runs one exchange on an app-server of its own, for questions that need no session. */
export async function withCodexAppServer<T>(runtime: AgentRuntime, use: (server: CodexAppServer) => Promise<T>): Promise<T> {
  const server = await connectCodexAppServer(runtime, null, { notification: () => undefined, request: () => null, exit: () => undefined });
  try {
    return await use(server);
  } finally {
    server.close();
  }
}

function startAppServer(runtime: AgentRuntime, cwd: string | null, handlers: AppServerHandlers) {
  const child = spawn(runtime.executable, ["app-server"], { env: runtime.env, stdio: ["pipe", "pipe", "pipe"], ...(cwd ? { cwd } : {}) });
  const pending = new Map<RequestId, Pending>();
  let nextId = 1;
  let stderr = "";
  let exited = false;

  const write = (message: object) => {
    if (!exited) child.stdin.write(`${JSON.stringify(message)}\n`);
  };

  const settle = (id: RequestId): Pending | undefined => {
    const waiting = pending.get(id);
    if (waiting) clearTimeout(waiting.timer);
    pending.delete(id);
    return waiting;
  };

  const answer = async (id: RequestId, method: string, params: unknown) => {
    const asked = handlers.request(method, params, id);
    if (!asked) return write({ id, error: { code: METHOD_NOT_FOUND, message: `Method not found: ${method}` } });
    try {
      write({ id, result: await asked });
    } catch (error) {
      write({ id, error: { code: INTERNAL_ERROR, message: error instanceof Error ? error.message : String(error) } });
    }
  };

  const route = (message: AppServerMessage) => {
    if (message.kind === "result") settle(message.id)?.resolve(message.result);
    else if (message.kind === "failure") settle(message.id)?.reject(new Error(message.message));
    else if (message.kind === "request") void answer(message.id, message.method, message.params);
    else handlers.notification(message.method, message.params);
  };

  const exit = (reason: string) => {
    if (exited) return;
    exited = true;
    for (const id of pending.keys()) settle(id)?.reject(new Error(reason));
    handlers.exit(reason);
  };

  child.on("error", (error) => exit(error.message));
  child.on("close", () => exit(lastLine(stderr) || "Codex exited."));
  child.stdin.on("error", () => undefined);
  child.stderr.on("data", (chunk: Buffer) => {
    stderr = (stderr + chunk.toString("utf8")).slice(-4_000);
  });
  createInterface({ input: child.stdout }).on("line", (line) => {
    const message = parseAppServerLine(line);
    if (message) route(message);
  });

  const server: CodexAppServer = {
    request(method, params) {
      if (exited) return Promise.reject(new Error("Codex exited."));
      const id = nextId++;
      return new Promise((resolve, reject) => {
        const timer = setTimeout(() => settle(id)?.reject(new Error(`Codex didn't answer ${method} in time.`)), REQUEST_TIMEOUT_MS);
        pending.set(id, { resolve, reject, timer });
        write({ id, method, params });
      });
    },
    close() {
      child.kill();
    },
  };
  return { server, notify: (method: string) => write({ method }) };
}

/** What one line of output is; null for anything that isn't a JSON-RPC message. */
export function parseAppServerLine(line: string): AppServerMessage | null {
  const message = parseObject(line);
  if (!message) return null;
  const { id, method, params, result, error } = message;
  const hasId = typeof id === "string" || typeof id === "number";
  if (typeof method === "string") return hasId ? { kind: "request", id, method, params } : { kind: "notification", method, params };
  if (!hasId) return null;
  if (error !== undefined) return { kind: "failure", id, message: errorMessage(error) };
  return { kind: "result", id, result };
}

function parseObject(line: string): Record<string, unknown> | null {
  try {
    const value: unknown = JSON.parse(line);
    return typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>) : null;
  } catch {
    return null;
  }
}

function errorMessage(error: unknown): string {
  const message = typeof error === "object" && error !== null ? (error as { message?: unknown }).message : null;
  return typeof message === "string" && message ? message : "Codex refused the request.";
}

function lastLine(text: string): string {
  return text.trim().split("\n").at(-1)?.trim() ?? "";
}
