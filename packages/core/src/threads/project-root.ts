import { readFile, stat } from "node:fs/promises";
import { homedir, tmpdir } from "node:os";
import { basename, dirname, isAbsolute, join, resolve } from "node:path";
import type { ThreadProject } from "@kosmos/contracts";

/**
 * Places directories in projects: the git checkout holding them, with a linked worktree counted
 * under its main checkout. Read from `.git` itself, no git process. Answers are kept, since many
 * threads share a directory.
 */
export function createProjectResolver(home = homedir(), temp = tmpdir()) {
  const known = new Map<string, Promise<ThreadProject | null>>();
  return (cwd: string): Promise<ThreadProject | null> => {
    let project = known.get(cwd);
    if (!project) {
      project = resolveProject(cwd, home, temp);
      known.set(cwd, project);
    }
    return project;
  };
}

async function resolveProject(cwd: string, home: string, temp: string): Promise<ThreadProject | null> {
  if (!isAbsolute(cwd)) return null;
  const root = (await checkoutRoot(cwd)) ?? ((await isDirectory(cwd)) ? cwd : null);
  if (root === null || isOutsideProjects(root, home, temp)) return null;
  return { path: root, name: basename(root) };
}

/**
 * Folders that hold work without being a project of their own: home, temp, downloads, and scratch
 * folders tools keep under a hidden folder in home (their worktrees resolve to the main checkout first).
 */
function isOutsideProjects(path: string, home: string, temp: string): boolean {
  if (path === home || path === "/" || path === temp || path.startsWith(`${temp}/`)) return true;
  if (path.startsWith(`${home}/.`)) return true;
  return [join(home, "Downloads"), join(home, "Documents", "Codex")].some(
    (parent) => path === parent || path.startsWith(`${parent}/`),
  );
}

/** The main checkout of the repository holding `directory`, or null outside git. */
async function checkoutRoot(directory: string): Promise<string | null> {
  for (let current = directory; ; current = dirname(current)) {
    const dotGit = join(current, ".git");
    const info = await stat(dotGit).catch(() => null);
    if (info?.isDirectory()) return current;
    if (info?.isFile()) return (await mainCheckoutOf(dotGit, current)) ?? current;
    if (dirname(current) === current) return null;
  }
}

/** A worktree's `.git` file points at `<main>/.git/worktrees/<name>`; its `commondir` leads back to `<main>/.git`. */
async function mainCheckoutOf(gitFile: string, worktree: string): Promise<string | null> {
  const pointer = /^gitdir:\s*(.+)$/m.exec(await readFile(gitFile, "utf8").catch(() => ""))?.[1]?.trim();
  if (!pointer) return null;
  const gitDir = resolve(worktree, pointer);
  const common = (await readFile(join(gitDir, "commondir"), "utf8").catch(() => "")).trim();
  if (!common) return null;
  const commonDir = resolve(gitDir, common);
  return basename(commonDir) === ".git" ? dirname(commonDir) : null;
}

async function isDirectory(path: string): Promise<boolean> {
  return (await stat(path).catch(() => null))?.isDirectory() ?? false;
}
