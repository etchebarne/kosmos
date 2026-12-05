import type { Transport } from "./transport.ts";

/** How long to wait before each try; the last one repeats. */
const RETRY_DELAYS_MS = [250, 500, 1_000, 2_000, 5_000];

/** A transport that survives its connection: it opens a new one whenever the last is lost. */
export interface ReconnectingTransport extends Transport {
  /** Told `false` when the connection is lost and `true` each time one is made, the first included. */
  onConnection(listener: (connected: boolean) => void): () => void;
  /** Gives up on the current connection as dead, for one that went quiet without closing. */
  drop(): void;
}

export interface ReconnectingTransportOptions {
  readonly delaysMs?: readonly number[];
}

/**
 * Whoever holds it sees one channel for the life of the page. Each lost connection is announced
 * through `onClose`, so calls in flight fail at once; what is sent meanwhile waits for the next one.
 */
export function reconnectingTransport(connect: () => Promise<Transport>, options: ReconnectingTransportOptions = {}): ReconnectingTransport {
  const delays = options.delaysMs ?? RETRY_DELAYS_MS;
  const messages = new Set<(message: string) => void>();
  const closes = new Set<() => void>();
  const connections = new Set<(connected: boolean) => void>();
  const waiting: string[] = [];
  let current: { transport: Transport; release(): void } | null = null;
  let retry: ReturnType<typeof setTimeout> | null = null;
  let failures = 0;
  let closed = false;

  const lost = () => {
    current?.release();
    current = null;
    closes.forEach((listener) => listener());
    connections.forEach((listener) => listener(false));
    schedule();
  };
  const adopt = (transport: Transport) => {
    if (closed) return transport.close();
    const offMessage = transport.onMessage((message) => messages.forEach((listener) => listener(message)));
    const offClose = transport.onClose(lost);
    current = { transport, release: () => (offMessage(), offClose()) };
    failures = 0;
    for (const message of waiting.splice(0)) transport.send(message);
    connections.forEach((listener) => listener(true));
  };
  const open = () => {
    retry = null;
    connect().then(adopt, () => {
      failures += 1;
      schedule();
    });
  };
  function schedule(): void {
    if (closed || retry) return;
    retry = setTimeout(open, failures === 0 ? 0 : delays[Math.min(failures, delays.length) - 1]);
  }
  open();

  return {
    send(message) {
      if (current) current.transport.send(message);
      else waiting.push(message);
    },
    onMessage: (listener) => subscribe(messages, listener),
    onClose: (listener) => subscribe(closes, listener),
    onConnection: (listener) => subscribe(connections, listener),
    drop() {
      const dead = current?.transport;
      if (!dead) return;
      lost();
      dead.close();
    },
    close() {
      closed = true;
      if (retry) clearTimeout(retry);
      current?.release();
      current?.transport.close();
      current = null;
    },
  };
}

function subscribe<Listener>(listeners: Set<Listener>, listener: Listener): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}
