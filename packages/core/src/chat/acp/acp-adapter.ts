import type { AgentChatOptions } from "@kosmos/contracts";
import type { AgentRuntime } from "../../agents/agent-service.ts";
import type { AgentAdapter } from "../agent-session.ts";
import type { AcpFlavor } from "./acp-flavor.ts";
import { acpHistory } from "./acp-history.ts";
import { openAcpSession } from "./acp-session.ts";

/**
 * An agent driven over the Agent Client Protocol. Sessions and history work the same for all of
 * them; what the composer can offer is asked in whichever way leaves no empty thread behind.
 */
export function acpAdapter(flavor: AcpFlavor, options: (runtime: AgentRuntime) => Promise<AgentChatOptions>): AgentAdapter {
  return {
    agent: flavor.agent,
    options,
    open: (request) => openAcpSession(flavor, request),
    history: (request) => acpHistory(flavor, request),
  };
}
