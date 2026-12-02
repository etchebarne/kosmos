import type { AgentId } from "@kosmos/contracts";
import type { Environment } from "../host/child-environment.ts";
import type { TranscriptCache } from "./transcript-cache.ts";

/** A thread as an agent's store holds it, before Kosmos places it in a project. */
export interface NativeThread {
  readonly nativeId: string;
  readonly title: string;
  readonly cwd: string;
  readonly branch: string | null;
  readonly createdAt: number;
  readonly updatedAt: number;
}

export interface ThreadSourceContext {
  readonly env: Environment;
  readonly cache: TranscriptCache;
}

/** Lists one agent's threads from its own store; an agent never used here lists none. */
export interface ThreadSource {
  readonly agent: AgentId;
  list(context: ThreadSourceContext): Promise<NativeThread[]>;
}

const MAX_TITLE_LENGTH = 100;

/** A title from a prompt: its first non-empty line, cut to length on a character boundary. */
export function titleFromPrompt(text: string): string | null {
  const line = text
    .split("\n")
    .map((part) => part.trim())
    .find((part) => part !== "");
  if (!line) return null;
  const characters = [...line];
  return characters.length <= MAX_TITLE_LENGTH ? line : `${characters.slice(0, MAX_TITLE_LENGTH - 1).join("")}…`;
}

export const UNTITLED = "Untitled thread";
