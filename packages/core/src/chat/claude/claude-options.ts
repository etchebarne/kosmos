import { type ModelInfo, type Options, query, type SDKUserMessage } from "@anthropic-ai/claude-agent-sdk";
import type { AgentChatOptions, ModelOption, SlashCommand } from "@kosmos/contracts";
import type { AgentRuntime } from "../../agents/agent-service.ts";
import { claudeEnvironment } from "./claude-environment.ts";
import { claudeCommands } from "./claude-transcript.ts";

const EFFORT_NAMES: Readonly<Record<string, string>> = { low: "Low", medium: "Medium", high: "High", xhigh: "Extra high", max: "Max" };

/**
 * Asks the installed Claude Code which models this account can use. The session it starts for
 * that is never given a prompt, so it makes no request and leaves no transcript.
 */
export async function claudeChatOptions(runtime: AgentRuntime): Promise<AgentChatOptions> {
  const { models } = await askClaude(runtime, { mcpServers: {}, strictMcpConfig: true });
  return { agent: "claude", models: models.map(modelOption), defaultModel: models[0]?.value ?? null, accessModes: ["supervised", "acceptEdits", "auto", "full"], images: true };
}

/** The commands and skills Claude Code offers in a folder, the project's own among them. */
export async function claudeSlashCommands(runtime: AgentRuntime, cwd: string): Promise<SlashCommand[]> {
  const { commands } = await askClaude(runtime, { cwd });
  return claudeCommands(commands);
}

/** What a session says of itself as it starts, from one that is closed again without a prompt. */
async function askClaude(runtime: AgentRuntime, options: Pick<Options, "cwd" | "mcpServers" | "strictMcpConfig">) {
  const probe = query({ prompt: neverPrompts(), options: { pathToClaudeCodeExecutable: runtime.executable, env: claudeEnvironment(runtime.env), persistSession: false, ...options } });
  try {
    return await probe.initializationResult();
  } finally {
    probe.close();
  }
}

export function modelOption(model: ModelInfo): ModelOption {
  return {
    id: model.value,
    name: model.displayName,
    description: model.description || null,
    efforts: (model.supportedEffortLevels ?? []).map((id) => ({ id, name: EFFORT_NAMES[id] ?? id })),
    defaultEffort: null,
  };
}

/** A prompt stream that stays open and never yields, so the session starts but nothing is sent. */
function neverPrompts(): AsyncIterable<SDKUserMessage> {
  return { [Symbol.asyncIterator]: () => ({ next: () => new Promise<IteratorResult<SDKUserMessage>>(() => undefined) }) };
}
