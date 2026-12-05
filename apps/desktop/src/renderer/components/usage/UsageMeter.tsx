import type { ForecastedWindow } from "@kosmos/contracts";
import { Meter, MeterIndicator, MeterTrack } from "@ui-sdk/react/meter";
import { cn } from "@/lib/class-names";
import { type UsageTone, usageTone, wholePercent } from "./usage-presentation.ts";

// Calm while there's room; amber and red only once a limit is near, so color always means something.
// The colors themselves are derived in styles/tone.css.
export const TONE: Record<UsageTone, string> = {
  healthy: "tone-healthy",
  warning: "tone-warning",
  urgent: "tone-urgent",
};

export const TONE_TEXT: Record<UsageTone, string> = {
  healthy: "text-foreground",
  warning: "text-warning",
  urgent: "text-destructive",
};

const SIZE = {
  large: { track: "h-3", stripes: "", fill: "tone-glow" },
  small: { track: "h-1.25", stripes: "[--stripe:2px]", fill: "" },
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
  const { track, stripes, fill } = SIZE[size];
  return (
    <Meter value={used} min={0} max={100} aria-label={label} className={cn("block", className)}>
      <MeterTrack className={cn("relative block overflow-hidden rounded-full depth-well", track)}>
        {projected > used && (
          <span
            aria-hidden
            className={cn("absolute inset-y-0 left-0 rounded-full tone-stripes transition-[width] duration-500 ease-out", TONE[usageTone(projected)], stripes)}
            style={{ width: `${projected}%` }}
          />
        )}
        <MeterIndicator
          // Never thinner than it is tall, so a small share still reads as a bar rather than a dot.
          className={cn(
            "fill-in relative block h-full w-(--meter-value) min-w-[calc(var(--spacing)*2)] rounded-full tone-fill transition-[width] duration-500 ease-out",
            TONE[tone],
            fill,
            used === 0 && "hidden",
          )}
        />
      </MeterTrack>
    </Meter>
  );
}
