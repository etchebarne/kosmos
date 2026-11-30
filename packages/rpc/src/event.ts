import type { RpcEvent } from "@kosmos/contracts";

export function encodeEvent(name: string, payload: unknown): string {
  const event: RpcEvent = { event: name, payload };
  return JSON.stringify(event);
}
