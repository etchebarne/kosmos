import type { UsageDisplay } from "@kosmos/contracts";
import { ArrowUpDown } from "lucide-react";
import { cn } from "@/lib/class-names";
import { useSettings } from "../../stores/settings-store.ts";
import { DropdownMenuItem } from "../ui/dropdown-menu.tsx";
import { displayedPercent, type UsageTone, usageTone } from "./usage-presentation.ts";

// Calm while there's room; amber and red only once a limit is near, so color always means something.
const TONE_FILL: Record<UsageTone, string> = {
  healthy: "bg-foreground/60",
  warning: "bg-warning",
  urgent: "bg-destructive",
};

interface UsageBarProps {
  readonly usedPercent: number;
  readonly display: UsageDisplay;
  /** What the bar measures, for screen readers. */
  readonly label: string;
  readonly className?: string;
}

/** A track filled to the displayed percentage, toned by how much is used. */
export function UsageBar({ usedPercent, display, label, className }: UsageBarProps) {
  const percent = displayedPercent(usedPercent, display);
  return (
    <span
      role="meter"
      aria-label={label}
      aria-valuenow={percent}
      aria-valuemin={0}
      aria-valuemax={100}
      className={cn("block h-1 overflow-hidden rounded-full bg-foreground/[0.08]", className)}
    >
      <span
        // Never thinner than it is tall, so a small share still reads as a bar rather than a dot.
        className={cn("block h-full min-w-[calc(var(--spacing)*2)] rounded-full transition-[width] duration-500 ease-out", TONE_FILL[usageTone(usedPercent)], percent === 0 && "hidden")}
        style={{ width: `${percent}%` }}
      />
    </span>
  );
}

/** A bare "86%"; the Used/Left header says what it counts. */
export function UsageValue({ usedPercent, display, className }: { readonly usedPercent: number; readonly display: UsageDisplay; readonly className?: string }) {
  return <span className={cn("tabular-nums", className)}>{displayedPercent(usedPercent, display)}%</span>;
}

export function useUsageSettings() {
  const usage = useSettings((state) => state.settings?.usage);
  return usage ?? { display: "used" as const };
}

/** "Used ⇅" / "Left ⇅": flips what every percentage counts. A menu item, so the menu stays reachable by keyboard. */
export function UsageDisplayToggle() {
  const { display } = useUsageSettings();
  const next: UsageDisplay = display === "used" ? "remaining" : "used";
  const action = next === "remaining" ? "Show remaining usage" : "Show used usage";
  return (
    <DropdownMenuItem
      // Stays open so the flipped numbers are right there.
      closeOnClick={false}
      title={action}
      onClick={() => useSettings.getState().update({ usage: { display: next } })}
      className="h-6 gap-1 px-1.5 text-xs text-muted-foreground"
    >
      {display === "used" ? "Used" : "Left"}
      <ArrowUpDown aria-hidden className="size-3" />
    </DropdownMenuItem>
  );
}
