import type { z } from "zod";

export interface EventContract<
  Name extends string = string,
  PayloadSchema extends z.ZodType = z.ZodType,
> {
  readonly name: Name;
  readonly payload: PayloadSchema;
}

export type EventRegistry = Readonly<Record<string, EventContract>>;

export type EventPayload<Event extends EventContract> = z.output<Event["payload"]>;

export function defineEvent<const Name extends string, PayloadSchema extends z.ZodType>(
  contract: EventContract<Name, PayloadSchema>,
): EventContract<Name, PayloadSchema> {
  return contract;
}
