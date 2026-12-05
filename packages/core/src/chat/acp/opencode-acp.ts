import { homedir } from "node:os";
import type { AgentChatOptions, ModelOption } from "@kosmos/contracts";
import type { AgentRuntime } from "../../agents/agent-service.ts";
import type { Environment } from "../../host/child-environment.ts";
import { acpAdapter } from "./acp-adapter.ts";
import { type AcpChoice, readConfig, settingCall, settingEfforts } from "./acp-config.ts";
import { AcpError, METHOD_NOT_FOUND } from "./acp-connection.ts";
import type { AcpFlavor } from "./acp-flavor.ts";
import { type AcpLink, openAcpLink } from "./acp-link.ts";
import { record } from "./acp-message.ts";

/** OpenCode allows these unless its config says otherwise; asked, the access mode gets to answer. */
const ASKED_PERMISSIONS = { bash: "ask", edit: "ask", webfetch: "ask" };

const opencodeFlavor: AcpFlavor = {
  agent: "opencode",
  name: "OpenCode",
  // `acp` runs its own server inside the process, so nothing is left running once it is closed.
  args: ["acp"],
  environment: askingEnvironment,
};

/** The environment with OpenCode told, on top of whatever config it was already given there, to ask. */
export function askingEnvironment(env: Environment): Environment {
  const given = parsedConfig(env["OPENCODE_CONFIG_CONTENT"]);
  const permission = { ...record(given["permission"]), ...ASKED_PERMISSIONS };
  return { ...env, OPENCODE_CONFIG_CONTENT: JSON.stringify({ ...given, permission }) };
}

function parsedConfig(content: string | undefined): Readonly<Record<string, unknown>> {
  try {
    return record(JSON.parse(content ?? "{}"));
  } catch {
    return {};
  }
}

/**
 * OpenCode only says what it offers on a session, and a model's reasoning levels only once the
 * session is on that model. So a session is created, moved through every model, and deleted again.
 */
async function opencodeChatOptions(runtime: AgentRuntime): Promise<AgentChatOptions> {
  const link = await openAcpLink(
    { flavor: opencodeFlavor, runtime, cwd: homedir(), resume: null, access: "supervised" },
    { updated: () => undefined, replayed: () => undefined, requested: () => Promise.reject(new AcpError("Not available while listing models.", METHOD_NOT_FOUND)) },
  );
  try {
    const choices = link.config.model?.choices ?? [];
    const models: ModelOption[] = [];
    for (const choice of choices) models.push(await modelOption(link, choice));
    return { agent: "opencode", models, defaultModel: link.config.model?.current ?? null, accessModes: ["supervised", "acceptEdits", "full"], images: link.images };
  } finally {
    await link.connection.request("session/delete", { sessionId: link.sessionId }).catch(() => undefined);
    link.connection.close();
  }
}

async function modelOption(link: AcpLink, choice: AcpChoice): Promise<ModelOption> {
  // Asked of every model, the current one included: its setting says where it stands.
  const call = settingCall(link.sessionId, "model", { ...link.config.model!, current: null }, choice.id)!;
  const config = readConfig(await link.connection.request(call.method, call.params).catch(() => ({})));
  return { id: choice.id, name: choice.name, description: choice.description, ...settingEfforts(config.effort) };
}

/** OpenCode, over `opencode acp`. */
export const opencodeAdapter = acpAdapter(opencodeFlavor, opencodeChatOptions);
