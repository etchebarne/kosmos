import { open } from "node:fs/promises";

/** The first `bytes` of a file, as text; a cut-off last line is the caller's to drop. */
export async function readHead(path: string, bytes: number): Promise<string> {
  return readWindow(path, 0, bytes);
}

/** The last `bytes` of a file, as text; a cut-off first line is the caller's to drop. */
export async function readTail(path: string, bytes: number, size: number): Promise<string> {
  return readWindow(path, Math.max(0, size - bytes), bytes);
}

async function readWindow(path: string, position: number, bytes: number): Promise<string> {
  const file = await open(path, "r");
  try {
    const buffer = Buffer.alloc(bytes);
    const { bytesRead } = await file.read(buffer, 0, bytes, position);
    return buffer.subarray(0, bytesRead).toString("utf8");
  } finally {
    await file.close();
  }
}
