import { z } from "zod";
import { defineEvent } from "./event.ts";
import { defineMethod } from "./method.ts";

export const AgentIdSchema = z.enum(["claude", "codex", "gemini", "opencode", "cursor", "grok"]);
export type AgentId = z.infer<typeof AgentIdSchema>;

/** How the agent's CLI got onto this machine; it decides how Kosmos can update it. */
export const AgentInstallChannelSchema = z.enum([
  "native",
  "npm",
  "pnpm",
  "bun",
  "homebrew",
  "mise",
  "nix",
  "unknown",
]);
export type AgentInstallChannel = z.infer<typeof AgentInstallChannelSchema>;

export const AgentAuthSchema = z.object({
  status: z.enum(["authenticated", "unauthenticated", "unknown"]),
  account: z.string().nullable(),
});
export type AgentAuth = z.infer<typeof AgentAuthSchema>;

export const AgentUpdateSchema = z.object({
  latestVersion: z.string(),
  /** Shown to the user; Kosmos runs it when `automatic`, otherwise the user does. */
  command: z.string().nullable(),
  automatic: z.boolean(),
});
export type AgentUpdate = z.infer<typeof AgentUpdateSchema>;

export const AgentJobKindSchema = z.enum(["install", "update", "signIn"]);
export type AgentJobKind = z.infer<typeof AgentJobKindSchema>;

export const AgentJobPhaseSchema = z.enum(["running", "succeeded", "failed", "cancelled"]);
export type AgentJobPhase = z.infer<typeof AgentJobPhaseSchema>;

export const AgentJobSchema = z.object({
  id: z.string(),
  kind: AgentJobKindSchema,
  command: z.string(),
  phase: AgentJobPhaseSchema,
  exitCode: z.number().int().nullable(),
  /** Terminal output kept by the server; `outputStart` is its offset in the whole stream. */
  output: z.string(),
  outputStart: z.number().int().nonnegative(),
});
export type AgentJob = z.infer<typeof AgentJobSchema>;

/** What the user has to do next; derived by core so every client agrees. */
export const AgentReadinessSchema = z.enum(["checking", "install", "signIn", "attention", "ready"]);
export type AgentReadiness = z.infer<typeof AgentReadinessSchema>;

export const AgentStatusSchema = z.object({
  id: AgentIdSchema,
  name: z.string(),
  readiness: AgentReadinessSchema,
  checking: z.boolean(),
  installed: z.boolean(),
  version: z.string().nullable(),
  channel: AgentInstallChannelSchema.nullable(),
  auth: AgentAuthSchema,
  update: AgentUpdateSchema.nullable(),
  message: z.string().nullable(),
  job: AgentJobSchema.nullable(),
});
export type AgentStatus = z.infer<typeof AgentStatusSchema>;

const AgentParamsSchema = z.object({ agentId: AgentIdSchema });
const NoResultSchema = z.object({});

export const agentsList = defineMethod({
  name: "agents.list",
  params: z.object({}),
  result: z.array(AgentStatusSchema),
});

/** Starts fresh checks; results arrive as `agent.updated` events. */
export const agentsRefresh = defineMethod({
  name: "agents.refresh",
  params: z.object({}),
  result: NoResultSchema,
});

export const agentsInstall = defineMethod({
  name: "agents.install",
  params: AgentParamsSchema,
  result: AgentJobSchema,
});

export const agentsUpdate = defineMethod({
  name: "agents.update",
  params: AgentParamsSchema,
  result: AgentJobSchema,
});

export const agentsSignIn = defineMethod({
  name: "agents.signIn",
  params: AgentParamsSchema,
  result: AgentJobSchema,
});

export const agentsCancelJob = defineMethod({
  name: "agents.cancelJob",
  params: AgentParamsSchema,
  result: NoResultSchema,
});

export const agentsWriteJobInput = defineMethod({
  name: "agents.writeJobInput",
  params: AgentParamsSchema.extend({ data: z.string().max(64 * 1024) }),
  result: NoResultSchema,
});

export const agentsResizeJob = defineMethod({
  name: "agents.resizeJob",
  params: AgentParamsSchema.extend({
    cols: z.number().int().min(2).max(1000),
    rows: z.number().int().min(2).max(1000),
  }),
  result: NoResultSchema,
});

export const agentUpdated = defineEvent({ name: "agent.updated", payload: AgentStatusSchema });

export const AgentJobOutputSchema = z.object({
  agentId: AgentIdSchema,
  jobId: z.string(),
  offset: z.number().int().nonnegative(),
  data: z.string(),
});
export type AgentJobOutput = z.infer<typeof AgentJobOutputSchema>;

export const agentJobOutput = defineEvent({ name: "agent.jobOutput", payload: AgentJobOutputSchema });
