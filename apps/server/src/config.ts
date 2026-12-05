import { homedir } from "node:os";
import { join } from "node:path";
import { keptAccessToken } from "./access-token.ts";

const LOOPBACK = "127.0.0.1";
/** Where a standing server listens unless told otherwise: devices need an address that doesn't change. */
const STANDING_PORT = 7717;

export interface TlsFiles {
  readonly certPath: string;
  readonly keyPath: string;
}

export interface ServerConfig {
  readonly host: string;
  /** 0 lets the OS pick one. */
  readonly port: number;
  readonly token: string;
  readonly dataDir: string;
  /** Which build this is, as whoever started it names it; recorded so a newer one knows to replace it. */
  readonly build: string;
  /** A standing server stays up with nobody attached, for devices that come and go. */
  readonly standing: boolean;
  /** The certificate to serve over TLS with; null serves plain WebSocket. */
  readonly tls: TlsFiles | null;
}

/**
 * Started by the desktop app, the server gets a token and nothing else, and serves that machine
 * only. Run on its own (`KOSMOS_SERVER_STANDING=1`), it can also listen on the network.
 */
export function readConfig(env: NodeJS.ProcessEnv): ServerConfig {
  const dataDir = env["KOSMOS_DATA_DIR"] || defaultDataDir(env);
  const standing = isOn(env["KOSMOS_SERVER_STANDING"]);
  return {
    host: env["KOSMOS_SERVER_HOST"] || LOOPBACK,
    port: readPort(env["KOSMOS_SERVER_PORT"], standing ? STANDING_PORT : 0),
    token: env["KOSMOS_SERVER_TOKEN"] || keptAccessToken(dataDir),
    dataDir,
    build: env["KOSMOS_SERVER_BUILD"] ?? "",
    standing,
    tls: readTls(env["KOSMOS_SERVER_TLS_CERT"], env["KOSMOS_SERVER_TLS_KEY"]),
  };
}

/** Whether anything but this machine can reach the address. */
export function isExposed(config: ServerConfig): boolean {
  return config.host !== LOOPBACK && config.host !== "::1" && config.host !== "localhost";
}

function isOn(value: string | undefined): boolean {
  return value === "1" || value === "true";
}

function readPort(value: string | undefined, fallback: number): number {
  const port = value ? Number(value) : fallback;
  if (!Number.isInteger(port) || port < 0 || port > 65_535) {
    throw new Error(`invalid KOSMOS_SERVER_PORT: ${value}`);
  }
  return port;
}

function readTls(certPath: string | undefined, keyPath: string | undefined): TlsFiles | null {
  if (!certPath && !keyPath) return null;
  if (!certPath || !keyPath) throw new Error("KOSMOS_SERVER_TLS_CERT and KOSMOS_SERVER_TLS_KEY go together");
  return { certPath, keyPath };
}

function defaultDataDir(env: NodeJS.ProcessEnv): string {
  return join(env["XDG_DATA_HOME"] || join(homedir(), ".local", "share"), "kosmos");
}
