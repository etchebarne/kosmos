import type { PaneEdge, Tab } from "@kosmos/contracts";
import type { DragEvent } from "react";
import { create } from "zustand";

/** Marks a drag as one of this window's tabs, so drops of files or text are left alone. */
export const TAB_DRAG_TYPE = "application/x-kosmos-tab";

export interface DraggedTab {
  readonly tab: Tab;
  /** The pane it's being dragged out of. */
  readonly paneId: string;
}

interface TabDragState {
  readonly dragged: DraggedTab | null;
  start(dragged: DraggedTab): void;
  end(): void;
}

/** The tab being dragged, so every pane can offer itself as a place to drop it. */
export const useTabDrag = create<TabDragState>((set) => ({
  dragged: null,
  start: (dragged) => set({ dragged }),
  end: () => set({ dragged: null }),
}));

export function isTabDrag(event: DragEvent): boolean {
  return event.dataTransfer.types.includes(TAB_DRAG_TYPE);
}

/** Where on a pane a tab lands: an edge splits the pane there, the middle joins its tabs. */
export type PaneDrop = PaneEdge | "center";

/** Within this share of the pane's size from an edge, a drop splits it. */
const EDGE_SHARE = 0.25;

export function paneDrop(rect: DOMRect, x: number, y: number): PaneDrop {
  const across = (x - rect.left) / rect.width;
  const down = (y - rect.top) / rect.height;
  const distances: [PaneEdge, number][] = [
    ["left", across],
    ["right", 1 - across],
    ["top", down],
    ["bottom", 1 - down],
  ];
  const [edge, distance] = distances.reduce((nearest, candidate) => (candidate[1] < nearest[1] ? candidate : nearest));
  return distance < EDGE_SHARE ? edge : "center";
}

/** Where among tabs a drop at `x` goes: before the first tab whose middle is past it. */
export function tabDropIndex(tabs: readonly Element[], x: number): number {
  const index = tabs.findIndex((tab) => {
    const rect = tab.getBoundingClientRect();
    return x < rect.left + rect.width / 2;
  });
  return index === -1 ? tabs.length : index;
}
