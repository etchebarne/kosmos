import type { IncomingMessage } from "node:http";
import type { AddressInfo } from "node:net";
import { timingSafeEqual } from "node:crypto";
import type { Router } from "@kosmos/rpc";
import { WebSocketServer, type RawData, type WebSocket } from "ws";
import type { ServerConfig } from "./config.ts";

export async function listen(config: ServerConfig, router: Router): Promise<WebSocketServer> {
  const server = new WebSocketServer({
    host: config.host,
    port: config.port,
    verifyClient: ({ req }: { req: IncomingMessage }) => isAuthorized(req, config.token),
  });
  server.on("connection", (socket) => serve(socket, router));
  await new Promise<void>((resolve, reject) => {
    server.once("listening", resolve);
    server.once("error", reject);
  });
  return server;
}

/** Sends to every open connection; events are fire-and-forget. */
export function broadcast(server: WebSocketServer, message: string): void {
  for (const client of server.clients) {
    if (client.readyState === client.OPEN) client.send(message);
  }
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
