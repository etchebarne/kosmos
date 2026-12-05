/** Where the renderer reaches the server; handed over by the main process. */
export interface ServerConnection {
  readonly url: string;
  /** Whether the server runs on another machine, where this one's folder dialog and file paths mean nothing. */
  readonly remote: boolean;
}

/** A standing server on another machine, as the user names it. */
export interface RemoteServer {
  /** `host`, `host:port` or a full `wss://` address. */
  readonly address: string;
  readonly token: string;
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
  /**
   * Moves the app to a standing server, or back to this machine with null. Resolves with why it
   * couldn't; on success the page reloads on the new server.
   */
  chooseServer(remote: RemoteServer | null): Promise<string | null>;
  setWindowAppearance(appearance: WindowAppearance): void;
  /** The native folder dialog; null when it's dismissed. */
  pickFolder(): Promise<string | null>;
  /** Where a file picked or dropped into the page lives on disk; empty for one that has no path, such as a pasted image. */
  pathForFile(file: File): string;
}

export const IpcChannel = {
  serverConnection: "kosmos:server-connection",
  chooseServer: "kosmos:choose-server",
  windowAppearance: "kosmos:window-appearance",
  pickFolder: "kosmos:pick-folder",
} as const;
