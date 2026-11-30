import { applyJobOutput, type AgentJob } from "@kosmos/contracts";
import { describe, expect, test } from "vitest";
import { JobOutputBuffer } from "../src/agents/job-output-buffer.ts";

describe("JobOutputBuffer", () => {
  test("keeps the tail and tracks where it starts", () => {
    const buffer = new JobOutputBuffer(5);
    expect(buffer.append("abc")).toBe(0);
    expect(buffer.append("defg")).toBe(3);
    expect(buffer.snapshot()).toEqual({ output: "cdefg", outputStart: 2 });
  });
});

function chunk(offset: number, data: string) {
  return { agentId: "claude" as const, jobId: "j", offset, data };
}

describe("applyJobOutput", () => {
  const job: AgentJob = { id: "j", kind: "install", command: "x", phase: "running", exitCode: null, output: "abc", outputStart: 0 };

  test("appends contiguous chunks", () => {
    expect(applyJobOutput(job, chunk(3, "de")).output).toBe("abcde");
  });

  test("skips what the snapshot already holds", () => {
    expect(applyJobOutput(job, chunk(1, "bcd")).output).toBe("abcd");
    expect(applyJobOutput(job, chunk(0, "ab"))).toBe(job);
  });

  test("ignores gaps and other jobs", () => {
    expect(applyJobOutput(job, chunk(9, "z"))).toBe(job);
    expect(applyJobOutput(job, { ...chunk(3, "d"), jobId: "other" })).toBe(job);
  });
});
