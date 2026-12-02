import type { ForecastedWindow } from "@kosmos/contracts";
import { cn } from "@/lib/class-names";
import { formatResetDuration, type Pace, paceOf, paceTone, type UsageTone } from "./usage-presentation.ts";

const PILL_TONE: Record<UsageTone, string> = {
  healthy: "bg-success/15 text-success-foreground",
  warning: "bg-warning/15 text-warning-foreground",
  urgent: "bg-destructive/15 text-destructive-foreground",
};

/** Where the window is heading at this pace; nothing while it's too early to tell. */
export function PacePill({ window, now }: { readonly window: ForecastedWindow; readonly now: number }) {
  const pace = paceOf(window, now);
  if (!pace) return null;
  return (
    <span
      title={paceHint(pace)}
      className={cn("inline-flex h-[18px] shrink-0 items-center gap-1.5 rounded-full px-2 text-[10.5px] font-medium whitespace-nowrap", PILL_TONE[paceTone(pace)])}
    >
      <span aria-hidden className="size-[5px] rounded-full bg-current" />
      {paceText(pace)}
    </span>
  );
}

function paceText(pace: Pace): string {
  if (pace.kind === "reached") return "Limit reached";
  if (pace.kind === "runs-out") return `Out in ~${formatResetDuration(pace.inMs)}`;
  return `On pace for ${pace.projectedPercent}%`;
}

function paceHint(pace: Pace): string {
  if (pace.kind === "reached") return "This limit is used up until it resets";
  if (pace.kind === "runs-out") return "At this pace, the limit runs out before it resets";
  return `At this pace, ${pace.projectedPercent}% used by the time it resets`;
}
