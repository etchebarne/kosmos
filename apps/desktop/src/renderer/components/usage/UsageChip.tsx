import type { ProviderUsage } from "@kosmos/contracts";
import { AlertTriangle } from "lucide-react";
import { cn } from "@/lib/class-names";
import { AgentLogo } from "../agents/AgentLogo.tsx";
import { useUsagePicks } from "./usage-picks.ts";
import { isNotice, isWaitingForAgent, shownWindow, wholePercent } from "./usage-presentation.ts";

/** One provider in the status bar: the percentage of the window it's shown by. */
export function UsageChip({ usage }: { readonly usage: ProviderUsage }) {
  const { pickedWindows } = useUsagePicks();
  const icon = <AgentLogo agentId={usage.provider} size={12} />;
  const shown = shownWindow(usage, pickedWindows[usage.provider]);

  if (!shown) {
    if (usage.status === "idle") return <ChipText>{icon}···</ChipText>;
    if (isNotice(usage)) {
      return (
        <ChipText className="opacity-60">
          {icon}--
        </ChipText>
      );
    }
    if (isWaitingForAgent(usage)) return <ChipText>{icon}</ChipText>;
    return (
      <ChipText>
        <AlertTriangle aria-hidden className="size-3" />
        {icon}
      </ChipText>
    );
  }

  // Old bars still deserve the warning; a wait on the agent is calm only while they're recent.
  const stale = usage.status === "error" && !isNotice(usage) && !isWaitingForAgent(usage);
  return (
    <span
      className="inline-flex items-center gap-1.25"
    >
      {icon}
      <CompactPercent usedPercent={shown.usedPercent} />
      {stale && <AlertTriangle aria-hidden className="size-2.75 text-faint-foreground" />}
    </span>
  );
}

/** A regular-weight bright number with a smaller, dimmer unit. */
function CompactPercent({ usedPercent }: { readonly usedPercent: number }) {
  return (
    <span className="text-foreground tabular-nums">
      {wholePercent(usedPercent)}
      <span className="text-unit opacity-70">%</span>
    </span>
  );
}

function ChipText({ className, children }: { readonly className?: string; readonly children: React.ReactNode }) {
  return (
    <span className={cn("inline-flex items-center gap-1 text-muted-foreground", className)}>
      {children}
    </span>
  );
}
