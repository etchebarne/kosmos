import { readdir, readFile, readlink } from "node:fs/promises";

/** What the system says of a running process. */
export interface ProcessFacts {
  readonly parent: number;
  /** The session it belongs to, named by the process that began it: everything a detached process starts stays in its session. */
  readonly session: number;
  /** When it started, in the kernel's own ticks: with the pid, this names one process for good. */
  readonly startTime: string;
}

/** Whether this system keeps a process table Kosmos can read; without one, the questions below can't be answered. */
export const hasProcessTable = process.platform === "linux";

/** The process's facts; null once it's gone, or where there's no table to read. */
export async function processFacts(pid: number): Promise<ProcessFacts | null> {
  const stat = await readFile(`/proc/${pid}/stat`, "utf8").catch(() => null);
  return stat === null ? null : parseProcessStat(stat);
}

/** The command name may hold spaces and brackets, so the fields are counted from its closing one. */
export function parseProcessStat(stat: string): ProcessFacts | null {
  const fields = stat.slice(stat.lastIndexOf(")") + 2).split(" ");
  const parent = Number(fields[1]);
  const session = Number(fields[3]);
  const startTime = fields[19];
  return Number.isInteger(parent) && Number.isInteger(session) && startTime ? { parent, session, startTime } : null;
}

/** Whether `pid` is `ancestor` or was started, however far down, by it. */
export async function descendsFrom(pid: number, ancestor: number): Promise<boolean> {
  for (let current = pid; current > 1; ) {
    if (current === ancestor) return true;
    const facts = await processFacts(current);
    if (!facts) return false;
    current = facts.parent;
  }
  return false;
}

/** Every process in a session. */
export async function sessionMembers(session: number): Promise<number[]> {
  const pids = await allProcesses();
  const facts = await Promise.all(pids.map(processFacts));
  return pids.filter((_, index) => facts[index]?.session === session);
}

async function allProcesses(): Promise<number[]> {
  return (await readdir("/proc").catch((): string[] => [])).filter((name) => /^\d+$/.test(name)).map(Number);
}

/** The processes named `command` that hold the file open. */
export async function holdersOf(path: string, command: string): Promise<number[]> {
  const pids = await allProcesses();
  const holding = await Promise.all(pids.map(async (pid) => ((await isNamed(pid, command)) && (await holds(pid, path)) ? pid : null)));
  return holding.filter((pid): pid is number => pid !== null);
}

async function isNamed(pid: number, command: string): Promise<boolean> {
  const name = await readFile(`/proc/${pid}/comm`, "utf8").catch(() => "");
  return name.trim() === command;
}

async function holds(pid: number, path: string): Promise<boolean> {
  const descriptors = await readdir(`/proc/${pid}/fd`).catch((): string[] => []);
  const targets = await Promise.all(descriptors.map((descriptor) => readlink(`/proc/${pid}/fd/${descriptor}`).catch(() => "")));
  return targets.includes(path);
}
