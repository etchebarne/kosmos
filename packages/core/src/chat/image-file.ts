import { readFile, stat } from "node:fs/promises";
import { homedir } from "node:os";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { imageType } from "./image-type.ts";

/** A bigger file isn't sent to be drawn in a conversation. */
export const MAX_IMAGE_BYTES = 24 * 1024 * 1024;

export interface ImageFile {
  readonly mediaType: string;
  /** Base64. */
  readonly data: string;
}

const SCHEME = /^[a-z][a-z0-9+.-]+:/i;

/**
 * The file a conversation means by `source`: an absolute path, one from the home folder or the
 * thread's own, or a `file:` URL. Null for anything that isn't on this machine.
 */
export function imagePath(cwd: string, source: string): string | null {
  if (source.startsWith("file:")) return fileUrlPath(source);
  if (source === "" || SCHEME.test(source)) return null;
  if (source.startsWith("~/")) return resolve(homedir(), source.slice(2));
  return resolve(cwd, source);
}

function fileUrlPath(url: string): string | null {
  try {
    return fileURLToPath(url);
  } catch {
    return null;
  }
}

/** Markdown may write a path as a URL would, its spaces and the like escaped; the path as written comes first. */
function candidatePaths(cwd: string, source: string): string[] {
  const written = imagePath(cwd, source);
  const unescaped = imagePath(cwd, unescapedSource(source));
  return [...new Set([written, unescaped].filter((path): path is string => path !== null))];
}

function unescapedSource(source: string): string {
  try {
    return decodeURIComponent(source);
  } catch {
    return source;
  }
}

async function readImage(path: string): Promise<ImageFile | null> {
  const found = await stat(path).catch(() => null);
  if (!found?.isFile()) return null;
  if (found.size > MAX_IMAGE_BYTES) throw new Error("That picture is too big to show here.");
  const bytes = await readFile(path);
  const type = imageType(bytes);
  if (!type) throw new Error("That file isn't a picture.");
  return { mediaType: type.mediaType, data: bytes.toString("base64") };
}

/** Reads the picture a conversation in `cwd` shows as `source`. Only a file that is a picture is read out. */
export async function readImageFile(cwd: string, source: string): Promise<ImageFile> {
  const paths = candidatePaths(cwd, source);
  if (paths.length === 0) throw new Error("Only pictures on this machine can be shown.");
  for (const path of paths) {
    const image = await readImage(path);
    if (image) return image;
  }
  throw new Error("That picture is no longer there.");
}
