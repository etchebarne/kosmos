import { stat } from "node:fs/promises";
import { basename, resolve, sep } from "node:path";
import {
  applyWorkspacesChange,
  type ServerEvent,
  type ThreadProject,
  type Workspace,
  type WorkspacesChange,
  type WorkspacesSnapshot,
} from "@kosmos/contracts";
import { freshLayout, type WorkspaceStorage } from "./workspace-storage.ts";

export interface WorkspaceService {
  snapshot(): WorkspacesSnapshot;
  /** Opens the folder as a workspace, at the end, and switches to it; one already open is only switched to. */
  open(path: string): Promise<Workspace>;
  change(change: WorkspacesChange): void;
  /** The workspace folder holding `cwd`, the innermost when they nest. */
  containing(cwd: string): ThreadProject | null;
}

export interface WorkspaceServiceOptions {
  readonly storage: WorkspaceStorage;
  readonly emit: (event: ServerEvent) => void;
  /** Called once the set of folders changed, with the event already sent. */
  readonly foldersChanged?: () => void;
}

export function createWorkspaceService(options: WorkspaceServiceOptions): WorkspaceService {
  const { storage } = options;
  let snapshot = storage.load();

  const commit = (next: WorkspacesSnapshot) => {
    if (next === snapshot) return;
    const folders = next.workspaces.length !== snapshot.workspaces.length;
    storage.save(next);
    snapshot = next;
    options.emit({ name: "workspaces.changed", payload: snapshot });
    if (folders) options.foldersChanged?.();
  };

  return {
    snapshot: () => snapshot,
    async open(path) {
      const folder = resolve(path);
      const info = await stat(folder).catch(() => null);
      if (!info?.isDirectory()) throw new Error(`${folder} isn't a folder on this machine.`);
      const open = snapshot.workspaces.find((workspace) => workspace.path === folder);
      const workspace = open ?? { path: folder, name: basename(folder) || folder, layout: freshLayout() };
      commit({ workspaces: open ? snapshot.workspaces : [...snapshot.workspaces, workspace], activePath: folder });
      return workspace;
    },
    change: (change) => commit(applyWorkspacesChange(snapshot, change)),
    containing: (cwd) => innermostWorkspace(snapshot.workspaces, cwd),
  };
}

export function innermostWorkspace(workspaces: readonly Pick<Workspace, "path" | "name">[], cwd: string): ThreadProject | null {
  const holding = workspaces.filter((workspace) => cwd === workspace.path || cwd.startsWith(workspace.path.endsWith(sep) ? workspace.path : workspace.path + sep));
  const innermost = holding.toSorted((a, b) => b.path.length - a.path.length)[0];
  return innermost ? { path: innermost.path, name: innermost.name } : null;
}
