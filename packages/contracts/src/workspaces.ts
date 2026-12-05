import { z } from "zod";
import { defineEvent } from "./event.ts";
import { applyLayoutEdit, LayoutEditSchema, LayoutSchema } from "./layout.ts";
import { defineMethod } from "./method.ts";

/** A folder to work in, and how its tabs were left. */
export const WorkspaceSchema = z.object({
  path: z.string(),
  name: z.string(),
  layout: LayoutSchema,
});
export type Workspace = z.infer<typeof WorkspaceSchema>;

export const WorkspacesSnapshotSchema = z.object({
  /** In the order of their tabs. */
  workspaces: z.array(WorkspaceSchema),
  /** Null only while there are none. */
  activePath: z.string().nullable(),
});
export type WorkspacesSnapshot = z.infer<typeof WorkspacesSnapshotSchema>;

/**
 * One change to the workspaces that needs nothing from the disk, so a client can make it at once and
 * let the server's snapshot confirm it. Like layout edits, each is the same applied once or twice.
 */
export const WorkspacesChangeSchema = z.discriminatedUnion("type", [
  z.object({ type: z.literal("activate"), path: z.string() }),
  z.object({ type: z.literal("move"), path: z.string(), index: z.number().int().nonnegative() }),
  /** Forgets the workspace and its tabs; the folder and its threads stay. */
  z.object({ type: z.literal("close"), path: z.string() }),
  z.object({ type: z.literal("edit"), path: z.string(), edit: LayoutEditSchema }),
]);
export type WorkspacesChange = z.infer<typeof WorkspacesChangeSchema>;

export const workspacesGet = defineMethod({ name: "workspaces.get", params: z.object({}), result: WorkspacesSnapshotSchema });

/** Opens a folder on the server's machine as a workspace and switches to it; one already open is switched to. */
export const workspacesOpen = defineMethod({
  name: "workspaces.open",
  params: z.object({ path: z.string().min(1) }),
  result: WorkspaceSchema,
});

export const workspacesChange = defineMethod({
  name: "workspaces.change",
  params: z.object({ change: WorkspacesChangeSchema }),
  result: z.object({}),
});

export const workspacesChanged = defineEvent({ name: "workspaces.changed", payload: WorkspacesSnapshotSchema });

/** The snapshot with the change applied; the single definition of what each change means. */
export function applyWorkspacesChange(snapshot: WorkspacesSnapshot, change: WorkspacesChange): WorkspacesSnapshot {
  const index = snapshot.workspaces.findIndex((workspace) => workspace.path === change.path);
  if (index === -1) return snapshot;
  switch (change.type) {
    case "activate":
      return { ...snapshot, activePath: change.path };
    case "move":
      return { ...snapshot, workspaces: snapshot.workspaces.toSpliced(index, 1).toSpliced(change.index, 0, snapshot.workspaces[index]!) };
    case "close":
      return closeWorkspace(snapshot, index);
    case "edit": {
      const workspace = snapshot.workspaces[index]!;
      return { ...snapshot, workspaces: snapshot.workspaces.with(index, { ...workspace, layout: applyLayoutEdit(workspace.layout, change.edit) }) };
    }
  }
}

/** Without the workspace at `index`; the one beside it takes over if it was active, the one after first. */
function closeWorkspace(snapshot: WorkspacesSnapshot, index: number): WorkspacesSnapshot {
  const workspaces = snapshot.workspaces.toSpliced(index, 1);
  if (snapshot.activePath !== snapshot.workspaces[index]!.path) return { ...snapshot, workspaces };
  return { workspaces, activePath: (workspaces[index] ?? workspaces[index - 1])?.path ?? null };
}

/** The workspace in view. */
export function activeWorkspace(snapshot: WorkspacesSnapshot): Workspace | undefined {
  return snapshot.workspaces.find((workspace) => workspace.path === snapshot.activePath);
}
