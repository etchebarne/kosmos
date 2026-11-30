import type { RpcError, RpcErrorCode } from "@kosmos/contracts";

export class RpcCallError extends Error {
  readonly code: RpcErrorCode;

  constructor(error: RpcError) {
    super(error.message);
    this.name = "RpcCallError";
    this.code = error.code;
  }
}

export function rpcError(code: RpcErrorCode, message: string): RpcError {
  return { code, message };
}
