import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { SERVER_RUNTIME_FILE, type ServerRuntime, ServerRuntimeSchema } from "@kosmos/contracts";

/** The server already recorded in a data directory, if its process is still there. */
export function recordedServer(dataDir: string): ServerRuntime | null {
  const runtime = readRuntime(dataDir);
  return runtime && runtime.pid !== process.pid && isAlive(runtime.pid) ? runtime : null;
}

/** Says how to reach this server. Written whole and private: the token in it is the only key. */
export function recordRuntime(dataDir: string, runtime: ServerRuntime): void {
  mkdirSync(dataDir, { recursive: true });
  const path = join(dataDir, SERVER_RUNTIME_FILE);
  writeFileSync(`${path}.pending`, JSON.stringify(runtime), { mode: 0o600 });
  renameSync(`${path}.pending`, path);
}

/** Takes the record back on the way out, unless another server has since written its own. */
export function forgetRuntime(dataDir: string): void {
  if (readRuntime(dataDir)?.pid === process.pid) rmSync(join(dataDir, SERVER_RUNTIME_FILE), { force: true });
}

function readRuntime(dataDir: string): ServerRuntime | null {
  try {
    const parsed = ServerRuntimeSchema.safeParse(JSON.parse(readFileSync(join(dataDir, SERVER_RUNTIME_FILE), "utf8")));
    return parsed.success ? parsed.data : null;
  } catch {
    return null;
  }
}

/** Signal 0 only asks whether the process exists; being refused permission still means it does. */
function isAlive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return (error as NodeJS.ErrnoException).code === "EPERM";
  }
}
