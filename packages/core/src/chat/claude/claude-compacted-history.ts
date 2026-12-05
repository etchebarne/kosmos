import { readFile } from "node:fs/promises";
import { claudeTranscriptPath, jsonLines } from "../../threads/claude-threads.ts";
import type { ClaudeMessage } from "./claude-transcript.ts";

/**
 * What a session's transcript holds up to and including its last compaction, oldest first; empty
 * for one never compacted. Claude Code's own reader starts after that point, since the model no
 * longer has what came before; the conversation as the user had it still does.
 */
export async function messagesThroughLastCompaction(configDir: string, sessionId: string): Promise<ClaudeMessage[]> {
  const path = await claudeTranscriptPath(configDir, sessionId);
  return path ? throughLastCompaction([...jsonLines(await readFile(path, "utf8"))]) : [];
}

/**
 * Each record names the one before it. A compaction starts a new chain, and its boundary names
 * where the old one ended, so walking back from the last boundary crosses every earlier one.
 */
export function throughLastCompaction(records: readonly ClaudeMessage[]): ClaudeMessage[] {
  const byId = new Map(records.filter((record) => typeof record["uuid"] === "string").map((record) => [record["uuid"] as string, record]));
  const chain: ClaudeMessage[] = [];
  const walked = new Set<ClaudeMessage>();
  let record = records.findLast(isBoundary);
  while (record && !walked.has(record)) {
    walked.add(record);
    chain.push(record);
    record = byId.get(String(record["parentUuid"] ?? record["logicalParentUuid"]));
  }
  return chain.toReversed().filter(isConversation);
}

function isBoundary(record: ClaudeMessage): boolean {
  return record["type"] === "system" && record["subtype"] === "compact_boundary" && record["isSidechain"] !== true;
}

/** What was said and done, and the compactions between; a summary a compaction left stands in for nothing here. */
function isConversation(record: ClaudeMessage): boolean {
  if (record["isSidechain"] === true || record["isCompactSummary"] === true) return false;
  return record["type"] === "user" || record["type"] === "assistant" || isBoundary(record);
}
