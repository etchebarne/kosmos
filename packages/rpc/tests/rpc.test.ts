import { describe, expect, test } from "vitest";
import { defineEvent, defineMethod } from "@kosmos/contracts";
import { z } from "zod";
import { createClient, createRouter, encodeEvent, RpcCallError } from "../src/index.ts";
import { createTransportPair } from "./memory-transport.ts";

const add = defineMethod({
  name: "math.add",
  params: z.object({ a: z.number(), b: z.number() }),
  result: z.number(),
});
const fail = defineMethod({ name: "math.fail", params: z.object({}), result: z.number() });
const methods = { [add.name]: add, [fail.name]: fail } as const;
const ticked = defineEvent({ name: "clock.ticked", payload: z.object({ at: z.number() }) });
const events = { [ticked.name]: ticked } as const;
const contracts = { methods, events };

const router = createRouter(methods, {
  "math.add": ({ a, b }) => a + b,
  "math.fail": () => {
    throw new Error("boom");
  },
});

function connect() {
  const [clientSide, serverSide] = createTransportPair();
  serverSide.onMessage(async (message) => serverSide.send(JSON.stringify(await router.handle(message))));
  return { client: createClient(contracts, clientSide), serverSide };
}

describe("router", () => {
  test("rejects malformed JSON", async () => {
    const response = await router.handle("{nope");
    expect(response).toMatchObject({ id: null, ok: false, error: { code: "invalid_request" } });
  });

  test("rejects unknown methods, including prototype keys", async () => {
    for (const method of ["math.sub", "toString", "__proto__"]) {
      const response = await router.handle(JSON.stringify({ id: 1, method, params: {} }));
      expect(response).toMatchObject({ id: 1, ok: false, error: { code: "unknown_method" } });
    }
  });

  test("rejects params that fail the contract", async () => {
    const response = await router.handle(
      JSON.stringify({ id: 2, method: "math.add", params: { a: "1", b: 2 } }),
    );
    expect(response).toMatchObject({ id: 2, ok: false, error: { code: "invalid_params" } });
  });
});

describe("client", () => {
  test("round-trips a typed call", async () => {
    expect(await connect().client.call("math.add", { a: 2, b: 3 })).toBe(5);
  });

  test("surfaces handler failures as RpcCallError", async () => {
    const call = connect().client.call("math.fail", {});
    await expect(call).rejects.toBeInstanceOf(RpcCallError);
  });

  test("rejects pending calls when the connection closes", async () => {
    const [clientSide] = createTransportPair();
    const client = createClient(contracts, clientSide);
    const call = client.call("math.add", { a: 1, b: 1 });
    client.close();
    await expect(call).rejects.toThrow("connection closed");
  });
});

describe("events", () => {
  test("delivers payloads that match the contract and drops the rest", async () => {
    const { client, serverSide } = connect();
    const received: number[] = [];
    client.on("clock.ticked", ({ at }) => received.push(at));
    serverSide.send(encodeEvent("clock.ticked", { at: 1 }));
    serverSide.send(encodeEvent("clock.ticked", { at: "late" }));
    serverSide.send(encodeEvent("clock.unknown", { at: 2 }));
    serverSide.send(encodeEvent("clock.ticked", { at: 3 }));
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(received).toEqual([1, 3]);
  });
});
