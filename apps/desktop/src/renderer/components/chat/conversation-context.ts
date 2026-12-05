import type { ToolItem } from "@kosmos/contracts";
import { createContext, useContext } from "react";

export interface ConversationContextValue {
  readonly threadId: string;
  readonly cwd: string;
  /** Each subagent's own calls, by the id of the call that ran it. */
  readonly children: ReadonlyMap<string, readonly ToolItem[]>;
}

export const ConversationContext = createContext<ConversationContextValue | null>(null);

/** What every row of a conversation needs to know about the thread it's in. */
export function useConversation(): ConversationContextValue {
  const value = useContext(ConversationContext);
  if (!value) throw new Error("Rendered outside a conversation.");
  return value;
}
