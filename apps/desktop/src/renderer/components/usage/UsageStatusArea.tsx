import type { AgentId } from "@kosmos/contracts";
import { useEffect } from "react";
import { useAgents } from "../../stores/agents-store.ts";
import { useUsage } from "../../stores/usage-store.ts";
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from "../ui/dropdown-menu.tsx";
import { UsageChip } from "./UsageChip.tsx";
import { useUsageSettings } from "./UsageMeter.tsx";
import { UsageRoster } from "./UsageRoster.tsx";
import { inAgentOrder } from "./usage-presentation.ts";

interface UsageStatusAreaProps {
  onSignIn(agentId: AgentId): void;
  onManageAgents(): void;
}

/** "Used | ✳ 12% ◎ 0% …": each agent's plan usage, opening the full roster. */
export function UsageStatusArea({ onSignIn, onManageAgents }: UsageStatusAreaProps) {
  const { providers, refreshing } = useUsage((state) => state.snapshot);
  const agents = useAgents((state) => state.agents);
  const { display } = useUsageSettings();
  useEffect(() => void useUsage.getState().load(), []);
  if (providers.length === 0) return null;

  const unit = display === "used" ? "Used" : "Remaining";
  return (
    <DropdownMenu modal={false}>
      <DropdownMenuTrigger
        aria-label="Usage"
        className="inline-flex h-full min-w-0 items-center gap-3.5 rounded-sm px-2 text-[11px] text-muted-foreground outline-none transition-colors hover:bg-muted focus-visible:ring-1 focus-visible:ring-ring data-popup-open:bg-muted"
      >
        <span className="inline-flex items-center gap-3.5">
          {unit}
          <span aria-hidden className="h-3 w-px bg-muted-foreground/60" />
        </span>
        {inAgentOrder(providers, agents).map((usage) => (
          <UsageChip key={usage.provider} usage={usage} display={display} />
        ))}
      </DropdownMenuTrigger>
      <DropdownMenuContent side="top" align="start" sideOffset={8} className="w-[440px] max-w-[calc(100vw-1rem)] p-0">
        <UsageRoster
          providers={providers}
          refreshing={refreshing}
          onRefresh={() => useUsage.getState().refresh(true)}
          onSignIn={onSignIn}
          onManageAgents={onManageAgents}
        />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
