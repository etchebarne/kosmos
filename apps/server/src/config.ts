import { homedir } from "node:os";
import { join } from "node:path";

export interface ServerConfig {
  readonly host: string;
  readonly port: number;
  readonly token: string;
  readonly dataDir: string;
  /** Exit once stdin closes; set by a parent process (the desktop app) that owns our lifetime. */
  readonly exitWithStdin: boolean;
}

export function readConfig(env: NodeJS.ProcessEnv): ServerConfig {
  return {
    host: "127.0.0.1",
    port: readPort(env["KOSMOS_SERVER_PORT"]),
    token: readToken(env["KOSMOS_SERVER_TOKEN"]),
    dataDir: env["KOSMOS_DATA_DIR"] || defaultDataDir(env),
    exitWithStdin: env["KOSMOS_SERVER_EXIT_WITH_STDIN"] === "1",
  };
}

function readPort(value: string | undefined): number {
  const port = Number(value ?? 0);
  if (!Number.isInteger(port) || port < 0 || port > 65_535) {
    throw new Error(`invalid KOSMOS_SERVER_PORT: ${value}`);
  }
  return port;
}

function readToken(value: string | undefined): string {
  if (!value) throw new Error("KOSMOS_SERVER_TOKEN is required");
  return value;
}

function defaultDataDir(env: NodeJS.ProcessEnv): string {
  return join(env["XDG_DATA_HOME"] || join(homedir(), ".local", "share"), "kosmos");
}
