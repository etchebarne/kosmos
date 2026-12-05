import { applyWorkspacesChange, type Workspace, type WorkspacesChange, type WorkspacesSnapshot } from "@kosmos/contracts";
import { create } from "zustand";
import { onServerReturn, serverClient, serverConnection } from "../lib/server.ts";
import { useFolderPicker } from "./folder-picker-store.ts";

interface WorkspacesState {
  /** The server's last word with this window's unconfirmed changes laid over it. */
  readonly snapshot: WorkspacesSnapshot;
  /** False until the first answer, so an empty window doesn't offer to open a folder before it knows. */
  readonly loaded: boolean;
  load(): Promise<void>;
  /** Opens the folder as a workspace and switches to it; null when it isn't one. */
  open(path: string): Promise<Workspace | null>;
  /** Asks for a folder on the server's machine, with the OS dialog when that is this one, and opens what's picked. */
  pick(): Promise<Workspace | null>;
  /** Shows the change at once; the server's snapshot confirms it, or a reload puts things back. */
  change(change: WorkspacesChange): void;
}

const EMPTY: WorkspacesSnapshot = { workspaces: [], activePath: null };

let loading: Promise<void> | null = null;
let confirmed = EMPTY;
/** Sent and not yet answered; every change means the same applied twice, so one already in `confirmed` is harmless. */
const pending = new Set<WorkspacesChange>();

export const useWorkspaces = create<WorkspacesState>((set, get) => {
  const show = () => set({ snapshot: [...pending].reduce(applyWorkspacesChange, confirmed), loaded: true });
  const adopt = (snapshot: WorkspacesSnapshot) => {
    confirmed = snapshot;
    show();
  };
  const read = async () => adopt(await (await serverClient()).call("workspaces.get", {}));

  return {
    snapshot: EMPTY,
    loaded: false,
    load() {
      loading ??= (async () => {
        const client = await serverClient();
        client.on("workspaces.changed", adopt);
        onServerReturn(() => void read());
        await read();
      })();
      return loading;
    },
    async open(path) {
      try {
        return await (await serverClient()).call("workspaces.open", { path });
      } catch {
        return null;
      }
    },
    async pick() {
      const { remote } = await serverConnection();
      const path = await (remote ? useFolderPicker.getState().ask() : window.kosmos.pickFolder());
      return path ? get().open(path) : null;
    },
    change(change) {
      pending.add(change);
      show();
      void (async () => {
        try {
          // The server's snapshot arrives ahead of the answer, so by now `confirmed` holds the change.
          await (await serverClient()).call("workspaces.change", { change });
        } catch {
          await read().catch(() => undefined);
        } finally {
          pending.delete(change);
          show();
        }
      })();
    },
  };
});
