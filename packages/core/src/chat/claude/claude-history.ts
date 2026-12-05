import { getSessionMessages } from "@anthropic-ai/claude-agent-sdk";
import { claudeConfigDir } from "../../agents/claude.ts";
import type { HistoryRequest, StoredConversation } from "../agent-session.ts";
import { collectConversation } from "../collected-items.ts";
import { messagesThroughLastCompaction } from "./claude-compacted-history.ts";
import { type ClaudeMessage, createClaudeTranscript } from "./claude-transcript.ts";

/**
 * A stored session's conversation: what Claude Code's own SDK reads from its transcript, after
 * whatever the session held before it was last compacted.
 */
export async function claudeHistory(request: HistoryRequest): Promise<StoredConversation> {
  const [earlier, current] = await Promise.all([
    messagesThroughLastCompaction(claudeConfigDir(request.runtime.env), request.nativeId).catch(() => []),
    getSessionMessages(request.nativeId, { dir: request.cwd }),
  ]);
  const messages = [...earlier, ...(current as unknown as ClaudeMessage[])];
  // Each item is dated by the stored message it came from; 0 where the transcript doesn't say.
  let at = 0;
  return collectConversation((sink) => {
    const transcript = createClaudeTranscript(sink, () => at);
    for (const message of messages) {
      at = Date.parse(String(message["timestamp"])) || 0;
      transcript.replay(message);
    }
  }, () => at, request.live);
}
