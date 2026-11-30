/** Where the renderer reaches the server; handed over by the main process. */
export interface ServerConnection {
  readonly url: string;
}

/** The only surface the preload exposes to the renderer, as `window.kosmos`. */
export interface KosmosBridge {
  serverConnection(): Promise<ServerConnection>;
}

export const IpcChannel = {
  serverConnection: "kosmos:server-connection",
} as const;
