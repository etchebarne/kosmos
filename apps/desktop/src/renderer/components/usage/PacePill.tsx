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
      className={cn("inline-flex h-4.5 shrink-0 items-center gap-1.5 rounded-full px-2 text-caption font-medium whitespace-nowrap", PILL_TONE[paceTone(pace)])}
    >
      <span aria-hidden className="size-1.25 rounded-full bg-current" />
      {paceText(pace)}
    </span>
  );
}

function paceText(pace: Pace): string {
  if (pace.kind === "reached") return "Limit reached";
  if (pace.kind === "runs-out") return `Out in ~${formatResetDuration(pace.inMs)}`;
  return `On pace for ${pace.projectedPercent}%`;
}
