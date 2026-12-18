import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import type { ChatItem, ToolItem } from "@kosmos/contracts";
import { afterEach, beforeEach, describe, expect, test } from "vitest";
import { mergeToolCall, newToolItem } from "../src/chat/acp/acp-tool-call.ts";
import { createClaudeTranscript } from "../src/chat/claude/claude-transcript.ts";
import { codexChatItem } from "../src/chat/codex/codex-items.ts";
import { collectItems } from "../src/chat/collected-items.ts";
import { MAX_IMAGE_BYTES, readImageFile } from "../src/chat/image-file.ts";
import { createToolImageStore, forgetfulImageStore, inlineImage } from "../src/chat/tool-image-store.ts";

const PNG = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==", "base64");
const PNG_INLINE = inlineImage("image/png", PNG.toString("base64"));

let folder: string;

beforeEach(async () => {
  folder = await mkdtemp(join(tmpdir(), "kosmos-images-"));
});

afterEach(() => rm(folder, { recursive: true, force: true }));

function tool(images: string[]): ToolItem {
  return { kind: "tool", id: "t", createdAt: 0, tool: "read", name: "Read", title: "shot.png", status: "completed", input: null, output: null, images, diffs: [], exitCode: null, parentId: null };
}

function imagesOf(item: ChatItem | null | undefined): string[] {
  return item?.kind === "tool" ? item.images : [];
}

describe("reading a picture for a conversation", () => {
  test("a picture is read by its absolute path, its path in the thread's folder, and its file URL", async () => {
    const path = join(folder, "my shot.png");
    await writeFile(path, PNG);
    const read = { mediaType: "image/png", data: PNG.toString("base64") };
    expect(await readImageFile("/elsewhere", path)).toEqual(read);
    expect(await readImageFile(folder, "my shot.png")).toEqual(read);
    expect(await readImageFile(folder, "./my%20shot.png")).toEqual(read);
    expect(await readImageFile("/elsewhere", pathToFileURL(path).href)).toEqual(read);
  });

  test("a file named as its escaped self wins over the unescaped reading of it", async () => {
    await writeFile(join(folder, "a%20b.png"), PNG);
    expect((await readImageFile(folder, "a%20b.png")).mediaType).toBe("image/png");
  });

  test("a file that isn't a picture is never read out, whatever it's called", async () => {
    await writeFile(join(folder, "secrets.png"), "API_KEY=hunter2");
    await writeFile(join(folder, "page.svg"), "<svg xmlns='http://www.w3.org/2000/svg'/>");
    await expect(readImageFile(folder, "secrets.png")).rejects.toThrow("isn't a picture");
    await expect(readImageFile(folder, "page.svg")).rejects.toThrow("isn't a picture");
  });

  test("nothing off this machine is fetched, and nothing that isn't a file is read", async () => {
    await expect(readImageFile(folder, "https://example.com/a.png")).rejects.toThrow("on this machine");
    await expect(readImageFile(folder, PNG_INLINE)).rejects.toThrow("on this machine");
    await expect(readImageFile(folder, "")).rejects.toThrow("on this machine");
    await expect(readImageFile(folder, ".")).rejects.toThrow("no longer there");
    await expect(readImageFile(folder, "missing.png")).rejects.toThrow("no longer there");
  });

  test("a picture too big to send is refused before it's read", async () => {
    const path = join(folder, "huge.png");
    await writeFile(path, Buffer.concat([PNG, Buffer.alloc(MAX_IMAGE_BYTES)]));
    await expect(readImageFile(folder, path)).rejects.toThrow("too big");
  });
});

describe("the pictures tool calls return", () => {
  test("an inline picture becomes a file named by what it holds, once", async () => {
    const store = createToolImageStore(folder);
    const [first] = imagesOf(store.keep(tool([PNG_INLINE])));
    const [again, path] = imagesOf(store.keep(tool([PNG_INLINE, "/already/a/path.png"])));
    expect(first).toBe(again);
    expect(path).toBe("/already/a/path.png");
    expect(await readFile(first!)).toEqual(PNG);
    expect(await readdir(join(folder, "tool-images"))).toHaveLength(1);
  });

  test("bytes that aren't a picture are left out, and an item without inline pictures is left alone", () => {
    const store = createToolImageStore(folder);
    expect(imagesOf(store.keep(tool([inlineImage("image/png", Buffer.from("not one").toString("base64"))])))).toEqual([]);
    const plain = tool(["/a.png"]);
    expect(store.keep(plain)).toBe(plain);
    expect(imagesOf(forgetfulImageStore.keep(tool([PNG_INLINE, "/a.png"])))).toEqual(["/a.png"]);
  });

  test("Claude's tool results give up their pictures", () => {
    const [read] = collectItems((sink) => {
      const transcript = createClaudeTranscript(sink, () => 0);
      transcript.handle({ type: "assistant", parent_tool_use_id: null, message: { id: "m", content: [{ type: "tool_use", id: "t1", name: "Read", input: { file_path: "/w/shot.png" } }] } });
      const source = { type: "base64", media_type: "image/png", data: PNG.toString("base64") };
      transcript.handle({ type: "user", parent_tool_use_id: null, message: { content: [{ type: "tool_result", tool_use_id: "t1", content: [{ type: "text", text: "seen" }, { type: "image", source }] }] } });
    });
    expect(read).toMatchObject({ output: "seen", images: [PNG_INLINE] });
  });

  test("Codex's viewed image is its path, and an MCP result's pictures are its blocks", () => {
    const context = { turnId: "t1", createdAt: 0, open: false };
    expect(imagesOf(codexChatItem({ type: "imageView", id: "v", path: "/w/shot.png" }, context))).toEqual(["/w/shot.png"]);
    const result = { content: [{ type: "text", text: "done" }, { type: "image", mimeType: "image/png", data: PNG.toString("base64") }] };
    expect(imagesOf(codexChatItem({ type: "mcpToolCall", id: "m", server: "s", tool: "shot", status: "completed", result }, context))).toEqual([PNG_INLINE]);
  });

  test("an ACP call keeps its pictures through a report that has none", () => {
    const shown = { type: "content", content: { type: "image", mimeType: "image/png", data: PNG.toString("base64") } };
    const withPicture = mergeToolCall(newToolItem("tool:1", 0), { content: [shown] });
    expect(withPicture.images).toEqual([PNG_INLINE]);
    expect(mergeToolCall(withPicture, { status: "completed" }).images).toEqual([PNG_INLINE]);
  });
});
