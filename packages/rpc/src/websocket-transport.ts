import type { Transport } from "./transport.ts";

/** Opens a transport over the platform WebSocket (browser, Electron renderer, Node 22+). */
export function connectWebSocket(url: string): Promise<Transport> {
  const socket = new WebSocket(url);
  return new Promise((resolve, reject) => {
    socket.addEventListener("open", () => resolve(wrapWebSocket(socket)), { once: true });
    socket.addEventListener("error", () => reject(new Error(`could not connect to ${url}`)), {
      once: true,
    });
  });
}

function wrapWebSocket(socket: WebSocket): Transport {
  return {
    send: (message) => socket.send(message),
    onMessage(listener) {
      const onMessage = (event: MessageEvent) => {
        if (typeof event.data === "string") listener(event.data);
      };
      socket.addEventListener("message", onMessage);
      return () => socket.removeEventListener("message", onMessage);
    },
    onClose(listener) {
      socket.addEventListener("close", listener);
      return () => socket.removeEventListener("close", listener);
    },
    close: () => socket.close(),
  };
}
