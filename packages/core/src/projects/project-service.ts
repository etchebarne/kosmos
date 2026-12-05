import { stat } from "node:fs/promises";
import { basename, resolve, sep } from "node:path";
import type { DatabaseSync } from "node:sqlite";
import type { Project, ServerEvent, ThreadProject } from "@kosmos/contracts";

export interface ProjectService {
  /** Most recently added first. */
  list(): Project[];
  add(path: string): Promise<Project>;
  remove(path: string): void;
  /** The added project holding `cwd`, the innermost when they nest. */
  containing(cwd: string): ThreadProject | null;
}

export interface ProjectServiceOptions {
  readonly db: DatabaseSync;
  readonly emit: (event: ServerEvent) => void;
  /** Called after the list changes, with the event already sent. */
  readonly changed?: () => void;
  readonly now?: () => number;
}

interface ProjectRow {
  path: string;
  name: string;
  added_at: number;
}

export function createProjectService(options: ProjectServiceOptions): ProjectService {
  const { db } = options;
  const now = options.now ?? Date.now;
  const select = db.prepare("SELECT path, name, added_at FROM projects ORDER BY added_at DESC, path");
  const insert = db.prepare("INSERT INTO projects (path, name, added_at) VALUES (?, ?, ?) ON CONFLICT (path) DO NOTHING");
  const remove = db.prepare("DELETE FROM projects WHERE path = ?");
  const read = () => (select.all() as unknown as ProjectRow[]).map((row) => ({ path: row.path, name: row.name, addedAt: row.added_at }));
  let projects = read();

  const publish = () => {
    projects = read();
    options.emit({ name: "projects.changed", payload: projects });
    options.changed?.();
  };

  return {
    list: () => projects,
    async add(path) {
      const folder = resolve(path);
      const info = await stat(folder).catch(() => null);
      if (!info?.isDirectory()) throw new Error(`${folder} isn't a folder on this machine.`);
      insert.run(folder, basename(folder) || folder, Math.trunc(now()));
      publish();
      return projects.find((project) => project.path === folder)!;
    },
    remove(path) {
      remove.run(path);
      publish();
    },
    containing: (cwd) => innermostProject(projects, cwd),
  };
}

export function innermostProject(projects: readonly Project[], cwd: string): ThreadProject | null {
  const holding = projects.filter((project) => cwd === project.path || cwd.startsWith(project.path.endsWith(sep) ? project.path : project.path + sep));
  const innermost = holding.toSorted((a, b) => b.path.length - a.path.length)[0];
  return innermost ? { path: innermost.path, name: innermost.name } : null;
}
