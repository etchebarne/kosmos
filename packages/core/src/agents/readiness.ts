import type { AgentAuth, AgentReadiness } from "@kosmos/contracts";

export interface ReadinessInput {
  readonly checked: boolean;
  readonly installed: boolean;
  readonly auth: AgentAuth;
  readonly problem: string | null;
}

export function deriveReadiness(input: ReadinessInput): AgentReadiness {
  if (!input.checked) return "checking";
  if (!input.installed) return "install";
  if (input.problem) return "attention";
  if (input.auth.status === "unauthenticated") return "signIn";
  if (input.auth.status === "unknown") return "attention";
  return "ready";
}
