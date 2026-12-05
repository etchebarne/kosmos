import { randomUUID } from "node:crypto";
import { mkdir, writeFile } from "node:fs/promises";
import { extname, join } from "node:path";
import type { ChatAttachment } from "@kosmos/contracts";

export interface AttachmentStore {
  /** Keeps bytes that have no path of their own, such as a pasted image, where agents can read them. */
  save(name: string, mediaType: string, base64: string): Promise<ChatAttachment>;
}

export function createAttachmentStore(dataDir: string): AttachmentStore {
  const directory = join(dataDir, "attachments");
  return {
    async save(name, mediaType, base64) {
      await mkdir(directory, { recursive: true });
      const path = join(directory, `${randomUUID()}${safeExtension(name)}`);
      await writeFile(path, Buffer.from(base64, "base64"), { mode: 0o600 });
      return { name, mediaType, path };
    },
  };
}

/** The name's extension when it's a plain one; the name itself never reaches the file system. */
export function safeExtension(name: string): string {
  const extension = extname(name).toLowerCase();
  return /^\.[a-z0-9]{1,10}$/.test(extension) ? extension : "";
}
