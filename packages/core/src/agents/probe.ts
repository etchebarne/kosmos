import type { AgentAuth } from "@kosmos/contracts";
import type { Environment } from "../host/child-environment.ts";
import { resolveCommand, type ResolvedCommand } from "../host/command-path.ts";
import { runCommand, type CommandOutput } from "../host/run-command.ts";
import { UNKNOWN_AUTH } from "./auth-check.ts";
import type { AgentDefinition } from "./definition.ts";
import { parseVersion } from "./version.ts";

const VERSION_TIMEOUT_MS = 10_000;

export interface AgentProbe {
  readonly command: ResolvedCommand | null;
  readonly version: string | null;
  readonly auth: AgentAuth;
  /** Why the agent isn't usable, when it's installed but something is off. */
  readonly problem: string | null;
}

/** Finds the CLI, asks for its version, then whether it's signed in. Never throws. */
export async function probeAgent(definition: AgentDefinition, env: Environment): Promise<AgentProbe> {
  const command = await resolveCommand(definition.command, env["PATH"] ?? "");
  if (!command) return { command: null, version: null, auth: UNKNOWN_AUTH, problem: null };
  const version = await run(command.path, ["--version"], env, VERSION_TIMEOUT_MS);
  const problem = versionProblem(definition, version);
  if (problem || !version) return { command, version: null, auth: UNKNOWN_AUTH, problem };
  const auth = await definition.checkAuth(command.path, env);
  return { command, version: parseVersion(version.stdout), auth, problem: null };
}

function versionProblem(definition: AgentDefinition, output: CommandOutput | null): string | null {
  if (!output) return `${definition.name} is installed but couldn't be started.`;
  if (output.timedOut) return `${definition.name} didn't respond in time.`;
  if (output.exitCode !== 0) return `${definition.name} is installed but failed to run.`;
  return null;
}

async function run(
  executable: string,
  args: readonly string[],
  env: Environment,
  timeoutMs: number,
): Promise<CommandOutput | null> {
  try {
    return await runCommand(executable, args, { env, timeoutMs });
  } catch {
    return null;
  }
}
