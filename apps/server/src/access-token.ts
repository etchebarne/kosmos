import { randomBytes } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const TOKEN_FILE = "server-token";

export function accessTokenPath(dataDir: string): string {
  return join(dataDir, TOKEN_FILE);
}

/**
 * The token a server keeps when nobody hands it one: made once and private to the user, so the
 * devices that were given it still get in after a restart.
 */
export function keptAccessToken(dataDir: string): string {
  return readToken(dataDir) ?? createToken(dataDir);
}

function readToken(dataDir: string): string | null {
  try {
    return readFileSync(accessTokenPath(dataDir), "utf8").trim() || null;
  } catch {
    return null;
  }
}

function createToken(dataDir: string): string {
  const token = randomBytes(32).toString("hex");
  mkdirSync(dataDir, { recursive: true });
  writeFileSync(accessTokenPath(dataDir), `${token}\n`, { mode: 0o600 });
  return token;
}
