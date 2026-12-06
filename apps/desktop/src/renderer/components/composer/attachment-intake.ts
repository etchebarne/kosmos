import { isImage } from "../../lib/attachment-reference.ts";
import type { DraftAttachment } from "../../stores/drafts-store.ts";
import { serverClient, serverConnection } from "../../lib/server.ts";

/**
 * Turns picked, dropped or pasted files into attachments. A file on a disk the server shares is used
 * where it is; one without a path (a pasted screenshot), or on a machine the server can't see, is
 * handed to the server to keep.
 */
export function intakeFiles(files: readonly File[], names: readonly string[]): Promise<DraftAttachment[]> {
  return Promise.all(files.map((file, index) => intakeFile(file, names[index] ?? fileName(file))));
}

export function fileName(file: File): string {
  return file.name || "pasted";
}

export function fileMediaType(file: File): string {
  return file.type || "application/octet-stream";
}

/** Text pasted at this size or more is attached as a file rather than poured into the prompt. */
export const LARGE_PASTE_CHARS = 32 * 1024;

export function pastedTextFile(text: string): File {
  return new File([text], "pasted-text.txt", { type: "text/plain" });
}

async function intakeFile(file: File, name: string): Promise<DraftAttachment> {
  const mediaType = fileMediaType(file);
  const previewUrl = isImage({ mediaType }) ? URL.createObjectURL(file) : null;
  const { remote } = await serverConnection();
  const path = remote ? "" : window.kosmos.pathForFile(file);
  const shown = { previewUrl, size: file.size, inline: true };
  if (path) return { name, mediaType, path, ...shown };
  const client = await serverClient();
  const saved = await client.call("attachments.save", { name, mediaType, data: await base64Of(file) });
  return { ...saved, ...shown };
}

async function base64Of(file: File): Promise<string> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  let binary = "";
  // In chunks: one call per byte is slow, and one call for all of them overflows the stack.
  for (let offset = 0; offset < bytes.length; offset += 0x8000) binary += String.fromCharCode(...bytes.subarray(offset, offset + 0x8000));
  return btoa(binary);
}
