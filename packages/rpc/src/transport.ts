/** A bidirectional text channel; WebSocket, Unix socket and in-memory pipes all fit. */
export interface Transport {
  send(message: string): void;
  onMessage(listener: (message: string) => void): () => void;
  onClose(listener: () => void): () => void;
  close(): void;
}
