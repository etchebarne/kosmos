import { z } from "zod";
import { AgentIdSchema } from "./agents.ts";
import { defineEvent } from "./event.ts";
import { defineMethod } from "./method.ts";

/** One rolling allowance: how much of it is spent and when it starts over. */
export const UsageWindowSchema = z.object({
  /** 0–100. */
  usedPercent: z.number().min(0).max(100),
  /** The window's length: 300 for five hours, 10080 for a week, 43200 for thirty days. */
  windowMinutes: z.number().int().positive(),
  /** Unix milliseconds, or null when the provider doesn't say. */
  resetsAt: z.number().nullable(),
});
export type UsageWindow = z.infer<typeof UsageWindowSchema>;

/** Why a reading failed, so the copy can tell a problem to fix from one that fixes itself. */
export const UsageFailureKindSchema = z.enum([
  "not-signed-in",
  /** The token expired; the agent renews it the next time it runs. */
  "stale-token",
  "rate-limited",
  "no-subscription",
  "network",
  "server",
  "parse",
  "unavailable",
]);
export type UsageFailureKind = z.infer<typeof UsageFailureKindSchema>;

export const UsageReadingStatusSchema = z.enum(["idle", "ok", "error", "unavailable"]);

export const ProviderUsageSchema = z.object({
  provider: AgentIdSchema,
  status: UsageReadingStatusSchema,
  /** Shortest window first. After a failure, the last good windows stay while they're recent. */
  windows: z.array(UsageWindowSchema),
  /** As the provider names it (`max_20x`, `free`); the client words it. */
  plan: z.string().nullable(),
  error: z.string().nullable(),
  failureKind: UsageFailureKindSchema.nullable(),
  /** When the windows were last read, unix ms. */
  updatedAt: z.number().nullable(),
});
export type ProviderUsage = z.infer<typeof ProviderUsageSchema>;

export const UsageSnapshotSchema = z.object({
  /** Only agents that have usage to read: installed, and for OpenCode, on a Go plan. */
  providers: z.array(ProviderUsageSchema),
  refreshing: z.boolean(),
});
export type UsageSnapshot = z.infer<typeof UsageSnapshotSchema>;

export const usageGet = defineMethod({
  name: "usage.get",
  params: z.object({}),
  result: UsageSnapshotSchema,
});

export const usageRefresh = defineMethod({
  name: "usage.refresh",
  /** Forced reads skip the minimum interval and any retry-after a provider asked for. */
  params: z.object({ force: z.boolean() }),
  result: z.object({}),
});

/** Whether anyone is looking: usage is polled only while a window has focus. */
export const usageWatch = defineMethod({
  name: "usage.watch",
  params: z.object({ watching: z.boolean() }),
  result: z.object({}),
});

export const usageChanged = defineEvent({ name: "usage.changed", payload: UsageSnapshotSchema });
