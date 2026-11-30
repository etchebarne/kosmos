import { basename } from "node:path";
import type { AgentJob, AgentStatus, AgentUpdate } from "@kosmos/contracts";
import type { AgentDefinition, CommandSpec } from "./definition.ts";
import type { AgentProbe } from "./probe.ts";
import { deriveReadiness } from "./readiness.ts";
import { formatCommand } from "./shell-words.ts";
import type { UpdatePlan } from "./update-plan.ts";
import { isNewer } from "./version.ts";

export interface AgentSnapshotInput {
  readonly definition: AgentDefinition;
  readonly probe: AgentProbe | null;
  readonly plan: UpdatePlan | null;
  readonly latestVersion: string | null;
  readonly checking: boolean;
  readonly job: AgentJob | null;
}

export function describeAgent(input: AgentSnapshotInput): AgentStatus {
  const { definition, probe } = input;
  const installed = probe?.command != null;
  const auth = probe?.auth ?? { status: "unknown", account: null };
  const problem = probe?.problem ?? null;
  return {
    id: definition.id,
    name: definition.name,
    readiness: deriveReadiness({ checked: probe !== null, installed, auth, problem }),
    checking: input.checking,
    installed,
    version: probe?.version ?? null,
    channel: input.plan?.channel ?? null,
    auth,
    update: describeUpdate(probe?.version ?? null, input.latestVersion, input.plan),
    message: problem,
    job: input.job,
  };
}

function describeUpdate(
  version: string | null,
  latestVersion: string | null,
  plan: UpdatePlan | null,
): AgentUpdate | null {
  if (!version || !latestVersion || !plan || !isNewer(latestVersion, version)) return null;
  const action = plan.action;
  return {
    latestVersion,
    command: action ? displayCommand(action) : null,
    automatic: action !== null,
  };
}

/** Shows `claude update` rather than the absolute path Kosmos resolved and will run. */
export function displayCommand(spec: CommandSpec): string {
  return formatCommand(basename(spec.executable), spec.args);
}
