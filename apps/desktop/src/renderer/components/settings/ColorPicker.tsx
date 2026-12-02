import { type KeyboardEvent, type PointerEvent, useState } from "react";
import { type Hsv, hexToHsv, hsvToHex, isHexColor } from "../../lib/color-space.ts";
import { Input } from "../ui/input.tsx";

interface ColorPickerProps {
  readonly value: string;
  onChange(hex: string): void;
}

/**
 * Saturation and brightness on a square, hue on a strip, and the hex code. Works in HSV so the hue
 * survives dragging to gray or black, where the hex code alone would lose it.
 */
export function ColorPicker({ value, onChange }: ColorPickerProps) {
  const [hsv, setHsv] = useState<Hsv>(() => hexToHsv(value));
  const [draft, setDraft] = useState(value);
  const pick = (next: Hsv) => {
    setHsv(next);
    const hex = hsvToHex(next);
    setDraft(hex);
    onChange(hex);
  };

  return (
    <div className="flex w-60 flex-col gap-3">
      <SaturationSquare hsv={hsv} onPick={pick} />
      <HueStrip hsv={hsv} onPick={pick} />
      <Input
        aria-label="Hex color"
        value={draft}
        spellCheck={false}
        className="font-mono uppercase"
        onChange={(event) => {
          const text = event.target.value.trim().toLowerCase();
          setDraft(text);
          const hex = text.startsWith("#") ? text : `#${text}`;
          if (!isHexColor(hex)) return;
          setHsv(hexToHsv(hex));
          onChange(hex);
        }}
        onBlur={() => setDraft(hsvToHex(hsv))}
      />
    </div>
  );
}

interface AreaProps {
  readonly hsv: Hsv;
  onPick(hsv: Hsv): void;
}

function SaturationSquare({ hsv, onPick }: AreaProps) {
  const drag = useDrag((x, y) => onPick({ ...hsv, s: x, v: 1 - y }));
  const nudge = (event: KeyboardEvent) => {
    const step = event.shiftKey ? 0.1 : 0.01;
    const moves: Record<string, Partial<Hsv>> = {
      ArrowLeft: { s: hsv.s - step },
      ArrowRight: { s: hsv.s + step },
      ArrowUp: { v: hsv.v + step },
      ArrowDown: { v: hsv.v - step },
    };
    const move = moves[event.key];
    if (!move) return;
    event.preventDefault();
    onPick({ ...hsv, s: clamp01(move.s ?? hsv.s), v: clamp01(move.v ?? hsv.v) });
  };
  return (
    <div
      role="slider"
      tabIndex={0}
      aria-label="Saturation and brightness"
      aria-valuetext={`Saturation ${Math.round(hsv.s * 100)}%, brightness ${Math.round(hsv.v * 100)}%`}
      className="relative h-36 cursor-crosshair touch-none rounded-md outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
      style={{
        backgroundColor: hsvToHex({ h: hsv.h, s: 1, v: 1 }),
        // The picker paints the color space itself, not the theme.
        // oxlint-disable-next-line design-system/no-raw-color
        backgroundImage: "linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, transparent)",
      }}
      onKeyDown={nudge}
      {...drag}
    >
      <Thumb left={hsv.s} top={1 - hsv.v} color={hsvToHex(hsv)} />
    </div>
  );
}

// The hue wheel, not the theme.
// oxlint-disable-next-line design-system/no-raw-color
const HUES = "linear-gradient(to right, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00)";

function HueStrip({ hsv, onPick }: AreaProps) {
  const drag = useDrag((x) => onPick({ ...hsv, h: x * 360 }));
  const nudge = (event: KeyboardEvent) => {
    const step = event.shiftKey ? 10 : 1;
    const delta = event.key === "ArrowRight" || event.key === "ArrowUp" ? step : event.key === "ArrowLeft" || event.key === "ArrowDown" ? -step : 0;
    if (!delta) return;
    event.preventDefault();
    onPick({ ...hsv, h: Math.min(360, Math.max(0, hsv.h + delta)) });
  };
  return (
    <div
      role="slider"
      tabIndex={0}
      aria-label="Hue"
      aria-valuemin={0}
      aria-valuemax={360}
      aria-valuenow={Math.round(hsv.h)}
      className="relative h-3 cursor-pointer touch-none rounded-full outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
      style={{ backgroundImage: HUES }}
      onKeyDown={nudge}
      {...drag}
    >
      <Thumb left={hsv.h / 360} top={0.5} color={hsvToHex({ h: hsv.h, s: 1, v: 1 })} />
    </div>
  );
}

function Thumb({ left, top, color }: { readonly left: number; readonly top: number; readonly color: string }) {
  return (
    <span
      aria-hidden
      // White ringed in black stays visible over any color the picker can show, which no theme token does.
      // oxlint-disable-next-line design-system/no-raw-color, design-system/no-arbitrary-shadow
      className="pointer-events-none absolute size-3.5 -translate-1/2 rounded-full border-2 border-[white] shadow-[0_0_0_1px_rgb(0_0_0/0.4),0_1px_3px_rgb(0_0_0/0.4)]"
      style={{ left: `${left * 100}%`, top: `${top * 100}%`, backgroundColor: color }}
    />
  );
}

/** Pointer handlers that report where in the element (0 to 1 on each axis) the pointer is, while held. */
function useDrag(onMove: (x: number, y: number) => void) {
  const report = (event: PointerEvent<HTMLElement>) => {
    const rect = event.currentTarget.getBoundingClientRect();
    onMove(clamp01((event.clientX - rect.left) / rect.width), clamp01((event.clientY - rect.top) / rect.height));
  };
  return {
    onPointerDown(event: PointerEvent<HTMLElement>) {
      event.currentTarget.setPointerCapture(event.pointerId);
      report(event);
    },
    onPointerMove(event: PointerEvent<HTMLElement>) {
      if (event.currentTarget.hasPointerCapture(event.pointerId)) report(event);
    },
  };
}

function clamp01(value: number): number {
  return Math.min(1, Math.max(0, value));
}
