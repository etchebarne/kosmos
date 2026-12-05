import type { AccessMode, AgentChatOptions, AgentId, ChatSettings, ModelOption, TurnSelection } from "@kosmos/contracts";

export interface ResolvedSelection {
  readonly selection: TurnSelection;
  /** The chosen model as the agent describes it; null until the agent has listed its models. */
  readonly model: ModelOption | null;
}

/**
 * What a turn would run with: the user's last choices for this agent, kept only where the agent
 * still offers them. A remembered model or effort that's gone falls back to the agent's default.
 */
export function resolveSelection(chat: ChatSettings, agentId: AgentId, options: AgentChatOptions | undefined): ResolvedSelection {
  if (!options) return { selection: { model: chat.models[agentId] ?? null, effort: chat.efforts[agentId] ?? null, access: chat.access }, model: null };
  const model = options.models.find((candidate) => candidate.id === chat.models[agentId]) ?? options.models.find((candidate) => candidate.id === options.defaultModel) ?? options.models[0] ?? null;
  const effort = model?.efforts.find((candidate) => candidate.id === chat.efforts[agentId])?.id ?? null;
  return { selection: { model: model?.id ?? null, effort, access: offeredAccess(chat.access, options.accessModes) }, model };
}

const STRICTEST_FIRST: readonly AccessMode[] = ["supervised", "acceptEdits", "auto", "full"];

/** The wanted mode, or the loosest one the agent has that is no looser than it. */
export function offeredAccess(wanted: AccessMode, offered: readonly AccessMode[]): AccessMode {
  if (offered.includes(wanted) || offered.length === 0) return wanted;
  const stricter = STRICTEST_FIRST.slice(0, STRICTEST_FIRST.indexOf(wanted)).findLast((mode) => offered.includes(mode));
  return stricter ?? STRICTEST_FIRST.find((mode) => offered.includes(mode))!;
}

export const ACCESS_MODES: Readonly<Record<AccessMode, { readonly label: string; readonly detail: string }>> = {
  supervised: { label: "Supervised", detail: "Asks before commands and edits" },
  acceptEdits: { label: "Accept edits", detail: "Edits freely, asks before commands" },
  auto: { label: "Auto", detail: "Approves routine actions itself" },
  full: { label: "Full access", detail: "Never asks" },
};
