import type { Transport } from "../src/transport.ts";

/** Two linked in-memory transports; what one sends the other receives. */
export function createTransportPair(): [Transport, Transport] {
  const a = createEndpoint();
  const b = createEndpoint();
  a.peer = b;
  b.peer = a;
  return [a.transport, b.transport];
}

interface Endpoint {
  peer: Endpoint | undefined;
  messageListeners: Set<(message: string) => void>;
  closeListeners: Set<() => void>;
  transport: Transport;
}

function createEndpoint(): Endpoint {
  const endpoint: Endpoint = {
    peer: undefined,
    messageListeners: new Set(),
    closeListeners: new Set(),
    transport: {
      send(message) {
        queueMicrotask(() => endpoint.peer?.messageListeners.forEach((listener) => listener(message)));
      },
      onMessage(listener) {
        endpoint.messageListeners.add(listener);
        return () => endpoint.messageListeners.delete(listener);
      },
      onClose(listener) {
        endpoint.closeListeners.add(listener);
        return () => endpoint.closeListeners.delete(listener);
      },
      close() {
        endpoint.closeListeners.forEach((listener) => listener());
        endpoint.peer?.closeListeners.forEach((listener) => listener());
      },
    },
  };
  return endpoint;
}
