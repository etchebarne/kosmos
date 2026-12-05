import { describe, expect, test } from "vitest";
import { serverUrls } from "../src/main/server-address.ts";

describe("server addresses", () => {
  test("a bare host is tried over TLS, then plain, on the standing port", () => {
    expect(serverUrls(" home.local ")).toEqual(["wss://home.local:7717", "ws://home.local:7717"]);
    expect(serverUrls("100.64.0.7:9000")).toEqual(["wss://100.64.0.7:9000", "ws://100.64.0.7:9000"]);
  });

  test("a scheme is taken at its word, web ones meaning their WebSocket twins", () => {
    expect(serverUrls("ws://box:7717")).toEqual(["ws://box:7717"]);
    expect(serverUrls("https://kosmos.example.com")).toEqual(["wss://kosmos.example.com:7717"]);
    expect(serverUrls("wss://kosmos.example.com:443/")).toEqual(["wss://kosmos.example.com"]);
  });

  test("nothing usable gives nothing to try", () => {
    expect(serverUrls("")).toEqual([]);
    expect(serverUrls("ftp://box")).toEqual([]);
    expect(serverUrls("not a host")).toEqual([]);
  });
});
