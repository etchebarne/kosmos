import type { Dirent } from "node:fs";
import { readdir, stat } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import type { FolderListing } from "@kosmos/contracts";

/** The folders in `path`, by name. A client on another machine picks a project from these, since its own folder dialog shows the wrong disk. */
export async function listFolders(path: string): Promise<FolderListing> {
  const folder = resolve(path);
  const entries = await readdir(folder, { withFileTypes: true }).catch(() => {
    throw new Error(`${folder} isn't a folder that can be read on this machine.`);
  });
  const shown = entries.filter((entry) => !entry.name.startsWith("."));
  const names = (await Promise.all(shown.map((entry) => folderName(folder, entry)))).filter((name) => name !== null);
  return {
    path: folder,
    parent: dirname(folder) === folder ? null : dirname(folder),
    folders: names.toSorted((a, b) => a.localeCompare(b)).map((name) => ({ name, path: join(folder, name) })),
  };
}

/** The entry's name if it is a folder, following a link to one. */
async function folderName(folder: string, entry: Dirent): Promise<string | null> {
  if (entry.isDirectory()) return entry.name;
  if (!entry.isSymbolicLink()) return null;
  const target = await stat(join(folder, entry.name)).catch(() => null);
  return target?.isDirectory() ? entry.name : null;
}
