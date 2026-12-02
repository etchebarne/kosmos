import type { ForecastedWindow } from "@kosmos/contracts";
import type { CSSProperties } from "react";
import { cn } from "@/lib/class-names";
import { type UsageTone, usageTone, wholePercent } from "./usage-presentation.ts";

// Calm while there's room; amber and red only once a limit is near, so color always means something.
// Opaque, so the forecast stripes running under the fill never show through it.
const TONE_FILL: Record<UsageTone, string> = {
  healthy: "from-[color-mix(in_oklab,var(--foreground)_82%,var(--popover))] to-[color-mix(in_oklab,var(--foreground)_62%,var(--popover))]",
  warning: "from-[color-mix(in_oklab,var(--warning),white_30%)] to-warning",
  urgent: "from-[color-mix(in_oklab,var(--destructive),white_30%)] to-destructive",
};

export const TONE_COLOR: Record<UsageTone, string> = {
  healthy: "var(--muted-foreground)",
  warning: "var(--warning)",
  urgent: "var(--destructive)",
};

export const TONE_TEXT: Record<UsageTone, string> = {
  healthy: "text-foreground",
  warning: "text-warning",
  urgent: "text-destructive",
};

const SIZE = {
  large: { track: "h-3 bg-foreground/[0.07] shadow-[inset_0_1px_2px_rgb(0_0_0/0.35)]", stripe: 3 },
  small: { track: "h-[5px] bg-foreground/[0.07]", stripe: 2 },
} as const;

interface UsageBarProps {
  readonly window: ForecastedWindow;
  /** What the bar measures, for screen readers. */
  readonly label: string;
  readonly size: keyof typeof SIZE;
  readonly className?: string;
}

/**
 * A track filled to what's used, toned by how close the limit is. Past the fill, stripes reach to
 * where the forecast lands at the reset; they start under the fill so the two read as one bar.
 */
export function UsageBar({ window, label, size, className }: UsageBarProps) {
  const used = wholePercent(window.usedPercent);
  const tone = usageTone(window.usedPercent);
  const projected = window.forecast ? wholePercent(window.forecast.projectedPercent) : used;
  const { track, stripe } = SIZE[size];
  return (
    <span
      role="meter"
      aria-label={label}
      aria-valuenow={used}
      aria-valuemin={0}
      aria-valuemax={100}
      className={cn("relative block overflow-hidden rounded-full", track, className)}
    >
      {projected > used && (
        <span
          aria-hidden
          className="absolute inset-y-0 left-0 rounded-full transition-[width] duration-500 ease-out"
          style={{ width: `${projected}%`, background: projection(TONE_COLOR[usageTone(projected)], stripe) }}
        />
      )}
      <span
        // Never thinner than it is tall, so a small share still reads as a bar rather than a dot.
        className={cn(
          "fill-in relative block h-full min-w-[calc(var(--spacing)*2)] rounded-full bg-linear-to-r transition-[width] duration-500 ease-out",
          TONE_FILL[tone],
          used === 0 && "hidden",
        )}
        style={{ width: `${used}%`, ...(size === "large" ? glow(tone) : {}) }}
      />
    </span>
  );
}

/** Fine stripes over a faint wash of the same color, so the forecast reads as one shape rather than loose slivers. */
function projection(color: string, width: number): string {
  const stripe = `color-mix(in oklab, ${color} 45%, transparent)`;
  const wash = `color-mix(in oklab, ${color} 14%, transparent)`;
  return `repeating-linear-gradient(-45deg, ${stripe} 0 ${width}px, transparent ${width}px ${width * 2}px), ${wash}`;
}

function glow(tone: UsageTone): CSSProperties {
  return { boxShadow: `0 0 14px color-mix(in oklab, ${TONE_COLOR[tone]} ${tone === "healthy" ? 15 : 45}%, transparent)` };
}
