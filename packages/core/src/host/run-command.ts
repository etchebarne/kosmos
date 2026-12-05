import { spawn } from "node:child_process";
import type { Environment } from "./child-environment.ts";

export interface CommandOutput {
  readonly exitCode: number | null;
  readonly stdout: string;
  readonly stderr: string;
  readonly timedOut: boolean;
}

export interface RunOptions {
  readonly env: Environment;
  readonly timeoutMs: number;
  /** Where to run it; Kosmos' own working directory when left out. */
  readonly cwd?: string;
}

const MAX_OUTPUT_BYTES = 256 * 1024;

/** Runs a short, non-interactive command and collects its output. Rejects only if it cannot start. */
export function runCommand(
  executable: string,
  args: readonly string[],
  options: RunOptions,
): Promise<CommandOutput> {
  return new Promise((resolve, reject) => {
    const child = spawn(executable, args, { env: options.env, cwd: options.cwd, stdio: ["ignore", "pipe", "pipe"] });
    const stdout = collect(child.stdout);
    const stderr = collect(child.stderr);
    let timedOut = false;
    const timer = setTimeout(() => {
      timedOut = true;
      child.kill("SIGKILL");
    }, options.timeoutMs);
    child.once("error", (error) => {
      clearTimeout(timer);
      reject(error);
    });
    child.once("close", (exitCode) => {
      clearTimeout(timer);
      resolve({ exitCode, stdout: stdout(), stderr: stderr(), timedOut });
    });
  });
}

function collect(stream: NodeJS.ReadableStream): () => string {
  const chunks: Buffer[] = [];
  let size = 0;
  stream.on("data", (chunk: Buffer) => {
    if (size >= MAX_OUTPUT_BYTES) return;
    chunks.push(chunk);
    size += chunk.length;
  });
  return () => Buffer.concat(chunks).toString("utf8").slice(0, MAX_OUTPUT_BYTES);
}
