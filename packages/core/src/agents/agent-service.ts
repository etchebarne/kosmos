import { homedir } from "node:os";
import { join } from "node:path";
import type { AgentId, AgentJob, AgentJobKind, AgentStatus, ServerEvent } from "@kosmos/contracts";
import { childEnvironment, type Environment } from "../host/child-environment.ts";
import { resolveCommand } from "../host/command-path.ts";
import { resolveSearchPath } from "../host/shell-path.ts";
import { describeAgent, displayCommand } from "./agent-status.ts";
import { agentDefinitions } from "./catalog.ts";
import type { AgentDefinition, CommandSpec } from "./definition.ts";
import { startJob, type RunningJob } from "./job.ts";
import { createLatestVersionLookup } from "./latest-version.ts";
import { probeAgent, type AgentProbe } from "./probe.ts";
import { checkForUpdate } from "./update-check.ts";
import type { UpdatePlan } from "./update-plan.ts";

export interface AgentService {
  list(): AgentStatus[];
  refresh(): void;
  install(agentId: AgentId): Promise<AgentJob>;
  update(agentId: AgentId): Promise<AgentJob>;
  signIn(agentId: AgentId): Promise<AgentJob>;
  cancelJob(agentId: AgentId): void;
  writeJobInput(agentId: AgentId, data: string): void;
  resizeJob(agentId: AgentId, cols: number, rows: number): void;
  /** The installed agent's executable and the environment it runs with; null when it isn't installed. */
  runtime(agentId: AgentId): Promise<AgentRuntime | null>;
}

export interface AgentRuntime {
  readonly executable: string;
  readonly env: Environment;
}

export interface AgentServiceOptions {
  readonly env: NodeJS.ProcessEnv;
  readonly emit: (event: ServerEvent) => void;
}

interface AgentRecord {
  readonly definition: AgentDefinition;
  probe: AgentProbe | null;
  plan: UpdatePlan | null;
  latestVersion: string | null;
  check: Promise<void> | null;
  job: RunningJob | null;
}

export function createAgentService(options: AgentServiceOptions): AgentService {
  const records = new Map(agentDefinitions.map((definition) => [definition.id, newRecord(definition)]));
  const latestVersions = createLatestVersionLookup();
  let agentEnvironment: Promise<Environment> | null = null;

  const env = () => {
    agentEnvironment ??= resolveSearchPath(options.env, installDirectories()).then((path) =>
      childEnvironment(options.env, path),
    );
    return agentEnvironment;
  };
  const record = (agentId: AgentId) => records.get(agentId)!;
  const publish = (entry: AgentRecord) => options.emit({ name: "agent.updated", payload: status(entry) });

  const check = (entry: AgentRecord): Promise<void> => {
    entry.check ??= runCheck(entry).finally(() => {
      entry.check = null;
      publish(entry);
    });
    publish(entry);
    return entry.check;
  };

  const runCheck = async (entry: AgentRecord) => {
    const environment = await env();
    entry.probe = await probeAgent(entry.definition, environment);
    const command = entry.probe.command;
    if (!command) {
      entry.plan = null;
      entry.latestVersion = null;
      return;
    }
    const update = await checkForUpdate(entry.definition, command, entry.probe.version, environment, latestVersions);
    entry.plan = update.plan;
    entry.latestVersion = update.latestVersion;
  };

  const run = async (entry: AgentRecord, kind: AgentJobKind, spec: CommandSpec, display: string) => {
    const environment = await env();
    const executable = await locate(spec.executable, environment);
    // Checked after the awaits so two quick requests can't both pass before either job starts.
    if (isRunning(entry.job)) throw new Error(`${entry.definition.name} is already busy.`);
    if (changesInstalls(kind)) assertNoOtherInstaller(records.values());
    const job: RunningJob = startJob(
      { kind, display, spec: { ...spec, executable }, env: environment },
      {
        output: (offset, data) =>
          options.emit({
            name: "agent.jobOutput",
            payload: { agentId: entry.definition.id, jobId: job.id, offset, data },
          }),
        finished: () => void check(entry),
      },
    );
    entry.job = job;
    publish(entry);
    return job.snapshot();
  };

  return {
    list: () => [...records.values()].map(status),
    refresh() {
      for (const entry of records.values()) {
        if (!isRunning(entry.job)) void check(entry);
      }
    },
    install(agentId) {
      const { definition } = record(agentId);
      const spec = {
        executable: "/bin/sh",
        args: ["-c", definition.installScript],
        ...(definition.installEnv ? { env: definition.installEnv } : {}),
      };
      return run(record(agentId), "install", spec, definition.installScript);
    },
    update(agentId) {
      const entry = record(agentId);
      const action = entry.plan?.action;
      if (!action) throw new Error(`Kosmos can't update this ${entry.definition.name} install.`);
      return run(entry, "update", action, displayCommand(action));
    },
    signIn(agentId) {
      const entry = record(agentId);
      const command = entry.probe?.command;
      if (!command) throw new Error(`${entry.definition.name} isn't installed.`);
      const spec = { executable: command.path, args: entry.definition.signInArgs };
      return run(entry, "signIn", spec, displayCommand(spec));
    },
    cancelJob(agentId) {
      const job = record(agentId).job;
      if (job && !changesInstalls(job.snapshot().kind)) job.cancel();
    },
    writeJobInput: (agentId, data) => record(agentId).job?.write(data),
    resizeJob: (agentId, cols, rows) => record(agentId).job?.resize(cols, rows),
    async runtime(agentId) {
      const entry = record(agentId);
      // The first check may still be finding the agent; a settled one is current enough.
      if (entry.check) await entry.check;
      else if (!entry.probe) await check(entry);
      const command = entry.probe?.command;
      return command ? { executable: command.path, env: await env() } : null;
    },
  };
}

function status(entry: AgentRecord): AgentStatus {
  return describeAgent({ ...entry, checking: entry.check !== null, job: entry.job?.snapshot() ?? null });
}

function installDirectories(): string[] {
  return agentDefinitions.flatMap((definition) => definition.binDirectories.map((path) => join(homedir(), path)));
}

function isRunning(job: RunningJob | null): boolean {
  return job?.snapshot().phase === "running";
}

/**
 * Installs and updates rewrite binaries, npm prefixes and shell profiles that agents share, so
 * they run one at a time, and are never killed halfway: npm has moved the old package aside by
 * then and `claude update` leaves a truncated binary.
 */
function changesInstalls(kind: AgentJobKind): boolean {
  return kind === "install" || kind === "update";
}

function assertNoOtherInstaller(entries: Iterable<AgentRecord>): void {
  for (const entry of entries) {
    const job = entry.job?.snapshot();
    if (job?.phase === "running" && changesInstalls(job.kind)) {
      const verb = job.kind === "install" ? "installing" : "updating";
      throw new Error(`Wait for ${entry.definition.name} to finish ${verb}.`);
    }
  }
}

function newRecord(definition: AgentDefinition): AgentRecord {
  return { definition, probe: null, plan: null, latestVersion: null, check: null, job: null };
}

/** Bare names resolve against the agent PATH, so updates use the same npm or brew the user does. */
async function locate(executable: string, environment: Environment): Promise<string> {
  if (executable.includes("/")) return executable;
  const command = await resolveCommand(executable, environment["PATH"] ?? "");
  if (!command) throw new Error(`\`${executable}\` isn't on your PATH.`);
  return command.path;
}
