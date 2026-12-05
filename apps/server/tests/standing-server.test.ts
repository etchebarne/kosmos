import { mkdtempSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, test } from "vitest";
import { accessTokenPath, keptAccessToken } from "../src/access-token.ts";
import { isExposed, readConfig } from "../src/config.ts";
import { boundPort, listen } from "../src/websocket-server.ts";

const dirs: string[] = [];
const dataDir = () => {
  const dir = mkdtempSync(join(tmpdir(), "kosmos-server-"));
  dirs.push(dir);
  return dir;
};
afterEach(() => dirs.splice(0).forEach((dir) => rmSync(dir, { recursive: true, force: true })));

describe("the access token", () => {
  test("is made once, kept private, and the same after a restart", () => {
    const dir = dataDir();
    const token = keptAccessToken(dir);
    expect(token).toMatch(/^[0-9a-f]{64}$/);
    expect(keptAccessToken(dir)).toBe(token);
    expect(readFileSync(accessTokenPath(dir), "utf8").trim()).toBe(token);
    expect(statSync(accessTokenPath(dir)).mode & 0o777).toBe(0o600);
  });
});

describe("server config", () => {
  test("a server the app starts serves this machine only, on any port, and leaves when unattended", () => {
    const config = readConfig({ KOSMOS_DATA_DIR: dataDir(), KOSMOS_SERVER_TOKEN: "given" });
    expect(config).toMatchObject({ host: "127.0.0.1", port: 0, token: "given", standing: false, tls: null });
    expect(isExposed(config)).toBe(false);
  });

  test("a standing server keeps its own token and a fixed port", () => {
    const dir = dataDir();
    const config = readConfig({ KOSMOS_DATA_DIR: dir, KOSMOS_SERVER_STANDING: "1", KOSMOS_SERVER_HOST: "0.0.0.0" });
    expect(config).toMatchObject({ host: "0.0.0.0", port: 7717, standing: true, token: keptAccessToken(dir) });
    expect(isExposed(config)).toBe(true);
  });

  test("refuses half a certificate and a port that isn't one", () => {
    const dir = dataDir();
    expect(() => readConfig({ KOSMOS_DATA_DIR: dir, KOSMOS_SERVER_TLS_CERT: "/cert.pem" })).toThrow(/go together/);
    expect(() => readConfig({ KOSMOS_DATA_DIR: dir, KOSMOS_SERVER_PORT: "70000" })).toThrow(/invalid/);
  });
});

describe("listening", () => {
  const opens = (url: string) =>
    new Promise<boolean>((resolve) => {
      const socket = new WebSocket(url);
      socket.addEventListener("open", () => (socket.close(), resolve(true)), { once: true });
      socket.addEventListener("error", () => resolve(false), { once: true });
    });

  test("lets in only who holds the token, and tells plain HTTP it is the wrong protocol", async () => {
    const config = readConfig({ KOSMOS_DATA_DIR: dataDir(), KOSMOS_SERVER_TOKEN: "secret" });
    const server = await listen(config, { handle: async () => ({ id: 0, ok: true, result: {} }) } as never);
    const address = `127.0.0.1:${boundPort(server)}`;
    try {
      expect(await opens(`ws://${address}/?token=secret`)).toBe(true);
      expect(await opens(`ws://${address}/?token=wrong`)).toBe(false);
      expect(await opens(`ws://${address}/`)).toBe(false);
      expect((await fetch(`http://${address}/`)).status).toBe(426);
    } finally {
      await new Promise((done) => server.close(done));
    }
  });
});
