import type { AgentJob, AgentJobOutput } from "./agents.ts";

/**
 * Folds a streamed chunk into a job snapshot. Offsets make it idempotent: a chunk the
 * snapshot already holds is skipped, and a gap leaves the job untouched until the next snapshot.
 */
export function applyJobOutput(job: AgentJob, chunk: AgentJobOutput): AgentJob {
  if (chunk.jobId !== job.id) return job;
  const end = job.outputStart + job.output.length;
  if (chunk.offset > end) return job;
  const fresh = chunk.data.slice(end - chunk.offset);
  return fresh ? { ...job, output: job.output + fresh } : job;
}
