import type { ProviderUsage } from "@kosmos/contracts";
import { ChevronRight, RefreshCw } from "lucide-react";
import { cn } from "@/lib/class-names";
import { useAgentName } from "../../stores/agents-store.ts";
import { AgentLogo } from "../agents/AgentLogo.tsx";
import { DropdownMenuItem } from "../ui/dropdown-menu.tsx";
import { pickSpotlight, useUsagePicks } from "./usage-picks.ts";
import { TONE_TEXT, UsageBar } from "./UsageMeter.tsx";
import { UsageSpotlight } from "./UsageSpotlight.tsx";
import {
  byMostUsed,
  countdownTimes,
  featuredProvider,
  formatResetDuration,
  shownWindow,
  statusLabel,
  usageTone,
  windowTitle,
  wholePercent,
} from "./usage-presentation.ts";
import { useResetCountdown } from "./use-reset-countdown.ts";

interface UsageRosterProps {
  readonly providers: readonly ProviderUsage[];
  readonly refreshing: boolean;
  onRefresh(): void;
  onManageAgents(): void;
}

/** The usage popover: the featured agent's card over one row per agent, most used first. */
export function UsageRoster({ providers, refreshing, onRefresh, onManageAgents }: UsageRosterProps) {
  const { spotlight } = useUsagePicks();
  const now = useResetCountdown(providers.flatMap((usage) => countdownTimes(usage.windows)));
  const featured = featuredProvider(providers, spotlight);
  return (
    <div className="w-full text-xs">
      <div className="flex items-center justify-between gap-2 px-3.5 py-2.5">
        <span className="text-[13px] leading-5 font-semibold text-foreground">Usage</span>
        <DropdownMenuItem
          closeOnClick={false}
          onClick={onRefresh}
          aria-label="Refresh usage"
          title="Refresh usage data"
          // The glyph, not its hover box, lines up with the numbers below.
          className="-mr-1 size-5 justify-center p-0 text-muted-foreground"
        >
          <RefreshCw className={cn("size-3", refreshing && "animate-spin")} />
        </DropdownMenuItem>
      </div>
      {featured ? <UsageSpotlight usage={featured} now={now} /> : <div className="border-t border-border/70" />}
      <div className="pt-0.5 pb-1.5">
        {byMostUsed(providers).map((usage) => (
          <UsageRow key={usage.provider} usage={usage} now={now} featured={usage === featured} />
        ))}
      </div>
      <div className="border-t border-border/70" />
      <DropdownMenuItem onClick={onManageAgents} className="w-full cursor-pointer justify-between rounded-none px-3.5 py-2.5 text-[13px] text-foreground">
        Manage Agents…
        <ChevronRight className="size-3.5 text-muted-foreground" />
      </DropdownMenuItem>
    </div>
  );
}

const ROW = "relative grid h-9 w-full grid-cols-[16px_minmax(0,1fr)_48px_84px_34px] items-center gap-2.5 rounded-none px-3.5";

/** One agent by its shown window; choosing it features it in the card above. */
function UsageRow({ usage, now, featured }: { readonly usage: ProviderUsage; readonly now: number; readonly featured: boolean }) {
  const name = useAgentName(usage.provider);
  const { pickedWindows } = useUsagePicks();
  const window = shownWindow(usage, pickedWindows[usage.provider]);
  const logo = <AgentLogo agentId={usage.provider} size={16} />;
  if (!window) {
    return (
      <div className={ROW}>
        {logo}
        <span className="truncate text-[13px] font-medium">
          {name}
          <span className="ml-1.5 font-normal text-muted-foreground">{statusLabel(usage, name)}</span>
        </span>
      </div>
    );
  }
  return (
    <DropdownMenuItem
      closeOnClick={false}
      onClick={() => pickSpotlight(usage.provider)}
      aria-current={featured || undefined}
      className={cn(
        ROW,
        "cursor-pointer",
        featured && "bg-foreground/[0.05] before:absolute before:inset-y-2.5 before:left-0 before:w-0.5 before:rounded-r-sm before:bg-foreground",
      )}
    >
      {logo}
      <span className="truncate text-[13px] font-medium text-foreground">
        {name}
        <span className="ml-1.5 font-normal text-muted-foreground">{windowTitle(window.windowMinutes)}</span>
      </span>
      <span className="text-right text-[11px] whitespace-nowrap text-muted-foreground/70 tabular-nums">
        {window.resetsAt !== null && formatResetDuration(window.resetsAt - now)}
      </span>
      <UsageBar window={window} size="small" label={`${name} usage`} />
      <span className={cn("text-right text-xs font-medium tabular-nums", TONE_TEXT[usageTone(window.usedPercent)])}>
        {wholePercent(window.usedPercent)}%
      </span>
    </DropdownMenuItem>
  );
}
