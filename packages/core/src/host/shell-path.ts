import { delimiter } from "node:path";
import { runCommand } from "./run-command.ts";

const MARKER = "__KOSMOS_ENV__";

/**
 * Apps started from a desktop launcher inherit a bare session PATH, missing whatever the
 * user's shell profile adds (`~/.local/bin`, version managers). Ask the login shell for it.
 */
export async function resolveSearchPath(
  env: NodeJS.ProcessEnv,
  installDirectories: readonly string[],
): Promise<string> {
  const fromShell = await readLoginShellPath(env);
  return mergePaths([fromShell, env["PATH"], ...installDirectories]);
}

async function readLoginShellPath(env: NodeJS.ProcessEnv): Promise<string | undefined> {
  const shell = env["SHELL"] || "/bin/sh";
  try {
    const output = await runCommand(shell, ["-l", "-i", "-c", `echo ${MARKER}; env`], {
      env: env as Record<string, string>,
      timeoutMs: 5_000,
    });
    return parsePathFromEnvOutput(output.stdout);
  } catch {
    return undefined;
  }
}

export function parsePathFromEnvOutput(output: string): string | undefined {
  const lines = output.slice(output.lastIndexOf(MARKER)).split("\n");
  return lines.find((line) => line.startsWith("PATH="))?.slice("PATH=".length);
}

export function mergePaths(paths: ReadonlyArray<string | undefined>): string {
  const directories = paths.flatMap((path) => path?.split(delimiter) ?? []).filter(Boolean);
  return [...new Set(directories)].join(delimiter);
}
