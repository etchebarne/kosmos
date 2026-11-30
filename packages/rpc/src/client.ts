import {
  RpcEventSchema,
  RpcResponseSchema,
  type EventContract,
  type EventPayload,
  type EventRegistry,
  type MethodContract,
  type MethodParams,
  type MethodRegistry,
  type MethodResult,
  type RpcEvent,
  type RpcResponse,
} from "@kosmos/contracts";
import { parseJson } from "./decode.ts";
import { RpcCallError } from "./error.ts";
import type { Transport } from "./transport.ts";

export interface Contracts<Methods extends MethodRegistry, Events extends EventRegistry> {
  readonly methods: Methods;
  readonly events: Events;
}

export interface Client<Methods extends MethodRegistry, Events extends EventRegistry> {
  call<Name extends keyof Methods & string>(
    name: Name,
    params: MethodParams<Methods[Name]>,
  ): Promise<MethodResult<Methods[Name]>>;
  on<Name extends keyof Events & string>(
    name: Name,
    listener: (payload: EventPayload<Events[Name]>) => void,
  ): () => void;
  close(): void;
}

interface PendingCall {
  resolve(response: RpcResponse): void;
  reject(error: Error): void;
}

type Listener = (payload: unknown) => void;

export function createClient<Methods extends MethodRegistry, Events extends EventRegistry>(
  contracts: Contracts<Methods, Events>,
  transport: Transport,
): Client<Methods, Events> {
  const pending = new Map<number, PendingCall>();
  const listeners = new Map<string, Set<Listener>>();
  let nextId = 0;
  const unsubscribeMessage = transport.onMessage((message) =>
    route(message, pending, contracts.events, listeners),
  );
  const unsubscribeClose = transport.onClose(() => rejectAll(pending));

  return {
    async call(name, params) {
      const id = nextId++;
      const response = new Promise<RpcResponse>((resolve, reject) =>
        pending.set(id, { resolve, reject }),
      );
      transport.send(JSON.stringify({ id, method: name, params }));
      return unwrap(contracts.methods, name, await response);
    },
    on(name, listener) {
      const set = listeners.get(name) ?? new Set();
      listeners.set(name, set);
      set.add(listener as Listener);
      return () => set.delete(listener as Listener);
    },
    close() {
      unsubscribeMessage();
      unsubscribeClose();
      rejectAll(pending);
      transport.close();
    },
  };
}

function route(
  message: string,
  pending: Map<number, PendingCall>,
  events: EventRegistry,
  listeners: Map<string, Set<Listener>>,
): void {
  const decoded = parseJson(message);
  const event = RpcEventSchema.safeParse(decoded);
  if (event.success) return emit(event.data, events, listeners);
  settle(decoded, pending);
}

function emit(event: RpcEvent, events: EventRegistry, listeners: Map<string, Set<Listener>>): void {
  const contract: EventContract | undefined = Object.hasOwn(events, event.event)
    ? events[event.event]
    : undefined;
  const payload = contract?.payload.safeParse(event.payload);
  if (!payload?.success) return;
  for (const listener of listeners.get(event.event) ?? []) listener(payload.data);
}

function settle(decoded: unknown, pending: Map<number, PendingCall>): void {
  const response = RpcResponseSchema.safeParse(decoded);
  if (!response.success || response.data.id === null) return;
  pending.get(response.data.id)?.resolve(response.data);
  pending.delete(response.data.id);
}

function rejectAll(pending: Map<number, PendingCall>): void {
  for (const call of pending.values()) call.reject(new Error("connection closed"));
  pending.clear();
}

function unwrap<Methods extends MethodRegistry, Name extends keyof Methods>(
  methods: Methods,
  name: Name,
  response: RpcResponse,
): MethodResult<Methods[Name]> {
  if (!response.ok) throw new RpcCallError(response.error);
  const method: MethodContract | undefined = methods[name];
  if (!method) throw new RpcCallError({ code: "unknown_method", message: String(name) });
  return method.result.parse(response.result) as MethodResult<Methods[Name]>;
}
