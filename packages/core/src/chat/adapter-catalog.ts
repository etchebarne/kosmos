import type { AgentId } from "@kosmos/contracts";
import { geminiAdapter } from "./acp/gemini-acp.ts";
import { grokAdapter } from "./acp/grok-acp.ts";
import { opencodeAdapter } from "./acp/opencode-acp.ts";
import type { AgentAdapter } from "./agent-session.ts";
import { claudeAdapter } from "./claude/claude-adapter.ts";
import { codexAdapter } from "./codex/codex-adapter.ts";

/** How each agent is driven: Claude Code through its SDK, Codex through its app server, the rest over ACP. */
export const agentAdapters: Readonly<Record<AgentId, AgentAdapter>> = {
  claude: claudeAdapter,
  codex: codexAdapter,
  gemini: geminiAdapter,
  opencode: opencodeAdapter,
  grok: grokAdapter,
};
