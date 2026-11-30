import type { z } from "zod";

export interface MethodContract<
  Name extends string = string,
  ParamsSchema extends z.ZodType = z.ZodType,
  ResultSchema extends z.ZodType = z.ZodType,
> {
  readonly name: Name;
  readonly params: ParamsSchema;
  readonly result: ResultSchema;
}

export type MethodRegistry = Readonly<Record<string, MethodContract>>;

export type MethodParams<Method extends MethodContract> = z.input<Method["params"]>;

export type MethodResult<Method extends MethodContract> = z.output<Method["result"]>;

export function defineMethod<
  const Name extends string,
  ParamsSchema extends z.ZodType,
  ResultSchema extends z.ZodType,
>(
  contract: MethodContract<Name, ParamsSchema, ResultSchema>,
): MethodContract<Name, ParamsSchema, ResultSchema> {
  return contract;
}
