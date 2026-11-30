import { events, methods, type Events, type Methods } from "@kosmos/contracts";
import { connectWebSocket, createClient, type Client } from "@kosmos/rpc";

export type ServerClient = Client<Methods, Events>;

let client: Promise<ServerClient> | undefined;

/** One shared connection to the server for the whole renderer. */
export function serverClient(): Promise<ServerClient> {
  client ??= connect();
  return client;
}

async function connect(): Promise<ServerClient> {
  const { url } = await window.kosmos.serverConnection();
  return createClient({ methods, events }, await connectWebSocket(url));
}
