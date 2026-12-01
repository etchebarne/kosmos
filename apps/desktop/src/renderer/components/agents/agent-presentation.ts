import type { AgentStatus } from "@kosmos/contracts";

export type Tone = "ok" | "warn" | "danger" | "idle";

export type AgentAction =
  | { readonly kind: "install" | "signIn" | "update"; readonly label: string }
  | { readonly kind: "retry"; readonly label: string }
  | null;

const TONE_CLASS: Record<Tone, string> = {
  ok: "bg-success",
  warn: "bg-warning",
  danger: "bg-destructive",
  idle: "bg-idle",
};

export function toneClass(tone: Tone): string {
  return TONE_CLASS[tone];
}

export function agentTone(agent: AgentStatus): Tone {
  switch (agent.readiness) {
    case "ready":
      return "ok";
    case "signIn":
      return "warn";
    case "attention":
      return "danger";
    default:
      return "idle";
  }
}

export function agentDetail(agent: AgentStatus): string {
  switch (agent.readiness) {
    case "checking":
      return "Checking…";
    case "install":
      return "Not installed";
    case "signIn":
      return `${agent.version ?? "Installed"} · Not signed in`;
    case "attention":
      return agent.message ?? "Couldn't confirm it's signed in";
    case "ready":
      return readyDetail(agent);
  }
}

function readyDetail(agent: AgentStatus): string {
  const account = agent.auth.account ? ` · ${agent.auth.account}` : "";
  if (!agent.update) return `${agent.version}${account}`;
  const how = agent.update.automatic ? "" : " · update manually";
  return `${agent.version} → ${agent.update.latestVersion}${how}`;
}

export function agentAction(agent: AgentStatus): AgentAction {
  switch (agent.readiness) {
    case "install":
      return { kind: "install", label: "Install" };
    case "signIn":
      return { kind: "signIn", label: "Sign in" };
    case "attention":
      return { kind: "retry", label: "Retry" };
    case "ready":
      return agent.update?.automatic ? { kind: "update", label: "Update" } : null;
    case "checking":
      return null;
  }
}

export type JobKind = "install" | "update" | "signIn";

const JOB_TITLES: Record<JobKind, (name: string) => string> = {
  install: (name) => `Installing ${name}`,
  update: (name) => `Updating ${name}`,
  signIn: (name) => `Signing in to ${name}`,
};

export function jobTitle(kind: JobKind, agentName: string): string {
  return JOB_TITLES[kind](agentName);
}

const JOB_PROGRESS: Record<JobKind, string> = { install: "Installing…", update: "Updating…", signIn: "Signing in…" };

export function jobProgress(kind: JobKind): string {
  return JOB_PROGRESS[kind];
}
