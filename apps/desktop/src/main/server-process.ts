import { spawn, type ChildProcess } from "node:child_process";
import { randomBytes } from "node:crypto";
import { createInterface } from "node:readline";
import { ServerReadySchema } from "@kosmos/contracts";
import type { ServerConnection } from "../shared/bridge.ts";

export interface ServerProcess {
  readonly connection: ServerConnection;
  stop(): void;
}

/** Runs the bundled server on Electron's own Node runtime and waits for its ready line. */
export async function startServer(entry: string, dataDir: string): Promise<ServerProcess> {
  const token = randomBytes(32).toString("hex");
  const child = spawn(process.execPath, [entry], {
    env: {
      ...process.env,
      ELECTRON_RUN_AS_NODE: "1",
      KOSMOS_SERVER_TOKEN: token,
      KOSMOS_DATA_DIR: dataDir,
      KOSMOS_SERVER_EXIT_WITH_STDIN: "1",
    },
    stdio: ["pipe", "pipe", "inherit"],
  });
  const port = await waitForReady(child);
  return {
    connection: { url: `ws://127.0.0.1:${port}/?token=${token}` },
    stop: () => child.kill("SIGTERM"),
  };
}

function waitForReady(child: ChildProcess): Promise<number> {
  return new Promise((resolve, reject) => {
    const lines = createInterface({ input: child.stdout! });
    lines.on("line", (line) => {
      const ready = parseReady(line);
      if (ready !== undefined) resolve(ready);
    });
    child.once("exit", (code) => reject(new Error(`server exited before ready (code ${code})`)));
  });
}

function parseReady(line: string): number | undefined {
  try {
    const ready = ServerReadySchema.safeParse(JSON.parse(line));
    return ready.success ? ready.data.port : undefined;
  } catch {
    return undefined;
  }
}
