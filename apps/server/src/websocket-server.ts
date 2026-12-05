import { readFileSync } from "node:fs";
import { createServer, type IncomingMessage, type Server } from "node:http";
import { createServer as createTlsServer } from "node:https";
import type { AddressInfo } from "node:net";
import { timingSafeEqual } from "node:crypto";
import type { Router } from "@kosmos/rpc";
import { WebSocketServer, type RawData, type WebSocket } from "ws";
import type { ServerConfig, TlsFiles } from "./config.ts";

export async function listen(config: ServerConfig, router: Router): Promise<WebSocketServer> {
  const http = httpServer(config.tls);
  const server = new WebSocketServer({
    server: http,
    verifyClient: ({ req }: { req: IncomingMessage }) => isAuthorized(req, config.token),
  });
  server.on("connection", (socket) => serve(socket, router));
  // Closing the sockets' server leaves the one it borrowed open, and the process with it.
  server.once("close", () => http.close());
  await new Promise<void>((resolve, reject) => {
    http.once("listening", resolve);
    http.once("error", reject);
    http.listen(config.port, config.host);
  });
  return server;
}

/** Only WebSocket is spoken here; anything else is told so instead of left hanging. */
function httpServer(tls: TlsFiles | null): Server {
  const refuse: Parameters<typeof createServer>[1] = (_request, response) => response.writeHead(426).end();
  if (!tls) return createServer(refuse);
  return createTlsServer({ cert: readFileSync(tls.certPath), key: readFileSync(tls.keyPath) }, refuse);
}

/** Sends to every open connection; events are fire-and-forget. */
export function broadcast(server: WebSocketServer, message: string): void {
  for (const client of server.clients) {
    if (client.readyState === client.OPEN) client.send(message);
  }
}

/** Drops every connection, so closing the server doesn't wait on windows still attached. */
export function disconnectAll(server: WebSocketServer): void {
  for (const client of server.clients) client.terminate();
}

export function boundPort(server: WebSocketServer): number {
  return (server.address() as AddressInfo).port;
}

function serve(socket: WebSocket, router: Router): void {
  socket.on("message", async (data: RawData) => {
    const response = await router.handle(data.toString());
    socket.send(JSON.stringify(response));
  });
}

function isAuthorized(request: IncomingMessage, token: string): boolean {
  const url = new URL(request.url ?? "/", "http://localhost");
  return safeEqual(url.searchParams.get("token") ?? "", token);
}

function safeEqual(a: string, b: string): boolean {
  const left = Buffer.from(a);
  const right = Buffer.from(b);
  return left.length === right.length && timingSafeEqual(left, right);
}
