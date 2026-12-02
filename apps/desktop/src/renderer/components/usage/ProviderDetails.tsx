import type { ProviderUsage, UsageDisplay, UsageWindow } from "@kosmos/contracts";
import { useAgentName } from "../../stores/agents-store.ts";
import { AgentLogo } from "../agents/AgentLogo.tsx";
import { UsageBar, UsageValue } from "./UsageMeter.tsx";
import { resetsIn, statusLabel, windowTitle } from "./usage-presentation.ts";
import { useResetCountdown } from "./use-reset-countdown.ts";

/** A provider's card: every window with its reset and a bar colored by how much is spent. */
export function ProviderDetails({ usage, display }: { readonly usage: ProviderUsage; readonly display: UsageDisplay }) {
  const now = useResetCountdown(usage.windows.map((window) => window.resetsAt));
  const name = useAgentName(usage.provider);
  const header = (
    <div className="flex items-center gap-1.5 text-[13px] font-medium text-foreground">
      <AgentLogo agentId={usage.provider} size={13} />
      {name}
    </div>
  );

  if (usage.status === "unavailable") {
    return (
      <div className="space-y-1 text-xs">
        {header}
        <div className="text-muted-foreground">{usage.error ?? "Unavailable"}</div>
      </div>
    );
  }
  if (usage.windows.length === 0) {
    return (
      <div className="space-y-2 text-xs">
        {header}
        {usage.status === "idle" ? (
          <div className="text-muted-foreground">No data available</div>
        ) : (
          <FailureMessage label={statusLabel(usage, name)} message={usage.error} />
        )}
      </div>
    );
  }
  return (
    <div className="space-y-3 text-xs">
      {header}
      {usage.windows.map((window) => (
        <WindowSection key={window.windowMinutes} window={window} display={display} now={now} />
      ))}
      {usage.error && <FailureMessage label="Refresh failed — showing cached data" message={usage.error} />}
    </div>
  );
}

function WindowSection({ window, display, now }: { readonly window: UsageWindow; readonly display: UsageDisplay; readonly now: number }) {
  const caption = resetsIn(window, now);
  return (
    <div className="space-y-1.5">
      <div className="flex items-baseline justify-between gap-2">
        <span className="min-w-0 truncate">
          <span className="font-semibold text-foreground">{windowTitle(window.windowMinutes)}</span>
          {caption && <span className="text-muted-foreground"> · {caption}</span>}
        </span>
        <UsageValue usedPercent={window.usedPercent} display={display} className="shrink-0 font-semibold text-foreground" />
      </div>
      <UsageBar usedPercent={window.usedPercent} display={display} label={`${windowTitle(window.windowMinutes)} usage`} className="h-1.5 w-full" />
    </div>
  );
}

function FailureMessage({ label, message }: { readonly label: string; readonly message: string | null }) {
  return (
    <div className="space-y-0.5">
      <div className="text-[11px] font-medium text-foreground/85">{label}</div>
      {message && message !== label && <div className="text-muted-foreground">{message}</div>}
    </div>
  );
}
