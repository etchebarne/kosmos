import { type AgentId, DEFAULT_SETTINGS } from "@kosmos/contracts";
import { useSettings } from "../../stores/settings-store.ts";

/** Which window each agent is shown by, and which agent the card features, as the user left them. */
export function useUsagePicks() {
  return useSettings((state) => state.settings?.usage) ?? DEFAULT_SETTINGS.usage;
}

/** The window the agent is shown by everywhere: its card, its row and its status bar chip. */
export function pickWindow(agentId: AgentId, windowMinutes: number): void {
  const settings = useSettings.getState();
  const picked = settings.settings?.usage.pickedWindows ?? {};
  settings.update({ usage: { pickedWindows: { ...picked, [agentId]: windowMinutes } } });
}

export function pickSpotlight(agentId: AgentId): void {
  useSettings.getState().update({ usage: { spotlight: agentId } });
}
