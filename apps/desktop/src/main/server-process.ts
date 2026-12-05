import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { closeSync, mkdirSync, openSync, statSync, truncateSync } from "node:fs";
import { readFile, rm, stat } from "node:fs/promises";
import { join } from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import { SERVER_RUNTIME_FILE, type ServerRuntime, ServerRuntimeSchema } from "@kosmos/contracts";
import type { ServerConnection } from "../shared/bridge.ts";

const LOG_FILE = "server.log";
/** The log starts over past this, so it never grows without bound. */
const MAX_LOG_BYTES = 2 * 1024 * 1024;
const PROBE_MS = 2_000;
const START_MS = 20_000;
const RETIRE_MS = 5_000;
const POLL_MS = 50;

/**
 * The server for a data directory: the one already running there, or a new one. It runs on its own,
 * not as this window's child, so agents keep working when the window closes and the next window
 * finds them still at it. A server left by another build is replaced, since it may speak another protocol.
 */
export async function connectServer(entry: string, dataDir: string): Promise<ServerConnection> {
  const build = await buildOf(entry);
  const running = await reachableServer(dataDir);
  if (running?.build === build) return connectionTo(running);
  if (running) await retire(running);
  return connectionTo(await launch(entry, dataDir, build));
}

function connectionTo(runtime: ServerRuntime): ServerConnection {
  return { url: `ws://127.0.0.1:${runtime.port}/?token=${runtime.token}`, remote: false };
}


/** Changes whenever the bundled server does: on an update, and on every rebuild while developing. */
async function buildOf(entry: string): Promise<string> {
  const { mtimeMs, size } = await stat(entry);
  return `${Math.trunc(mtimeMs)}-${size}`;
}

/** The recorded server, if it answers; a record nothing answers for is cleared away. */
async function reachableServer(dataDir: string): Promise<ServerRuntime | null> {
  const runtime = await readRuntime(dataDir);
  if (runtime && (await answers(connectionTo(runtime).url))) return runtime;
  if (runtime) await rm(join(dataDir, SERVER_RUNTIME_FILE), { force: true });
  return null;
}

async function readRuntime(dataDir: string): Promise<ServerRuntime | null> {
  try {
    const parsed = ServerRuntimeSchema.safeParse(JSON.parse(await readFile(join(dataDir, SERVER_RUNTIME_FILE), "utf8")));
    return parsed.success ? parsed.data : null;
  } catch {
    return null;
  }
}

/** Whether a server takes a connection there with the token in the address, which nothing else on that port would. */
export function answers(url: string): Promise<boolean> {
  return new Promise((resolve) => {
    const socket = new WebSocket(url);
    const settle = (answered: boolean) => {
      clearTimeout(deadline);
      socket.close();
      resolve(answered);
    };
    const deadline = setTimeout(() => settle(false), PROBE_MS);
    socket.addEventListener("open", () => settle(true), { once: true });
    socket.addEventListener("error", () => settle(false), { once: true });
  });
}

/** Asks the server to stop and waits until it has, insisting if it takes too long. */
async function retire(runtime: ServerRuntime): Promise<void> {
  signal(runtime.pid, "SIGTERM");
  if (await gone(runtime.pid, RETIRE_MS)) return;
  signal(runtime.pid, "SIGKILL");
  await gone(runtime.pid, RETIRE_MS);
}

function signal(pid: number, name: NodeJS.Signals | 0): boolean {
  try {
    return process.kill(pid, name);
  } catch {
    return false;
  }
}

async function gone(pid: number, withinMs: number): Promise<boolean> {
  for (let waited = 0; waited < withinMs; waited += POLL_MS) {
    if (!signal(pid, 0)) return true;
    await wait(POLL_MS);
  }
  return false;
}

async function launch(entry: string, dataDir: string, build: string): Promise<ServerRuntime> {
  mkdirSync(dataDir, { recursive: true });
  const log = openLog(join(dataDir, LOG_FILE));
  const child = spawn(process.execPath, [entry], {
    env: { ...process.env, ELECTRON_RUN_AS_NODE: "1", KOSMOS_SERVER_TOKEN: randomBytes(32).toString("hex"), KOSMOS_DATA_DIR: dataDir, KOSMOS_SERVER_BUILD: build },
    // Its own session and no pipes back here, so it neither dies with this process nor chokes on a closed one.
    detached: true,
    stdio: ["ignore", "ignore", log],
  });
  closeSync(log);
  child.unref();
  return started(dataDir);
}

function openLog(path: string): number {
  if ((statSync(path, { throwIfNoEntry: false })?.size ?? 0) > MAX_LOG_BYTES) truncateSync(path);
  return openSync(path, "a");
}

/**
 * Whichever server ends up recorded: the one just started, or one another window started in the
 * same moment, which the new one stood down for.
 */
async function started(dataDir: string): Promise<ServerRuntime> {
  for (let waited = 0; waited < START_MS; waited += POLL_MS) {
    const runtime = await readRuntime(dataDir);
    if (runtime && (await answers(connectionTo(runtime).url))) return runtime;
    await wait(POLL_MS);
  }
  throw new Error(`The Kosmos server didn't start; see ${join(dataDir, LOG_FILE)}.`);
}
