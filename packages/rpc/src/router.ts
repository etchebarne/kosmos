import {
  RpcRequestSchema,
  type MethodContract,
  type MethodParams,
  type MethodRegistry,
  type MethodResult,
  type RpcRequest,
  type RpcResponse,
} from "@kosmos/contracts";
import { parseJson } from "./decode.ts";
import { rpcError } from "./error.ts";

export type Handler<Method extends MethodContract> = (
  params: MethodParams<Method>,
) => MethodResult<Method> | Promise<MethodResult<Method>>;

export type Handlers<Registry extends MethodRegistry> = {
  readonly [Name in keyof Registry]: Handler<Registry[Name]>;
};

export interface Router {
  handle(message: string): Promise<RpcResponse>;
}

export function createRouter<Registry extends MethodRegistry>(
  methods: Registry,
  handlers: Handlers<Registry>,
): Router {
  return {
    async handle(message) {
      const request = RpcRequestSchema.safeParse(parseJson(message));
      if (!request.success) {
        return { id: null, ok: false, error: rpcError("invalid_request", request.error.message) };
      }
      return dispatch(methods, handlers, request.data);
    },
  };
}

async function dispatch<Registry extends MethodRegistry>(
  methods: Registry,
  handlers: Handlers<Registry>,
  request: RpcRequest,
): Promise<RpcResponse> {
  const name = request.method as keyof Registry;
  const method = Object.hasOwn(methods, name) ? methods[name] : undefined;
  if (!method) {
    return { id: request.id, ok: false, error: rpcError("unknown_method", request.method) };
  }
  const params = method.params.safeParse(request.params);
  if (!params.success) {
    return { id: request.id, ok: false, error: rpcError("invalid_params", params.error.message) };
  }
  // The contract just validated params, so the handler's narrower signature holds.
  return invoke(handlers[name] as (params: unknown) => unknown, params.data, request.id);
}

async function invoke(
  handler: (params: unknown) => unknown,
  params: unknown,
  id: number,
): Promise<RpcResponse> {
  try {
    return { id, ok: true, result: await handler(params) };
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    return { id, ok: false, error: rpcError("internal", message) };
  }
}
