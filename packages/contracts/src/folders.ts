import { z } from "zod";
import { defineMethod } from "./method.ts";

/** One folder on the server's machine and the folders in it, for choosing a workspace from a client that can't see that disk. */
export const FolderListingSchema = z.object({
  path: z.string(),
  /** Null at the root. */
  parent: z.string().nullable(),
  /** By name; hidden folders are left out. */
  folders: z.array(z.object({ name: z.string(), path: z.string() })),
});
export type FolderListing = z.infer<typeof FolderListingSchema>;

/** Lists `path`, or the home folder of whoever runs the server when it's null. */
export const foldersList = defineMethod({
  name: "folders.list",
  params: z.object({ path: z.string().nullable() }),
  result: FolderListingSchema,
});

/** A folder's git branches; `current` is null outside a repository or on a detached HEAD. */
export const BranchesSchema = z.object({
  current: z.string().nullable(),
  /** Local branches, most recently committed first. */
  branches: z.array(z.string()),
});
export type Branches = z.infer<typeof BranchesSchema>;

export const branchesList = defineMethod({
  name: "branches.list",
  params: z.object({ cwd: z.string() }),
  result: BranchesSchema,
});

/** Checks the branch out in that folder; git refuses when uncommitted work would be lost. */
export const branchesSwitch = defineMethod({
  name: "branches.switch",
  params: z.object({ cwd: z.string(), branch: z.string().min(1) }),
  result: BranchesSchema,
});
