import { homedir } from "node:os";
import type { AgentChatOptions } from "@kosmos/contracts";
import type { AgentRuntime } from "../../agents/agent-service.ts";
import { acpAdapter } from "./acp-adapter.ts";
import { modelOptions } from "./acp-config.ts";
import type { AcpFlavor } from "./acp-flavor.ts";
import { askAcpAgent } from "./acp-link.ts";
import { optional, record } from "./acp-message.ts";

const grokFlavor: AcpFlavor = {
  agent: "grok",
  name: "Grok Build",
  // Never through a shared leader: that is a background process which would outlive Kosmos.
  args: ["agent", "--no-leader", "stdio"],
  // Both are always said, so a session doesn't take always-approve from the user's own Grok config:
  // it asks, and the access mode answers. Auto is Grok's own review of each call.
  sessionMeta: (access) => ({ yoloMode: false, autoMode: access === "auto" }),
};

/** Grok lists its models, each with its reasoning levels, when it says hello: no session is needed. */
async function grokChatOptions(runtime: AgentRuntime): Promise<AgentChatOptions> {
  const agent = await askAcpAgent(grokFlavor, runtime, homedir());
  const models = record(record(agent["_meta"])["modelState"]);
  return {
    agent: "grok",
    models: modelOptions({ models }),
    defaultModel: optional(models["currentModelId"]),
    accessModes: ["supervised", "acceptEdits", "auto", "full"],
    images: record(record(agent["agentCapabilities"])["promptCapabilities"])["image"] === true,
  };
}

/** Grok Build, over `grok agent stdio`. */
export const grokAdapter = acpAdapter(grokFlavor, grokChatOptions);
