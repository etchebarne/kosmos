import { mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { listFolders } from "../src/workspaces/folder-listing.ts";

let root: string;
beforeAll(async () => {
  root = await mkdtemp(join(tmpdir(), "kosmos-folders-"));
  await mkdir(join(root, "work"));
  await mkdir(join(root, "Archive"));
  await mkdir(join(root, ".cache"));
  await writeFile(join(root, "notes.txt"), "");
  await symlink(join(root, "work"), join(root, "linked"));
  await symlink(join(root, "notes.txt"), join(root, "linked-file"));
});
afterAll(() => rm(root, { recursive: true, force: true }));

describe("listing folders", () => {
  test("names the folders, links to folders included, without files or hidden ones", async () => {
    const listing = await listFolders(root);
    expect(listing.path).toBe(root);
    expect(listing.parent).toBe(dirname(root));
    expect(listing.folders).toEqual(["Archive", "linked", "work"].map((name) => ({ name, path: join(root, name) })));
  });

  test("the root has no parent", async () => {
    expect((await listFolders("/")).parent).toBeNull();
  });

  test("says so when the folder can't be read", async () => {
    await expect(listFolders(join(root, "missing"))).rejects.toThrow(/isn't a folder/);
    await expect(listFolders(join(root, "notes.txt"))).rejects.toThrow(/isn't a folder/);
  });
});
