import type { AgentAdapter } from "../agent-session.ts";
import { claudeHistory } from "./claude-history.ts";
import { claudeChatOptions, claudeSlashCommands } from "./claude-options.ts";
import { openClaudeSession } from "./claude-session.ts";

/** Claude Code, driven through Anthropic's Agent SDK on the installed CLI. */
export const claudeAdapter: AgentAdapter = {
  agent: "claude",
  options: claudeChatOptions,
  commands: claudeSlashCommands,
  open: openClaudeSession,
  history: claudeHistory,
};
