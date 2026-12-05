import type { AgentChatOptions, ModelOption } from "@kosmos/contracts";
import type { AgentRuntime } from "../../agents/agent-service.ts";
import { type CodexAppServer, withCodexAppServer } from "./codex-app-server.ts";
import { lookup, optional, record, records, text, type Wire } from "./codex-wire.ts";

const EFFORT_NAMES: Readonly<Record<string, string>> = { none: "None", minimal: "Minimal", low: "Low", medium: "Medium", high: "High", xhigh: "Extra high", max: "Max" };

/** Asks the installed Codex which models this account can use. */
export async function codexChatOptions(runtime: AgentRuntime): Promise<AgentChatOptions> {
  const models = await withCodexAppServer(runtime, listModels);
  const preferred = models.find((model) => model["isDefault"] === true) ?? models[0];
  return {
    agent: "codex",
    models: models.map(modelOption),
    defaultModel: preferred ? modelOption(preferred).id : null,
    accessModes: ["supervised", "acceptEdits", "auto", "full"],
    images: true,
  };
}

async function listModels(server: CodexAppServer): Promise<Wire[]> {
  const models: Wire[] = [];
  let cursor: string | null = null;
  do {
    const page = record(await server.request("model/list", { cursor }));
    models.push(...records(page["data"]));
    cursor = optional(page["nextCursor"]);
  } while (cursor);
  return models;
}

export function modelOption(model: Wire): ModelOption {
  const efforts = records(model["supportedReasoningEfforts"]).map((effort) => text(effort["reasoningEffort"]));
  return {
    id: text(model["model"]) || text(model["id"]),
    name: text(model["displayName"]) || text(model["model"]),
    description: optional(model["description"]) || null,
    efforts: efforts.filter(Boolean).map((id) => ({ id, name: lookup(EFFORT_NAMES, id) ?? id })),
    defaultEffort: optional(model["defaultReasoningEffort"]),
  };
}
