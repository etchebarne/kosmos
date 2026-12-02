import type { ProviderUsage } from "@kosmos/contracts";
import { AlertTriangle } from "lucide-react";
import { cn } from "@/lib/class-names";
import { useAgentName } from "../../stores/agents-store.ts";
import { AgentLogo } from "../agents/AgentLogo.tsx";
import { useUsagePicks } from "./usage-picks.ts";
import { isNotice, isWaitingForAgent, shownWindow, statusLabel, wholePercent } from "./usage-presentation.ts";

/** One provider in the status bar: the percentage of the window it's shown by. */
export function UsageChip({ usage }: { readonly usage: ProviderUsage }) {
  const name = useAgentName(usage.provider);
  const { pickedWindows } = useUsagePicks();
  const icon = <AgentLogo agentId={usage.provider} size={12} />;
  const shown = shownWindow(usage, pickedWindows[usage.provider]);

  if (!shown) {
    if (usage.status === "idle") return <ChipText>{icon}···</ChipText>;
    if (isNotice(usage)) {
      return (
        <ChipText title={`${name}: ${statusLabel(usage, name)}`} className="opacity-60">
          {icon}--
        </ChipText>
      );
    }
    if (isWaitingForAgent(usage)) return <ChipText title={usage.error ?? undefined}>{icon}</ChipText>;
    return (
      <ChipText title={`${name}: ${statusLabel(usage, name)}`}>
        <AlertTriangle aria-hidden className="size-3" />
        {icon}
      </ChipText>
    );
  }

  // Old bars still deserve the warning; a wait on the agent is calm only while they're recent.
  const stale = usage.status === "error" && !isNotice(usage) && !isWaitingForAgent(usage);
  return (
    <span
      className="inline-flex items-center gap-[5px]"
      title={`${name} ${wholePercent(shown.usedPercent)}% used`}
    >
      {icon}
      <CompactPercent usedPercent={shown.usedPercent} />
      {stale && <AlertTriangle aria-hidden className="size-[11px] text-muted-foreground/80" />}
    </span>
  );
}

/** A regular-weight bright number with a smaller, dimmer unit. */
function CompactPercent({ usedPercent }: { readonly usedPercent: number }) {
  return (
    <span className="text-foreground tabular-nums">
      {wholePercent(usedPercent)}
      <span className="text-[0.82em] opacity-70">%</span>
    </span>
  );
}

function ChipText({ title, className, children }: { readonly title?: string | undefined; readonly className?: string; readonly children: React.ReactNode }) {
  return (
    <span title={title} className={cn("inline-flex items-center gap-1 text-muted-foreground", className)}>
      {children}
    </span>
  );
}
