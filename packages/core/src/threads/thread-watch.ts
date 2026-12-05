import type { Environment } from "../host/child-environment.ts";
import type { ThreadSource } from "./native-thread.ts";

/** Often enough that a turn begun in another app shows up as it starts, and its work as it's written. */
const POLL_MS = 2_000;

/** The threads other programs are running a turn on, by thread id, each with its history's revision. */
export type RunningElsewhere = ReadonlyMap<string, string>;

export interface ThreadWatch {
  running(): RunningElsewhere;
  dispose(): void;
}

export interface ThreadWatchOptions {
  readonly sources: readonly ThreadSource[];
  readonly env: Environment;
  /** Called when a turn begins or ends elsewhere (`turns`), and when a running one's history grows. */
  readonly changed: (running: RunningElsewhere, turns: boolean) => void;
  /** The first look waits for this, so what's being cleared away at start isn't taken for another app's work. */
  readonly ready?: Promise<unknown>;
  readonly pollMs?: number;
}

/**
 * Keeps asking each agent's store which threads are at work outside Kosmos. Nothing announces a
 * turn begun in a terminal or another app, so looking is the only way to know.
 */
export function createThreadWatch(options: ThreadWatchOptions): ThreadWatch {
  let running: RunningElsewhere = new Map();
  let timer: ReturnType<typeof setTimeout> | null = null;
  let disposed = false;
  let missed = new Set<string>();

  /** One look that misses a thread may only have caught its store mid-write; a second one settles it. */
  const withGrace = (found: Map<string, string>): Map<string, string> => {
    const lingering = [...running].filter(([id]) => !found.has(id) && !missed.has(id));
    missed = new Set(lingering.map(([id]) => id));
    return new Map([...found, ...lingering]);
  };

  const look = async () => {
    const found = withGrace(await runningElsewhere(options.sources, options.env));
    if (disposed) return;
    const turns = !sameKeys(running, found);
    const grew = turns || [...found].some(([id, revision]) => running.get(id) !== revision);
    running = found;
    if (grew) options.changed(running, turns);
    timer = setTimeout(() => void look(), options.pollMs ?? POLL_MS);
    timer.unref();
  };
  void Promise.resolve(options.ready).then(look, look);

  return {
    running: () => running,
    dispose() {
      disposed = true;
      if (timer) clearTimeout(timer);
    },
  };
}

/** A source that can't be read just now says nothing, which leaves its threads as not running. */
async function runningElsewhere(sources: readonly ThreadSource[], env: Environment): Promise<Map<string, string>> {
  const found = await Promise.all(
    sources.map(async (source) => {
      const threads = (await source.running?.(env).catch(() => [])) ?? [];
      return threads.map((thread) => [`${source.agent}:${thread.nativeId}`, thread.revision] as const);
    }),
  );
  return new Map(found.flat());
}

function sameKeys(a: RunningElsewhere, b: RunningElsewhere): boolean {
  return a.size === b.size && [...a.keys()].every((key) => b.has(key));
}
