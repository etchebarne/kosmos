import type { Split } from "@kosmos/contracts";
import { type PointerEvent as ReactPointerEvent, type RefObject, useState } from "react";
import { editLayout } from "../../lib/workspace-commands.ts";

/** Neither side is dragged narrower than this, unless the whole split is. */
const MIN_SIDE_PX = 240;

/** The share of `size` the first side gets with its edge at `offset`, keeping both sides usable. */
export function splitRatio(offset: number, size: number): number {
  const min = Math.min(MIN_SIDE_PX, size / 2);
  return Math.min(size - min, Math.max(min, offset)) / size;
}

/**
 * Drags a split's divider. The ratio shows live and is kept only on release, so a drag is one
 * change to the layout, not one per frame.
 */
export function useSplitDrag(split: Split, container: RefObject<HTMLElement | null>) {
  const [ratio, setRatio] = useState<number | null>(null);

  const start = (event: ReactPointerEvent<HTMLElement>) => {
    const box = container.current?.getBoundingClientRect();
    if (event.button !== 0 || !box) return;
    event.preventDefault();
    const handle = event.currentTarget;
    handle.setPointerCapture(event.pointerId);
    const row = split.axis === "row";
    let latest: number | null = null;
    let frame = 0;
    document.body.style.cursor = row ? "col-resize" : "row-resize";
    document.body.style.userSelect = "none";

    const move = (moveEvent: PointerEvent) => {
      latest = row ? splitRatio(moveEvent.clientX - box.left, box.width) : splitRatio(moveEvent.clientY - box.top, box.height);
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => setRatio(latest));
    };
    const finish = (commit: boolean) => {
      cancelAnimationFrame(frame);
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
      handle.removeEventListener("pointercancel", cancel);
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
      setRatio(null);
      if (commit && latest !== null) editLayout({ type: "resize", splitId: split.id, ratio: latest });
    };
    const up = () => finish(true);
    const cancel = () => finish(false);
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
    handle.addEventListener("pointercancel", cancel);
  };

  return { ratio: ratio ?? split.ratio, start };
}
