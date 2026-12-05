import type { AgentAdapter } from "../agent-session.ts";
import { codexHistory } from "./codex-history.ts";
import { codexChatOptions } from "./codex-options.ts";
import { openCodexSession } from "./codex-session.ts";

/** Codex, driven through the installed CLI's own app-server. */
export const codexAdapter: AgentAdapter = {
  agent: "codex",
  options: codexChatOptions,
  // The one command Kosmos runs for Codex itself: its app server has a call for it, and no list of others.
  commands: async () => [{ name: "compact", description: "Summarize the conversation so far to free up context", argumentHint: "" }],
  open: openCodexSession,
  history: codexHistory,
};
