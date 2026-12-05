import type { ChatUsage } from "@kosmos/contracts";
import { formatTokens } from "../chat/chat-presentation.ts";

const RADIUS = 6;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

/** How full the model's context is, as a ring; the numbers are on hover. */
export function ContextMeter({ usage }: { readonly usage: ChatUsage | null }) {
  if (!usage?.max) return null;
  const fraction = Math.min(1, usage.used / usage.max);
  const label = `${formatTokens(usage.used)} of ${formatTokens(usage.max)} tokens of context used`;
  return (
    <span role="img" aria-label={label} title={label} className={fraction > 0.85 ? "text-warning" : "text-muted-foreground"}>
      <svg viewBox="0 0 16 16" className="size-4 -rotate-90">
        <circle cx="8" cy="8" r={RADIUS} fill="none" strokeWidth="2" className="stroke-border" />
        <circle cx="8" cy="8" r={RADIUS} fill="none" strokeWidth="2" strokeLinecap="round" stroke="currentColor" strokeDasharray={CIRCUMFERENCE} strokeDashoffset={CIRCUMFERENCE * (1 - fraction)} />
      </svg>
    </span>
  );
}
