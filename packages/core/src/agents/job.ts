import { randomUUID } from "node:crypto";
import type { AgentJob, AgentJobKind, AgentJobPhase } from "@kosmos/contracts";
import type { Environment } from "../host/child-environment.ts";
import { startPty, type PtyProcess } from "../host/pty.ts";
import type { CommandSpec } from "./definition.ts";
import { JobOutputBuffer } from "./job-output-buffer.ts";

const OUTPUT_LIMIT = 256 * 1024;

export interface JobListener {
  output(offset: number, data: string): void;
  finished(job: AgentJob): void;
}

export interface RunningJob {
  readonly id: string;
  snapshot(): AgentJob;
  write(data: string): void;
  resize(cols: number, rows: number): void;
  cancel(): void;
}

export interface JobRequest {
  readonly kind: AgentJobKind;
  /** What the user sees as the command being run. */
  readonly display: string;
  readonly spec: CommandSpec;
  readonly env: Environment;
}

/** Runs one install, update or sign-in in a real terminal so prompts and progress bars work. */
export function startJob(request: JobRequest, listener: JobListener): RunningJob {
  const id = randomUUID();
  const buffer = new JobOutputBuffer(OUTPUT_LIMIT);
  let phase: AgentJobPhase = "running";
  let exitCode: number | null = null;
  let cancelled = false;

  const snapshot = (): AgentJob => ({
    id,
    kind: request.kind,
    command: request.display,
    phase,
    exitCode,
    ...buffer.snapshot(),
  });
  const emit = (data: string) => listener.output(buffer.append(data), data);
  const finish = (code: number | null) => {
    exitCode = code;
    phase = cancelled ? "cancelled" : code === 0 ? "succeeded" : "failed";
    listener.finished(snapshot());
  };

  const pty = spawn(request, emit, finish);
  return {
    id,
    snapshot,
    write: (data) => phase === "running" && pty?.write(data),
    resize: (cols, rows) => phase === "running" && pty?.resize(cols, rows),
    cancel() {
      if (phase !== "running") return;
      cancelled = true;
      pty?.kill();
    },
  };
}

function spawn(
  request: JobRequest,
  emit: (data: string) => void,
  finish: (code: number | null) => void,
): PtyProcess | null {
  try {
    const env = { ...request.env, ...request.spec.env };
    const pty = startPty({ executable: request.spec.executable, args: request.spec.args, env });
    pty.onData(emit);
    pty.onExit(finish);
    return pty;
  } catch (error) {
    // Report on the next tick so callers always get the job before it finishes.
    queueMicrotask(() => {
      emit(`\r\nCould not start ${request.spec.executable}: ${String(error)}\r\n`);
      finish(null);
    });
    return null;
  }
}
