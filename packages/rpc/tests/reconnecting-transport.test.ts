import { describe, expect, test } from "vitest";
import { reconnectingTransport } from "../src/reconnecting-transport.ts";
import type { Transport } from "../src/transport.ts";
import { createTransportPair } from "./memory-transport.ts";

const soon = () => new Promise((resolve) => setTimeout(resolve, 15));

/** A server that can be down: each connection made while it is up is kept, far end first. */
function server() {
  const farEnds: Transport[] = [];
  const received: string[] = [];
  let up = true;
  return {
    farEnds,
    received,
    setUp: (next: boolean) => void (up = next),
    connect: async () => {
      if (!up) throw new Error("down");
      const [near, far] = createTransportPair();
      far.onMessage((message) => received.push(message));
      farEnds.push(far);
      return near;
    },
  };
}

describe("reconnecting transport", () => {
  test("opens a new connection when one is lost, and says so both ways", async () => {
    const remote = server();
    const transport = reconnectingTransport(remote.connect, { delaysMs: [1] });
    const seen: (boolean | "closed")[] = [];
    transport.onConnection((connected) => seen.push(connected));
    transport.onClose(() => seen.push("closed"));
    await soon();
    remote.farEnds[0]!.close();
    await soon();
    expect(seen).toEqual([true, "closed", false, true]);
    expect(remote.farEnds).toHaveLength(2);
  });

  test("holds what is sent while disconnected and delivers it in order once connected", async () => {
    const remote = server();
    remote.setUp(false);
    const transport = reconnectingTransport(remote.connect, { delaysMs: [1] });
    transport.send("one");
    transport.send("two");
    await soon();
    expect(remote.received).toEqual([]);
    remote.setUp(true);
    await soon();
    transport.send("three");
    await soon();
    expect(remote.received).toEqual(["one", "two", "three"]);
  });

  test("keeps delivering messages to the same listener across connections", async () => {
    const remote = server();
    const transport = reconnectingTransport(remote.connect, { delaysMs: [1] });
    const heard: string[] = [];
    transport.onMessage((message) => heard.push(message));
    await soon();
    remote.farEnds[0]!.send("first");
    await soon();
    transport.drop();
    await soon();
    remote.farEnds[1]!.send("second");
    await soon();
    expect(heard).toEqual(["first", "second"]);
  });

  test("stops for good once closed", async () => {
    const remote = server();
    const transport = reconnectingTransport(remote.connect, { delaysMs: [1] });
    await soon();
    transport.close();
    await soon();
    expect(remote.farEnds).toHaveLength(1);
  });
});
