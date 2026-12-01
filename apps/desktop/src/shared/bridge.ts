/** Where the renderer reaches the server; handed over by the main process. */
export interface ServerConnection {
  readonly url: string;
}

/** The colors the window itself paints: behind the page, and the native window buttons. */
export interface WindowAppearance {
  /** What native menus and dialogs follow, and what the page's `prefers-color-scheme` reports. */
  readonly scheme: "system" | "light" | "dark";
  /** `#rrggbb` */
  readonly background: string;
  /** `#rrggbb` */
  readonly symbols: string;
}

/** The only surface the preload exposes to the renderer, as `window.kosmos`. */
export interface KosmosBridge {
  serverConnection(): Promise<ServerConnection>;
  setWindowAppearance(appearance: WindowAppearance): void;
}

export const IpcChannel = {
  serverConnection: "kosmos:server-connection",
  windowAppearance: "kosmos:window-appearance",
} as const;
