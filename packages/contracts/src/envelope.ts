import { z } from "zod";

export const RpcRequestSchema = z.object({
  id: z.number().int().nonnegative(),
  method: z.string().min(1),
  params: z.unknown(),
});
export type RpcRequest = z.infer<typeof RpcRequestSchema>;

export const RpcErrorCodeSchema = z.enum([
  "invalid_request",
  "unknown_method",
  "invalid_params",
  "internal",
]);
export type RpcErrorCode = z.infer<typeof RpcErrorCodeSchema>;

export const RpcErrorSchema = z.object({
  code: RpcErrorCodeSchema,
  message: z.string(),
});
export type RpcError = z.infer<typeof RpcErrorSchema>;

export const RpcResponseSchema = z.discriminatedUnion("ok", [
  z.object({ id: z.number().int().nonnegative(), ok: z.literal(true), result: z.unknown() }),
  z.object({ id: z.number().int().nonnegative().nullable(), ok: z.literal(false), error: RpcErrorSchema }),
]);
export type RpcResponse = z.infer<typeof RpcResponseSchema>;

/** Pushed by the server without a request; told apart from responses by `event`. */
export const RpcEventSchema = z.object({
  event: z.string().min(1),
  payload: z.unknown(),
});
export type RpcEvent = z.infer<typeof RpcEventSchema>;
