import { homedir } from "node:os";
import type { AgentChatOptions, ModelOption } from "@kosmos/contracts";
import type { AgentRuntime } from "../../agents/agent-service.ts";
import { runCommand } from "../../host/run-command.ts";
import { acpAdapter } from "./acp-adapter.ts";
import type { AcpFlavor } from "./acp-flavor.ts";

const LIST_MODELS_TIMEOUT_MS = 30_000;

const geminiFlavor: AcpFlavor = {
  agent: "gemini",
  name: "Gemini CLI",
  args: ["--acp"],
  modes: { supervised: "default", acceptEdits: "autoEdit", full: "yolo" },
};

/**
 * Asked of the CLI's own listing: Gemini writes a chat file for every ACP session, even one that
 * is never prompted. A listing that fails leaves the choice of model to Gemini.
 */
async function geminiChatOptions(runtime: AgentRuntime): Promise<AgentChatOptions> {
  // Gemini registers the folder it is run in as a project; the home folder is the one it knows anyway.
  const listing = await runCommand(runtime.executable, ["--list-models"], { env: runtime.env, timeoutMs: LIST_MODELS_TIMEOUT_MS, cwd: homedir() }).catch(() => null);
  const models = listing?.exitCode === 0 ? parseGeminiModels(listing.stdout) : [];
  return { agent: "gemini", models, defaultModel: models[0]?.id ?? null, accessModes: ["supervised", "acceptEdits", "full"], images: true };
}

/** `gemini --list-models`: an `id (name)` line per model, with indented details under it. */
export function parseGeminiModels(listing: string): ModelOption[] {
  const models: ModelOption[] = [];
  for (const line of listing.split("\n")) {
    const model = /^(\S+) \((.+)\)\s*$/.exec(line);
    const description = /^\s+Description:\s+(.+)$/.exec(line);
    const last = models.at(-1);
    if (model) models.push({ id: model[1]!, name: model[2]!, description: null, efforts: [], defaultEffort: null });
    else if (description && last) models[models.length - 1] = { ...last, description: description[1]!.trim() };
  }
  return models;
}

/** Gemini CLI, over `gemini --acp`. */
export const geminiAdapter = acpAdapter(geminiFlavor, geminiChatOptions);
