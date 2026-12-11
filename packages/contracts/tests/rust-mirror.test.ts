import { describe, expect, test } from "vitest";
import { z } from "zod";
import * as contracts from "../src/index.ts";
import { predicateCases, reducerWalks } from "./rust-mirror/reducer-cases.ts";
import { eventSamples, methodSamples, schemaSamples } from "./rust-mirror/wire-samples.ts";

/**
 * `crates/contracts` mirrors this package for the Rune client. These tests write what the schemas
 * accept and what the reducers do into fixtures the crate's own tests replay, so neither side can
 * change without the other. After a change here, `pnpm vitest run packages/contracts -u` rewrites
 * them, and `cargo test -p kosmos-contracts` says what the crate has yet to follow.
 */
const FIXTURES = "../../../crates/contracts/tests/fixtures";

/** One entry a line, so a change to one shows as one line in a diff. */
function lines(entries: readonly unknown[]): string {
  return `[\n${entries.map((entry) => JSON.stringify(entry)).join(",\n")}\n]\n`;
}

/** `envelope.rs` reads these by hand and tests itself. */
const ENVELOPE = new Set(["RpcRequest", "RpcErrorCode", "RpcError", "RpcResponse", "RpcEvent"]);

const schemas: ReadonlyMap<string, z.ZodType> = new Map(
  Object.entries<unknown>(contracts)
    .flatMap(([name, schema]): [string, z.ZodType][] => (name.endsWith("Schema") && schema instanceof z.ZodType ? [[name.slice(0, -"Schema".length), schema]] : []))
    .filter(([name]) => !ENVELOPE.has(name)),
);

function samplesOf(name: string, schema: z.ZodType): readonly unknown[] {
  return schema instanceof z.ZodEnum ? schema.options : (schemaSamples[name] ?? []);
}

/** The value as it stands is what the schema makes of it: nothing stripped, defaulted or refused. */
function expectExact(schema: z.ZodType, value: unknown): void {
  expect(schema.parse(value)).toStrictEqual(value);
}

describe("the fixtures the Rust mirror replays", () => {
  test("every schema has samples, and every sample a schema", () => {
    const missing = [...schemas].filter(([name, schema]) => samplesOf(name, schema).length === 0).map(([name]) => name);
    expect(missing).toEqual([]);
    expect(Object.keys(schemaSamples).filter((name) => !schemas.has(name))).toEqual([]);
    expect(Object.keys(methodSamples).toSorted()).toEqual(Object.keys(contracts.methods).toSorted());
    expect(Object.keys(eventSamples).toSorted()).toEqual(Object.keys(contracts.events).toSorted());
  });

  test("the wire samples are exactly what the schemas take and give", async () => {
    const entries: unknown[] = [];
    for (const [name, schema] of schemas) {
      for (const value of samplesOf(name, schema)) {
        expectExact(schema, value);
        entries.push({ schema: name, value });
      }
    }
    for (const [name, method] of Object.entries(contracts.methods)) {
      for (const params of methodSamples[name]!.params) {
        expectExact(method.params, params);
        entries.push({ method: name, params });
      }
      for (const result of methodSamples[name]!.results) {
        expectExact(method.result, result);
        entries.push({ method: name, result });
      }
    }
    for (const [name, event] of Object.entries(contracts.events)) {
      for (const payload of eventSamples[name]!) {
        expectExact(event.payload, payload);
        entries.push({ event: name, payload });
      }
    }
    await expect(lines(entries)).toMatchFileSnapshot(`${FIXTURES}/wire.json`);
  });

  test("the reducers still do what the fixtures say", async () => {
    await expect(lines([...reducerWalks, ...predicateCases])).toMatchFileSnapshot(`${FIXTURES}/reducers.json`);
  });
});
