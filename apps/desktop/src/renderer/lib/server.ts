import { events, methods, type Events, type Methods } from "@kosmos/contracts";
import { connectWebSocket, createClient, reconnectingTransport, type Client, type ReconnectingTransport } from "@kosmos/rpc";
import type { ServerConnection } from "../../shared/bridge.ts";

export type ServerClient = Client<Methods, Events>;

/** A server on another machine is asked this often whether it is still there. */
const HEARTBEAT_MS = 20_000;
/** No answer in this long means the connection died without closing, as after sleep or a change of network. */
const HEARTBEAT_TIMEOUT_MS = 8_000;

let connection: Promise<ServerConnection> | undefined;
let client: Promise<ServerClient> | undefined;
const followers = new Set<(connected: boolean) => void>();
const returns = new Set<() => void>();
let connected = false;

/** Where the server is, and whether that is another machine. */
export function serverConnection(): Promise<ServerConnection> {
  connection ??= window.kosmos.serverConnection();
  return connection;
}

/** One shared client for the whole renderer. It outlives its connection: a lost one is made again underneath. */
export function serverClient(): Promise<ServerClient> {
  client ??= connect();
  return client;
}

/** Reports whether the server can be reached now, and again each time that changes. */
export function followServerConnection(listener: (connected: boolean) => void): () => void {
  followers.add(listener);
  listener(connected);
  return () => followers.delete(listener);
}

/**
 * Runs each time the server is reached again after being lost. Events sent meanwhile never
 * arrived, and it may be a server that restarted, so whatever was loaded is read again.
 */
export function onServerReturn(listener: () => void): () => void {
  returns.add(listener);
  return () => returns.delete(listener);
}

async function connect(): Promise<ServerClient> {
  const { url, remote } = await serverConnection();
  const transport = reconnectingTransport(() => connectWebSocket(url));
  const made = createClient({ methods, events }, transport);
  let reached = false;
  transport.onConnection((now) => {
    connected = now;
    followers.forEach((listener) => listener(now));
    if (now && reached) returns.forEach((listener) => listener());
    reached ||= now;
  });
  if (remote) keepAlive(made, transport);
  return made;
}

function keepAlive(made: ServerClient, transport: ReconnectingTransport): void {
  setInterval(() => {
    if (!connected) return;
    const silent = setTimeout(() => transport.drop(), HEARTBEAT_TIMEOUT_MS);
    made.call("server.info", {}).then(
      () => clearTimeout(silent),
      () => clearTimeout(silent),
    );
  }, HEARTBEAT_MS);
}
