/** Long enough for a window that's restarting to come back, short enough that nothing lingers unseen. */
const LINGER_MS = 20_000;

export interface ServerLifetimeOptions {
  /** How many windows are connected. */
  readonly attached: () => number;
  /** Whether anything is running that should finish with no window to watch it. */
  readonly working: () => boolean;
  /** Called once, when the server has been unattended and idle for the whole linger. */
  readonly leave: () => void;
  readonly lingerMs?: number;
}

/**
 * Decides when a server nobody is connected to may go. It stays while a turn runs, so closing the
 * window never stops an agent; a window opened later finds the turn still going.
 */
export interface ServerLifetime {
  /** Looks again; call whenever who is attached or what is running may have changed. */
  consider(): void;
}

export function createServerLifetime(options: ServerLifetimeOptions): ServerLifetime {
  let leaving: ReturnType<typeof setTimeout> | null = null;
  const unattended = () => options.attached() === 0 && !options.working();
  const leaveIfStill = () => {
    leaving = null;
    if (unattended()) options.leave();
  };
  return {
    consider() {
      if (unattended()) leaving ??= setTimeout(leaveIfStill, options.lingerMs ?? LINGER_MS);
      else if (leaving) leaving = (clearTimeout(leaving), null);
    },
  };
}
