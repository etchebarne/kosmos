import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import type { Environment } from "../host/child-environment.ts";

const TIMEOUT_MS = 40_000;

export type AppServerAnswer =
  | { readonly kind: "result"; readonly result: unknown }
  | { readonly kind: "failed"; readonly message: string };

/**
 * Asks `codex app-server` for the account's rate limits over its JSON-RPC. Going through the CLI
 * lets Codex renew its own sign-in, which a direct request with a stale token can't.
 */
export function readCodexRateLimits(executable: string, env: Environment, codexHome: string): Promise<AppServerAnswer> {
  return new Promise((resolve) => {
    const child = spawn(executable, ["-c", "approval_policy=never", "-c", "features.plugins=false", "app-server"], {
      env: { ...env, CODEX_HOME: codexHome },
      stdio: ["pipe", "pipe", "pipe"],
    });
    let stderr = "";
    let settled = false;
    const settle = (answer: AppServerAnswer) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      child.kill();
      resolve(answer);
    };
    const timer = setTimeout(() => settle({ kind: "failed", message: "No answer in time." }), TIMEOUT_MS);
    child.on("error", (error) => settle({ kind: "failed", message: error.message }));
    child.on("close", () => settle({ kind: "failed", message: stderr.trim() || "Exited before answering." }));
    child.stderr.on("data", (chunk: Buffer) => {
      stderr = (stderr + chunk.toString("utf8")).slice(-4_000);
    });
    createInterface({ input: child.stdout }).on("line", (line) => {
      const answer = answerTo(2, line);
      if (answer) settle(answer);
    });
    child.stdin.on("error", () => undefined);
    child.stdin.write(
      [
        { jsonrpc: "2.0", id: 1, method: "initialize", params: { clientInfo: { name: "kosmos", version: "1.0.0" } } },
        { jsonrpc: "2.0", method: "initialized", params: {} },
        { jsonrpc: "2.0", id: 2, method: "account/rateLimits/read", params: {} },
      ]
        .map((message) => JSON.stringify(message))
        .join("\n") + "\n",
    );
  });
}

/** The reply to request `id` on one line of output, if that line is it. */
export function answerTo(id: number, line: string): AppServerAnswer | null {
  let message: unknown;
  try {
    message = JSON.parse(line);
  } catch {
    return null;
  }
  if (typeof message !== "object" || message === null || (message as { id?: unknown }).id !== id) return null;
  const { result, error } = message as { result?: unknown; error?: { message?: unknown } };
  if (error !== undefined) return { kind: "failed", message: String(error.message ?? "The request was refused.") };
  return { kind: "result", result };
}
