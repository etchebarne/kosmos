import type { ChatItem } from "@kosmos/contracts";
import type { HistoryRequest, StoredConversation } from "../agent-session.ts";
import { collectItems } from "../collected-items.ts";
import { AcpError, METHOD_NOT_FOUND } from "./acp-connection.ts";
import type { AcpFlavor } from "./acp-flavor.ts";
import { openAcpLink } from "./acp-link.ts";
import type { Json } from "./acp-message.ts";
import { createAcpTranscript } from "./acp-transcript.ts";

/**
 * A stored session's conversation, as the agent itself plays it back when the session is loaded.
 * The agent is started for that alone and closed again.
 */
export async function acpHistory(flavor: AcpFlavor, request: HistoryRequest): Promise<StoredConversation> {
  const replayed: Json[] = [];
  const link = await openAcpLink(
    { flavor, runtime: request.runtime, cwd: request.cwd, resume: request.nativeId, access: "supervised", replay: true },
    { updated: () => undefined, replayed: (update) => void replayed.push(update), requested: () => Promise.reject(new AcpError("Not available while reading history.", METHOD_NOT_FOUND)) },
  );
  link.connection.close();
  // An agent playing a session back says what was said, not how full it left the context.
  return { items: replayedItems(replayed), usage: null, cacheExpiresAt: null };
}

export function replayedItems(updates: readonly Json[]): ChatItem[] {
  return collectItems((sink) => {
    const transcript = createAcpTranscript(sink, { scope: "history", stored: true, now: () => 0 });
    for (const update of updates) transcript.handle(update);
    transcript.endTurn();
  });
}
