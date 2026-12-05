import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import type { ServerEvent } from "@kosmos/contracts";
import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { createAppState } from "../src/storage/app-state.ts";
import { migrate, migrations } from "../src/storage/migrations.ts";
import { createWorkspaceService, innermostWorkspace } from "../src/workspaces/workspace-service.ts";
import { createWorkspaceStorage } from "../src/workspaces/workspace-storage.ts";

let directory: string;
beforeAll(async () => void (directory = await mkdtemp(join(tmpdir(), "kosmos-workspaces-"))));
afterAll(() => rm(directory, { recursive: true, force: true }));

function service(db: DatabaseSync, events: ServerEvent[] = [], foldersChanged = () => undefined) {
  return createWorkspaceService({ storage: createWorkspaceStorage(db, createAppState(db)), emit: (event) => events.push(event), foldersChanged });
}

function database(): DatabaseSync {
  const db = new DatabaseSync(":memory:");
  migrate(db);
  return db;
}

describe("workspaces", () => {
  test("a folder opens once, with one pane ready for a new thread, and is switched to", async () => {
    const db = database();
    let changed = 0;
    const workspaces = service(db, [], () => void changed++);
    const opened = await workspaces.open(`${directory}/`);
    expect(opened).toMatchObject({ path: directory, name: directory.split("/").at(-1), layout: { root: { kind: "pane", tabs: [{ kind: "newThread" }] } } });
    await workspaces.open(directory);
    expect(workspaces.snapshot()).toMatchObject({ workspaces: [{ path: directory }], activePath: directory });
    expect(changed).toBe(1);
    await expect(workspaces.open(join(directory, "missing"))).rejects.toThrow("isn't a folder");
  });

  test("layouts, order and the active workspace survive a restart", async () => {
    const db = database();
    const first = service(db);
    const other = await mkdtemp(join(directory, "other-"));
    await first.open(directory);
    const { layout } = await first.open(other);
    first.change({ type: "edit", path: other, edit: { type: "open", tab: { id: "t", kind: "thread", threadId: "claude:1" }, paneId: null } });
    first.change({ type: "move", path: other, index: 0 });
    first.change({ type: "activate", path: directory });
    const again = service(db).snapshot();
    expect(again.workspaces.map((workspace) => workspace.path)).toEqual([other, directory]);
    expect(again.activePath).toBe(directory);
    expect(again.workspaces[0]!.layout.root).toMatchObject({ id: layout.activePaneId, activeTabId: "t" });
  });

  test("every change is told to clients; one that changes nothing isn't", async () => {
    const events: ServerEvent[] = [];
    const workspaces = service(database(), events);
    await workspaces.open(directory);
    const told = events.length;
    workspaces.change({ type: "activate", path: "/nowhere" });
    expect(events).toHaveLength(told);
    workspaces.change({ type: "close", path: directory });
    expect(events.at(-1)).toEqual({ name: "workspaces.changed", payload: { workspaces: [], activePath: null } });
  });

  test("a stored layout that no longer fits starts fresh", () => {
    const db = database();
    db.prepare("INSERT INTO workspaces (path, name, position, layout) VALUES (?, ?, ?, ?)").run("/w", "w", 0, '{"root":"broken"}');
    expect(service(db).snapshot().workspaces[0]!.layout.root).toMatchObject({ kind: "pane", tabs: [{ kind: "newThread" }] });
  });

  test("projects added before workspaces become workspaces, newest first", () => {
    const db = new DatabaseSync(":memory:");
    const projectsAt = migrations.findIndex((sql) => sql.includes("CREATE TABLE projects")) + 1;
    migrate(db, migrations.slice(0, projectsAt));
    const add = db.prepare("INSERT INTO projects (path, name, added_at) VALUES (?, ?, ?)");
    add.run("/old", "old", 1);
    add.run("/new", "new", 2);
    migrate(db);
    expect(service(db).snapshot()).toMatchObject({ workspaces: [{ path: "/new" }, { path: "/old" }], activePath: "/new" });
  });

  test("the innermost workspace holds a folder, and a sibling with a shared prefix doesn't", () => {
    const workspaces = [
      { path: "/work", name: "work" },
      { path: "/work/app", name: "app" },
    ];
    expect(innermostWorkspace(workspaces, "/work/app/src")?.name).toBe("app");
    expect(innermostWorkspace(workspaces, "/work/application")?.name).toBe("work");
    expect(innermostWorkspace(workspaces, "/workshop")).toBeNull();
  });
});
