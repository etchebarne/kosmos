import { create } from "zustand";
import type { RemoteServer, ServerConnection } from "../../shared/bridge.ts";
import { followServerConnection, serverClient, serverConnection } from "../lib/server.ts";

interface ConnectionState {
  /** Null until the main process says where the server is. */
  readonly connection: ServerConnection | null;
  readonly connected: boolean;
  load(): Promise<void>;
  /** Moves the app to another server, or back to this machine with null. Resolves with why it couldn't; on success the page reloads. */
  choose(remote: RemoteServer | null): Promise<string | null>;
}

let loading: Promise<void> | null = null;

export const useConnection = create<ConnectionState>((set) => ({
  connection: null,
  connected: false,
  load() {
    loading ??= (async () => {
      set({ connection: await serverConnection() });
      void serverClient();
      followServerConnection((connected) => set({ connected }));
    })();
    return loading;
  },
  choose: (remote) => window.kosmos.chooseServer(remote),
}));

/** The server's address as a person would say it: no scheme, no token. */
export function serverHost(connection: ServerConnection): string {
  return new URL(connection.url).host;
}
