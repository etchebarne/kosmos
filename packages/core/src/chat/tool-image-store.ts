import { createHash } from "node:crypto";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { ChatItem } from "@kosmos/contracts";
import { imageType } from "./image-type.ts";

const INLINE = /^data:[^;,]*;base64,/;

/**
 * A picture a tool call returned, as an adapter hands it on: its bytes in the place of the path it
 * will have. It never leaves core like this; the store gives it a file first.
 */
export function inlineImage(mediaType: string, base64: string): string {
  return `data:${mediaType};base64,${base64}`;
}

export interface ToolImageStore {
  /** The item with every picture it carries inline kept as a file and named by its path. */
  keep(item: ChatItem): ChatItem;
}

/** `kept` is the path an inline picture is given, or null when it gets none. */
function storeKeeping(kept: (bytes: Buffer) => string | null): ToolImageStore {
  const path = (image: string) => (INLINE.test(image) ? kept(Buffer.from(image.slice(image.indexOf(",") + 1), "base64")) : image);
  return {
    keep(item) {
      if (item.kind !== "tool" || !item.images.some((image) => INLINE.test(image))) return item;
      return { ...item, images: item.images.map(path).filter((saved): saved is string => saved !== null) };
    },
  };
}

/** For a chat with nowhere to keep pictures: the ones tools return are left out. */
export const forgetfulImageStore: ToolImageStore = storeKeeping(() => null);

/**
 * Keeps the pictures tool calls return, which exist nowhere but in the agent's history, as files a
 * conversation can point at. A file is named by what it holds, so reading a history again keeps
 * nothing twice; bytes that aren't a picture, whatever the tool called them, are left out.
 */
export function createToolImageStore(dataDir: string): ToolImageStore {
  const directory = join(dataDir, "tool-images");
  const save = (bytes: Buffer, extension: string): string => {
    const path = join(directory, `${createHash("sha256").update(bytes).digest("hex")}${extension}`);
    if (existsSync(path)) return path;
    mkdirSync(directory, { recursive: true });
    writeFileSync(path, bytes, { mode: 0o600 });
    return path;
  };
  return storeKeeping((bytes) => {
    const type = imageType(bytes);
    return type ? save(bytes, type.extension) : null;
  });
}
