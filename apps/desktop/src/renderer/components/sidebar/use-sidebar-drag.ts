import { type PointerEvent as ReactPointerEvent, useState } from "react";
import { useSidebar } from "../../stores/sidebar-store.ts";
import { clampSidebarWidth, collapsesAt, RESTORE_FROM } from "./sidebar-width.ts";

/** A drag in progress: the width shown, and whether letting go would hide the sidebar. */
export interface SidebarDrag {
  readonly width: number;
  readonly collapsing: boolean;
}

/** A movement smaller than this is a click, not a drag. */
const DRAG_THRESHOLD = 2;

/**
 * Drags the sidebar's edge. The width shows live and is stored only on release; dragging well
 * below the minimum hides it, and dragging out from hidden opens it.
 */
export function useSidebarDrag() {
  const [drag, setDrag] = useState<SidebarDrag | null>(null);

  const start = (event: ReactPointerEvent<HTMLElement>, from: "open" | "hidden") => {
    if (event.button !== 0) return;
    event.preventDefault();
    const handle = event.currentTarget;
    handle.setPointerCapture(event.pointerId);
    const startX = event.clientX;
    const startWidth = from === "open" ? useSidebar.getState().width : 0;
    let latest: SidebarDrag | null = null;
    let frame = 0;
    document.body.style.cursor = "col-resize";
    document.body.style.userSelect = "none";

    const move = (moveEvent: PointerEvent) => {
      const delta = moveEvent.clientX - startX;
      if (latest === null && Math.abs(delta) <= DRAG_THRESHOLD) return;
      const raw = startWidth + delta;
      const collapsing = from === "open" ? collapsesAt(raw) : raw < RESTORE_FROM;
      latest = { width: collapsing ? 0 : clampSidebarWidth(raw, window.innerWidth), collapsing };
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => setDrag(latest));
    };
    const finish = (commit: boolean) => {
      cancelAnimationFrame(frame);
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
      handle.removeEventListener("pointercancel", cancel);
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
      setDrag(null);
      if (!commit || latest === null) return;
      const sidebar = useSidebar.getState();
      if (latest.collapsing) {
        sidebar.setOpen(false);
        return;
      }
      sidebar.setWidth(latest.width);
      sidebar.setOpen(true);
    };
    const up = () => finish(true);
    const cancel = () => finish(false);
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
    handle.addEventListener("pointercancel", cancel);
  };

  return { drag, start };
}
