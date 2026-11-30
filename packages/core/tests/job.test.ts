import type { AgentJob } from "@kosmos/contracts";
import { describe, expect, test } from "vitest";
import { startJob, type RunningJob } from "../src/agents/job.ts";

const env = { PATH: process.env["PATH"] ?? "/usr/bin:/bin" };

function run(script: string): { job: RunningJob; done: Promise<AgentJob> } {
  let finished!: (job: AgentJob) => void;
  const done = new Promise<AgentJob>((resolve) => (finished = resolve));
  const job = startJob(
    { kind: "install", display: script, spec: { executable: "/bin/sh", args: ["-c", script] }, env },
    { output: () => {}, finished },
  );
  return { job, done };
}

describe("startJob", () => {
  test("runs in a terminal, takes input and reports the exit code", async () => {
    const { job, done } = run('[ -t 0 ] && echo tty; read answer; echo "got $answer"; exit 3');
    job.write("yes\r");
    const result = await done;
    expect(result.output).toContain("tty");
    expect(result.output).toContain("got yes");
    expect(result).toMatchObject({ phase: "failed", exitCode: 3 });
  });

  test("succeeds on exit 0", async () => {
    expect((await run("true").done).phase).toBe("succeeded");
  });

  test("cancel kills it and marks it cancelled", async () => {
    const { job, done } = run("sleep 30");
    job.cancel();
    expect((await done).phase).toBe("cancelled");
  });

  test("a missing executable fails instead of throwing", async () => {
    let finished!: (job: AgentJob) => void;
    const done = new Promise<AgentJob>((resolve) => (finished = resolve));
    startJob(
      { kind: "update", display: "nope", spec: { executable: "/nonexistent/nope", args: [] }, env },
      { output: () => {}, finished },
    );
    expect((await done).phase).toBe("failed");
  });
});
