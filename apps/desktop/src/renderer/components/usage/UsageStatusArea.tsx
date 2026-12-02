import { useEffect } from "react";
import { useAgents } from "../../stores/agents-store.ts";
import { useUsage } from "../../stores/usage-store.ts";
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from "../ui/dropdown-menu.tsx";
import { UsageChip } from "./UsageChip.tsx";
import { UsageRoster } from "./UsageRoster.tsx";
import { inAgentOrder } from "./usage-presentation.ts";

/** "✳ 12% ◎ 0% …": each agent's usage, opening the full roster. */
export function UsageStatusArea({ onManageAgents }: { onManageAgents(): void }) {
  const { providers, refreshing } = useUsage((state) => state.snapshot);
  const agents = useAgents((state) => state.agents);
  useEffect(() => void useUsage.getState().load(), []);
  if (providers.length === 0) return null;

  return (
    <DropdownMenu modal={false}>
      <DropdownMenuTrigger
        aria-label="Usage"
        className="inline-flex h-full min-w-0 items-center gap-3.5 rounded-sm px-2 text-[11px] text-muted-foreground outline-none transition-colors hover:bg-muted focus-visible:ring-1 focus-visible:ring-ring data-popup-open:bg-muted"
      >
        {inAgentOrder(providers, agents).map((usage) => (
          <UsageChip key={usage.provider} usage={usage} />
        ))}
      </DropdownMenuTrigger>
      <DropdownMenuContent side="top" align="start" sideOffset={8} className="w-[440px] max-w-[calc(100vw-1rem)] p-0">
        <UsageRoster
          providers={providers}
          refreshing={refreshing}
          onRefresh={() => useUsage.getState().refresh(true)}
          onManageAgents={onManageAgents}
        />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
