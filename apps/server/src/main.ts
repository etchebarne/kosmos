import { methods, type ServerReady } from "@kosmos/contracts";
import { createKosmos } from "@kosmos/core";
import { createRouter, encodeEvent } from "@kosmos/rpc";
import packageJson from "../package.json" with { type: "json" };
import { readConfig } from "./config.ts";
import { createHandlers } from "./handlers.ts";
import { boundPort, broadcast, listen } from "./websocket-server.ts";

async function main(): Promise<void> {
  const config = readConfig(process.env);
  // Agents inherit this environment; the token must not travel with it.
  delete process.env["KOSMOS_SERVER_TOKEN"];
  const kosmos = createKosmos({
    version: packageJson.version,
    startedAt: new Date(),
    dataDir: config.dataDir,
    env: process.env,
  });
  const server = await listen(config, createRouter(methods, createHandlers(kosmos)));
  kosmos.onEvent((event) => broadcast(server, encodeEvent(event.name, event.payload)));
  announceReady({ type: "ready", port: boundPort(server) });
  const stop = () =>
    server.close(() => {
      kosmos.close();
      process.exit(0);
    });
  stopOn(["SIGINT", "SIGTERM"], stop);
  if (config.exitWithStdin) process.stdin.once("end", stop).resume();
}

function announceReady(ready: ServerReady): void {
  process.stdout.write(`${JSON.stringify(ready)}\n`);
}

function stopOn(signals: NodeJS.Signals[], stop: () => void): void {
  for (const signal of signals) process.once(signal, stop);
}

main().catch((error: unknown) => {
  console.error(error);
  process.exit(1);
});
