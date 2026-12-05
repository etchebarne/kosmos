import { z } from "zod";
import { AgentIdSchema } from "./agents.ts";
import { defineEvent } from "./event.ts";
import { defineMethod } from "./method.ts";

/** The folder a thread's work belongs to: the git checkout holding its directory, worktrees counted under their main one. */
export const ThreadProjectSchema = z.object({
  path: z.string(),
  name: z.string(),
});
export type ThreadProject = z.infer<typeof ThreadProjectSchema>;

/**
 * One conversation from an agent's own history, wherever it was started: the agent's app, another
 * tool, or Kosmos. Read from the agent's store, never copied.
 */
export const ThreadSummarySchema = z.object({
  /** `<agent>:<the agent's own session id>`, so the same session is one thread however it's found. */
  id: z.string(),
  agent: AgentIdSchema,
  /** The agent's own session id, the one its `resume` takes. */
  nativeId: z.string(),
  title: z.string(),
  cwd: z.string(),
  branch: z.string().nullable(),
  /** Null for threads outside any project, such as ones run in the home folder. */
  project: ThreadProjectSchema.nullable(),
  /** Unix ms. */
  createdAt: z.number(),
  updatedAt: z.number(),
  /** Finished work, shelved below the active threads. */
  settled: z.boolean(),
  /** Where a turn is running on it right now: in Kosmos, or in another app that Kosmos can only watch. Null when none is. */
  running: z.enum(["here", "elsewhere"]).nullable(),
});
export type ThreadSummary = z.infer<typeof ThreadSummarySchema>;

export const ThreadsSnapshotSchema = z.object({
  /** Most recently active first. */
  threads: z.array(ThreadSummarySchema),
  scanning: z.boolean(),
});
export type ThreadsSnapshot = z.infer<typeof ThreadsSnapshotSchema>;

export const threadsGet = defineMethod({ name: "threads.get", params: z.object({}), result: ThreadsSnapshotSchema });

/** Rescans the agents' histories, unless one was just done; changes arrive as `threads.changed`. */
export const threadsRefresh = defineMethod({ name: "threads.refresh", params: z.object({}), result: z.object({}) });

/** Settles a thread, or brings a settled one back among the active; the change arrives as `threads.changed`. */
export const threadsSettle = defineMethod({
  name: "threads.settle",
  params: z.object({ id: z.string(), settled: z.boolean() }),
  result: z.object({}),
});

export const threadsChanged = defineEvent({ name: "threads.changed", payload: ThreadsSnapshotSchema });
