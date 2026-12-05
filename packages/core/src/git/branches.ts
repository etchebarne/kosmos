import type { Branches } from "@kosmos/contracts";
import type { Environment } from "../host/child-environment.ts";
import { runCommand } from "../host/run-command.ts";

const TIMEOUT_MS = 15_000;

/** The folder's local branches, most recently committed first; none outside a repository. */
export async function listBranches(cwd: string, env: Environment): Promise<Branches> {
  const [head, refs] = await Promise.all([
    git(cwd, ["symbolic-ref", "--quiet", "--short", "HEAD"], env),
    git(cwd, ["for-each-ref", "--sort=-committerdate", "--format=%(refname:short)", "refs/heads"], env),
  ]);
  return {
    current: head.exitCode === 0 ? head.stdout.trim() || null : null,
    branches: refs.exitCode === 0 ? refs.stdout.split("\n").filter(Boolean) : [],
  };
}

/** Checks `branch` out; git's own refusal (uncommitted work in the way) is the error. */
export async function switchBranch(cwd: string, branch: string, env: Environment): Promise<Branches> {
  // A name that reads as an option would be run as one.
  if (branch.startsWith("-")) throw new Error(`"${branch}" isn't a branch name.`);
  const result = await git(cwd, ["switch", branch], env);
  if (result.exitCode !== 0) throw new Error(firstLine(result.stderr) || `Couldn't switch to ${branch}.`);
  return listBranches(cwd, env);
}

function git(cwd: string, args: readonly string[], env: Environment) {
  return runCommand("git", ["-C", cwd, ...args], { env: { ...env, GIT_OPTIONAL_LOCKS: "0" }, timeoutMs: TIMEOUT_MS }).catch(() => ({
    exitCode: null,
    stdout: "",
    stderr: "git isn't installed.",
    timedOut: false,
  }));
}

function firstLine(text: string): string {
  return (
    text
      .split("\n")
      .map((line) => line.trim())
      .find(Boolean) ?? ""
  ).replace(/^(error|fatal):\s*/, "");
}
