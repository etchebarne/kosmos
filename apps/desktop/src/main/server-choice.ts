import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { RemoteServer, ServerConnection } from "../shared/bridge.ts";
import { serverUrls } from "./server-address.ts";
import { answers } from "./server-process.ts";

const CHOICE_FILE = "remote-server.json";

/** Which server this app's windows use: the one on this machine, or a standing one elsewhere. */
export interface ServerChoice {
  connection(): ServerConnection;
  /** Moves to that server, or back to this machine with null. Answers why not, or null once moved. */
  choose(remote: RemoteServer | null): Promise<string | null>;
}

export interface ServerChoiceOptions {
  readonly dataDir: string;
  readonly env: NodeJS.ProcessEnv;
  /** Finds or starts the server on this machine. */
  readonly local: () => Promise<ServerConnection>;
}

/**
 * A remote server is someone else's to start, stop and update, so nothing is launched for it. The
 * environment (`KOSMOS_SERVER_URL`, `KOSMOS_SERVER_TOKEN`) names one for a single run; a choice
 * made in the app is kept for the next.
 */
export async function createServerChoice(options: ServerChoiceOptions): Promise<ServerChoice> {
  const { dataDir, env, local } = options;
  let connection = named(env) ?? kept(dataDir) ?? (await local());
  return {
    connection: () => connection,
    async choose(remote) {
      if (!remote) {
        forget(dataDir);
        connection = await local();
        return null;
      }
      const reached = await reach(remote);
      if (!reached) return `No Kosmos server answered at ${remote.address.trim()} with that token.`;
      keep(dataDir, reached);
      connection = reached;
      return null;
    },
  };
}

function remoteConnection(base: string, token: string): ServerConnection {
  const url = new URL(base);
  url.searchParams.set("token", token);
  return { url: url.href, remote: true };
}

function named(env: NodeJS.ProcessEnv): ServerConnection | null {
  const base = serverUrls(env["KOSMOS_SERVER_URL"] ?? "")[0];
  return base ? remoteConnection(base, env["KOSMOS_SERVER_TOKEN"] ?? "") : null;
}

/** The first of the addresses the typed one may mean where a server takes the token. */
async function reach(remote: RemoteServer): Promise<ServerConnection | null> {
  for (const base of serverUrls(remote.address)) {
    const connection = remoteConnection(base, remote.token.trim());
    if (await answers(connection.url)) return connection;
  }
  return null;
}

function kept(dataDir: string): ServerConnection | null {
  try {
    const { url } = JSON.parse(readFileSync(join(dataDir, CHOICE_FILE), "utf8")) as { url?: unknown };
    return typeof url === "string" && URL.canParse(url) ? { url, remote: true } : null;
  } catch {
    return null;
  }
}

/** Written whole and private: the token is in the address. */
function keep(dataDir: string, connection: ServerConnection): void {
  mkdirSync(dataDir, { recursive: true });
  const path = join(dataDir, CHOICE_FILE);
  writeFileSync(`${path}.pending`, JSON.stringify({ url: connection.url }), { mode: 0o600 });
  renameSync(`${path}.pending`, path);
}

function forget(dataDir: string): void {
  rmSync(join(dataDir, CHOICE_FILE), { force: true });
}
