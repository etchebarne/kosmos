import { homedir } from "node:os";
import { spawn as spawnPty } from "node-pty";
import type { Environment } from "./child-environment.ts";

export interface PtyProcess {
  write(data: string): void;
  resize(cols: number, rows: number): void;
  kill(): void;
  onData(listener: (data: string) => void): void;
  onExit(listener: (exitCode: number) => void): void;
}

export interface PtyCommand {
  readonly executable: string;
  readonly args: readonly string[];
  readonly env: Environment;
}

export function startPty(command: PtyCommand): PtyProcess {
  const pty = spawnPty(command.executable, [...command.args], {
    name: "xterm-256color",
    cols: 100,
    rows: 24,
    cwd: homedir(),
    env: { ...command.env, TERM: "xterm-256color" },
  });
  return {
    write: (data) => pty.write(data),
    resize: (cols, rows) => pty.resize(cols, rows),
    kill: () => pty.kill(),
    onData: (listener) => void pty.onData(listener),
    onExit: (listener) => void pty.onExit(({ exitCode }) => listener(exitCode)),
  };
}
