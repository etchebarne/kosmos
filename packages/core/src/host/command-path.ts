import { constants } from "node:fs";
import { access, realpath } from "node:fs/promises";
import { delimiter, join } from "node:path";

export interface ResolvedCommand {
  /** Where PATH lookup found it, e.g. a symlink in `~/.local/bin`. */
  readonly path: string;
  /** The file it ultimately points at; this reveals which installer owns it. */
  readonly realPath: string;
}

export async function resolveCommand(name: string, path: string): Promise<ResolvedCommand | null> {
  for (const directory of path.split(delimiter).filter(Boolean)) {
    const candidate = join(directory, name);
    if (await isExecutable(candidate)) return { path: candidate, realPath: await realpath(candidate) };
  }
  return null;
}

async function isExecutable(file: string): Promise<boolean> {
  try {
    await access(file, constants.X_OK);
    return true;
  } catch {
    return false;
  }
}
