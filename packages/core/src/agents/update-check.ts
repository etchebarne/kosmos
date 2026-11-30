import type { Environment } from "../host/child-environment.ts";
import type { ResolvedCommand } from "../host/command-path.ts";
import { runCommand } from "../host/run-command.ts";
import type { AgentDefinition } from "./definition.ts";
import type { LatestVersionLookup } from "./latest-version.ts";
import { pinPnpmUpdate, planUpdate, type UpdatePlan } from "./update-plan.ts";
import { parseVersion } from "./version.ts";

export interface UpdateCheck {
  readonly plan: UpdatePlan;
  readonly latestVersion: string | null;
}

/** Works out who owns the install, what an update would bring, and the exact command to get it. */
export async function checkForUpdate(
  definition: AgentDefinition,
  command: ResolvedCommand,
  installedVersion: string | null,
  env: Environment,
  latestVersions: LatestVersionLookup,
): Promise<UpdateCheck> {
  const plan = planUpdate(definition, command);
  const latestVersion = await latestVersions.lookup(definition, plan.latest, installedVersion, env);
  if (plan.channel !== "pnpm") return { plan, latestVersion };
  const pnpmVersion = await toolVersion("pnpm", env);
  return { plan: pinPnpmUpdate(plan, latestVersion, pnpmVersion), latestVersion };
}

async function toolVersion(executable: string, env: Environment): Promise<string | null> {
  try {
    const output = await runCommand(executable, ["--version"], { env, timeoutMs: 10_000 });
    return output.exitCode === 0 ? parseVersion(output.stdout) : null;
  } catch {
    return null;
  }
}
