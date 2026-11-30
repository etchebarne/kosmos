import type { AgentAuth } from "@kosmos/contracts";
import { runCommand, type CommandOutput } from "../host/run-command.ts";
import type { AuthCheck } from "./definition.ts";

const AUTH_TIMEOUT_MS = 15_000;

export const UNKNOWN_AUTH: AgentAuth = { status: "unknown", account: null };

/** Most agents answer "am I signed in?" with a subcommand; this runs it and parses the answer. */
export function commandAuthCheck(
  args: readonly string[],
  parse: (output: CommandOutput) => AgentAuth,
): AuthCheck {
  return async (executable, env) => {
    try {
      return parse(await runCommand(executable, args, { env, timeoutMs: AUTH_TIMEOUT_MS }));
    } catch {
      return UNKNOWN_AUTH;
    }
  };
}

/** A run that timed out or was killed proves nothing either way. */
export function isInconclusive(output: CommandOutput): boolean {
  return output.timedOut || output.exitCode === null;
}
