import { Popover } from "@base-ui/react/popover";
import { RotateCcw } from "lucide-react";
import { Button } from "../ui/button.tsx";
import { ColorPicker } from "./ColorPicker.tsx";

interface ColorFieldProps {
  readonly label: string;
  readonly description?: string;
  /** Null when the color is derived; `derived` is then what it currently comes out as. */
  readonly value: string | null;
  readonly derived?: string;
  onChange(hex: string): void;
  /** Offered only for colors that can go back to being derived. */
  onReset?(): void;
}

/** A labelled swatch that opens a color picker. */
export function ColorField({ label, description, value, derived, onChange, onReset }: ColorFieldProps) {
  // The swatch shows the user's own color, which is data rather than styling.
  // oxlint-disable-next-line design-system/no-raw-color
  const shown = value ?? derived ?? "#000000";
  return (
    <div className="flex items-center justify-between gap-4 py-2.5">
      <div className="min-w-0">
        <div className="text-sm font-medium">{label}</div>
        {description && <div className="text-sm text-muted-foreground">{description}</div>}
      </div>
      <div className="flex shrink-0 items-center gap-1.5">
        {onReset && value !== null && (
          <Button variant="ghost" size="icon-sm" aria-label={`Derive ${label.toLowerCase()} again`} title="Back to derived" onClick={onReset}>
            <RotateCcw />
          </Button>
        )}
        <Popover.Root>
          <Popover.Trigger
            aria-label={`${label}: ${value === null ? "derived" : shown}`}
            className="flex h-8 items-center gap-2 rounded-lg border depth-well py-1 pr-2.5 pl-1 text-sm outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
          >
            <span aria-hidden className="size-6 rounded-md inset-ring inset-ring-input" style={{ background: shown }} />
            <span className={value === null ? "w-16 text-muted-foreground" : "w-16 font-mono text-xs uppercase"}>
              {value === null ? "Auto" : value}
            </span>
          </Popover.Trigger>
          <Popover.Portal>
            <Popover.Positioner side="bottom" align="end" sideOffset={6} className="isolate z-50">
              <Popover.Popup className="origin-(--transform-origin) rounded-xl p-3 depth-overlay transition-[opacity,scale] duration-150 ease-out-strong data-ending-style:scale-96 data-ending-style:opacity-0 data-starting-style:scale-96 data-starting-style:opacity-0">
                <ColorPicker value={shown} onChange={onChange} />
              </Popover.Popup>
            </Popover.Positioner>
          </Popover.Portal>
        </Popover.Root>
      </div>
    </div>
  );
}
