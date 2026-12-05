import { methods } from "@kosmos/contracts";
import { createKosmos, type Kosmos } from "@kosmos/core";
import { createRouter, encodeEvent } from "@kosmos/rpc";
import packageJson from "../package.json" with { type: "json" };
import { accessTokenPath } from "./access-token.ts";
import { isExposed, readConfig, type ServerConfig } from "./config.ts";
import { createHandlers } from "./handlers.ts";
import { forgetRuntime, recordedServer, recordRuntime } from "./runtime-record.ts";
import type { WebSocketServer } from "ws";
import { boundPort, broadcast, disconnectAll, listen } from "./websocket-server.ts";

async function main(): Promise<void> {
  const config = readConfig(process.env);
  // Agents inherit this environment; the token must not travel with it.
  delete process.env["KOSMOS_SERVER_TOKEN"];
  // One server per data directory: a second would run the same threads against the same database.
  if (recordedServer(config.dataDir)) return;
  const kosmos = createKosmos({
    version: packageJson.version,
    startedAt: new Date(),
    dataDir: config.dataDir,
    env: process.env,
  });
  const server = await listen(config, createRouter(methods, createHandlers(kosmos)));
  const stop = () => {
    forgetRuntime(config.dataDir);
    disconnectAll(server);
    server.close(() => {
      kosmos.close();
      process.exit(0);
    });
  };
  if (!config.standing) leaveWhenUnattended(kosmos, server, stop);
  kosmos.onEvent((event) => broadcast(server, encodeEvent(event.name, event.payload)));
  stopOn(["SIGINT", "SIGTERM"], stop);
  recordRuntime(config.dataDir, { pid: process.pid, port: boundPort(server), token: config.token, build: config.build });
  if (config.standing) announce(config, boundPort(server));
}

/** A server the desktop app started goes once no window is attached and nothing runs. */
function leaveWhenUnattended(kosmos: Kosmos, server: WebSocketServer, leave: () => void): void {
  const lifetime = kosmos.lifetime({ attached: () => server.clients.size, leave });
  server.on("connection", (socket) => {
    lifetime.consider();
    socket.once("close", lifetime.consider);
  });
  lifetime.consider();
}

/** Says where devices connect. The token itself stays out of the output, which ends up in logs. */
function announce(config: ServerConfig, port: number): void {
  console.log(`Kosmos server listening on ${config.tls ? "wss" : "ws"}://${config.host}:${port}`);
  console.log(`Devices connect with the token in KOSMOS_SERVER_TOKEN, or else in ${accessTokenPath(config.dataDir)}`);
  if (isExposed(config) && !config.tls) {
    console.warn("No TLS certificate is set: the token and every conversation cross the network unencrypted. Only do this inside a private network such as a VPN.");
  }
}

function stopOn(signals: NodeJS.Signals[], stop: () => void): void {
  for (const signal of signals) process.once(signal, stop);
}

main().catch((error: unknown) => {
  console.error(error);
  process.exit(1);
});
