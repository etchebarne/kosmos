import { z } from "zod";
import { defineEvent } from "./event.ts";
import { defineMethod } from "./method.ts";

/** A folder the user added to start threads in. */
export const ProjectSchema = z.object({
  path: z.string(),
  name: z.string(),
  /** Unix ms. */
  addedAt: z.number(),
});
export type Project = z.infer<typeof ProjectSchema>;

/** Most recently added first. */
export const projectsList = defineMethod({ name: "projects.list", params: z.object({}), result: z.array(ProjectSchema) });

/** Adds a folder on this machine; adding one that's already there answers with it. */
export const projectsAdd = defineMethod({
  name: "projects.add",
  params: z.object({ path: z.string().min(1) }),
  result: ProjectSchema,
});

/** Forgets the project; its folder and its threads stay. */
export const projectsRemove = defineMethod({
  name: "projects.remove",
  params: z.object({ path: z.string() }),
  result: z.object({}),
});

/** One folder on the server's machine and the folders in it, for choosing a project from a client that can't see that disk. */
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

export const projectsChanged = defineEvent({ name: "projects.changed", payload: z.array(ProjectSchema) });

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
