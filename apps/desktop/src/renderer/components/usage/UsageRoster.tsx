import type { AgentId, ProviderUsage, UsageDisplay } from "@kosmos/contracts";
import { ChevronRight, RefreshCw } from "lucide-react";
import { cn } from "@/lib/class-names";
import { useAgentName } from "../../stores/agents-store.ts";
import { AgentLogo } from "../agents/AgentLogo.tsx";
import { DropdownMenuItem, DropdownMenuSub, DropdownMenuSubContent, DropdownMenuSubTrigger } from "../ui/dropdown-menu.tsx";
import { ProviderDetails } from "./ProviderDetails.tsx";
import { UsageBar, UsageDisplayToggle, UsageValue, useUsageSettings } from "./UsageMeter.tsx";
import {
  byMostUsed,
  formatPlan,
  formatResetDuration,
  statusLabel,
  tightestWindow,
} from "./usage-presentation.ts";
import { useResetCountdown } from "./use-reset-countdown.ts";

const FOOTER_ROW = "w-full cursor-pointer justify-between rounded-none px-3.5 py-2.5 text-[13px] text-foreground";

interface UsageRosterProps {
  readonly providers: readonly ProviderUsage[];
  readonly refreshing: boolean;
  onRefresh(): void;
  onSignIn(agentId: AgentId): void;
  onManageAgents(): void;
}

/** The usage popover: one row per provider, most used first, each opening its details. */
export function UsageRoster({ providers, refreshing, onRefresh, onSignIn, onManageAgents }: UsageRosterProps) {
  const { display } = useUsageSettings();
  const now = useResetCountdown(providers.flatMap((usage) => usage.windows.map((window) => window.resetsAt)));
  return (
    <div className="w-full text-xs">
      <div className="flex items-center justify-between gap-2 pt-3 pr-3.5 pb-2 pl-3.5">
        <div className="flex min-w-0 items-center gap-1.5 text-muted-foreground">
          <span className="text-[13px] font-semibold text-foreground">Usage</span>
          <DropdownMenuItem
            closeOnClick={false}
            onClick={onRefresh}
            aria-label="Refresh rate limits"
            title="Refresh usage data"
            className="size-5 justify-center p-0"
          >
            <RefreshCw className={cn("size-3", refreshing && "animate-spin")} />
          </DropdownMenuItem>
        </div>
        <UsageDisplayToggle />
      </div>
      <div className="border-t border-border/70" />
      {byMostUsed(providers).map((usage) =>
        usage.failureKind === "not-signed-in" ? (
          <DropdownMenuItem key={usage.provider} onClick={() => onSignIn(usage.provider)} className="w-full cursor-pointer rounded-none px-3.5 py-2.5">
            <UsageRow usage={usage} display={display} now={now} signIn />
          </DropdownMenuItem>
        ) : (
          <DropdownMenuSub key={usage.provider}>
            <DropdownMenuSubTrigger className="w-full cursor-pointer gap-2 rounded-none px-3.5 py-2.5 [&>svg:last-child]:size-3.5 [&>svg:last-child]:text-muted-foreground">
              <UsageRow usage={usage} display={display} now={now} />
            </DropdownMenuSubTrigger>
            <DropdownMenuSubContent className="w-72 p-3">
              <ProviderDetails usage={usage} display={display} />
            </DropdownMenuSubContent>
          </DropdownMenuSub>
        ),
      )}
      <div className="border-t border-border/70" />
      <DropdownMenuItem onClick={onManageAgents} className={FOOTER_ROW}>
        Manage Agents…
        <ChevronRight className="size-3.5 text-muted-foreground" />
      </DropdownMenuItem>
    </div>
  );
}

interface UsageRowProps {
  readonly usage: ProviderUsage;
  readonly display: UsageDisplay;
  readonly now: number;
  readonly signIn?: boolean;
}

function UsageRow({ usage, display, now, signIn = false }: UsageRowProps) {
  const name = useAgentName(usage.provider);
  const plan = formatPlan(usage.plan, usage.provider);
  return (
    <div className="flex min-w-0 flex-1 items-center gap-2.5">
      <span className="flex size-5 shrink-0 items-center justify-center">
        <AgentLogo agentId={usage.provider} size={16} />
      </span>
      <span className="min-w-14 shrink truncate text-[13px] font-medium text-foreground">
        {name}
        {plan && <span className="font-normal text-muted-foreground"> · {plan}</span>}
      </span>
      {usage.windows.length === 0 ? (
        <>
          <span className="min-w-0 text-[11px] break-words text-muted-foreground">{statusLabel(usage, name)}</span>
          {signIn && (
            <span className="ml-auto shrink-0 rounded-md border bg-secondary px-2.5 py-0.5 text-xs text-foreground">Sign in</span>
          )}
        </>
      ) : (
        <RowSummary usage={usage} name={name} display={display} now={now} />
      )}
    </div>
  );
}

/** The tightest window's reset, bar and percentage. */
function RowSummary({ usage, name, display, now }: { readonly usage: ProviderUsage; readonly name: string; readonly display: UsageDisplay; readonly now: number }) {
  const headline = tightestWindow(usage);
  if (!headline) return null;
  return (
    <span className="ml-auto flex shrink-0 items-center gap-2">
      {headline.resetsAt !== null && (
        <span className="text-[11px] text-muted-foreground">{formatResetDuration(headline.resetsAt - now)}</span>
      )}
      <UsageBar usedPercent={headline.usedPercent} display={display} label={`${name} usage`} className="w-12" />
      <UsageValue usedPercent={headline.usedPercent} display={display} className="w-9 text-right text-[12px] font-medium" />
    </span>
  );
}
