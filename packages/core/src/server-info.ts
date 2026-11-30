import type { ServerInfo } from "@kosmos/contracts";

export interface ServerInfoOptions {
  readonly version: string;
  readonly startedAt: Date;
}

export function describeServer(options: ServerInfoOptions): ServerInfo {
  return { version: options.version, startedAt: options.startedAt.toISOString() };
}
