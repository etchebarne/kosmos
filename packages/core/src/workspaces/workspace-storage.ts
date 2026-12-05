import { randomUUID } from "node:crypto";
import type { DatabaseSync } from "node:sqlite";
import { type Layout, LayoutSchema, singlePaneLayout, type WorkspacesSnapshot } from "@kosmos/contracts";
import type { AppState } from "../storage/app-state.ts";
import { transaction } from "../storage/transaction.ts";

const ACTIVE_KEY = "workspaces.active";

/** Where the workspaces and their layouts are kept between runs. */
export interface WorkspaceStorage {
  load(): WorkspacesSnapshot;
  /** Replaces what's stored with the snapshot, all or nothing. */
  save(snapshot: WorkspacesSnapshot): void;
}

interface WorkspaceRow {
  path: string;
  name: string;
  layout: string | null;
}

export function createWorkspaceStorage(db: DatabaseSync, appState: AppState): WorkspaceStorage {
  const select = db.prepare("SELECT path, name, layout FROM workspaces ORDER BY position");
  const clear = db.prepare("DELETE FROM workspaces");
  const insert = db.prepare("INSERT INTO workspaces (path, name, position, layout) VALUES (?, ?, ?, ?)");
  return {
    load() {
      const rows = select.all() as unknown as WorkspaceRow[];
      const workspaces = rows.map((row) => ({ path: row.path, name: row.name, layout: storedLayout(row.layout) }));
      const active = appState.get(ACTIVE_KEY);
      const activePath = workspaces.some((workspace) => workspace.path === active) ? active : (workspaces[0]?.path ?? null);
      return { workspaces, activePath };
    },
    save(snapshot) {
      transaction(db, () => {
        clear.run();
        snapshot.workspaces.forEach((workspace, position) => insert.run(workspace.path, workspace.name, position, JSON.stringify(workspace.layout)));
        appState.set(ACTIVE_KEY, snapshot.activePath ?? "");
      });
    },
  };
}

/** The layout a workspace opens with: one pane, ready to start a thread. */
export function freshLayout(): Layout {
  return singlePaneLayout(randomUUID(), { id: randomUUID(), kind: "newThread" });
}

/** A stored layout that no longer fits the schema starts fresh rather than failing the rest. */
function storedLayout(json: string | null): Layout {
  if (json === null) return freshLayout();
  try {
    const parsed = LayoutSchema.safeParse(JSON.parse(json));
    return parsed.success ? parsed.data : freshLayout();
  } catch {
    return freshLayout();
  }
}
