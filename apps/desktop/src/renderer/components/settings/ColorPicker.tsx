import {
  ColorPicker as ColorPickerRoot,
  ColorPickerArea,
  ColorPickerAreaThumb,
  ColorPickerInput,
  ColorPickerSlider,
  ColorPickerSliderThumb,
} from "@ui-sdk/react/color-picker";
import { cn } from "@/lib/class-names";
import { inputClass } from "../ui/input.tsx";

interface ColorPickerProps {
  readonly label: string;
  readonly value: string;
  onChange(hex: string): void;
}

// White ringed in black stays visible over any color the picker can show, which no theme token does.
// oxlint-disable-next-line design-system/no-raw-color, design-system/no-arbitrary-shadow
const THUMB = "pointer-events-none absolute size-3.5 rounded-full border-2 border-[white] bg-(--color-picker-color) shadow-[0_0_0_1px_rgb(0_0_0/0.4),0_1px_3px_rgb(0_0_0/0.4)] outline-none";
const FOCUS = "outline-none has-focus-visible:ring-3 has-focus-visible:ring-ring/50";
// The whole hue wheel, not the theme: UI SDK's strip darkens with the color, which hides the hues.
// oxlint-disable-next-line design-system/no-raw-color
const HUES = "linear-gradient(to right, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00)";

/**
 * Saturation and brightness on a square, hue on a strip, and the hex code. Edits in HSV so the hue
 * survives dragging to gray or black, where the hex code alone would lose it.
 */
export function ColorPicker({ label, value, onChange }: ColorPickerProps) {
  return (
    <ColorPickerRoot aria-label={label} value={value} onValueChange={onChange} space="hsv" format="hex" className="flex w-60 flex-col gap-3">
      <ColorPickerArea x="saturation" y="brightness" className={cn("relative h-36 cursor-crosshair touch-none rounded-md bg-(image:--color-area-background)", FOCUS)}>
        <ColorPickerAreaThumb className={cn(THUMB, "top-[calc((1-var(--area-y))*100%)] left-[calc(var(--area-x)*100%)] -translate-1/2")} />
      </ColorPickerArea>
      <ColorPickerSlider channel="hue" style={{ backgroundImage: HUES }} className={cn("relative h-3 cursor-pointer touch-none rounded-full", FOCUS)}>
        <ColorPickerSliderThumb className={cn(THUMB, "top-1/2 left-(--color-slider-thumb-position) translate-x-[calc(var(--color-slider-thumb-position)*-1)] -translate-y-1/2")} />
      </ColorPickerSlider>
      <ColorPickerInput
        aria-label="Hex color"
        spellCheck={false}
        className={cn(inputClass, "font-mono uppercase md:text-sm")}
      />
    </ColorPickerRoot>
  );
}
