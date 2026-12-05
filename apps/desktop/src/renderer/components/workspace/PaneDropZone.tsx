import type { Pane } from "@kosmos/contracts";
import { useState } from "react";
import { editLayout, splitPane } from "../../lib/workspace-commands.ts";
import { type DraggedTab, isTabDrag, type PaneDrop, paneDrop, useTabDrag } from "./tab-drag.ts";

/** The part of the pane a drop would take, shown while the tab is over it. */
const TAKES: Readonly<Record<PaneDrop, string>> = {
  center: "inset-1",
  left: "inset-y-1 left-1 right-1/2",
  right: "inset-y-1 right-1 left-1/2",
  top: "inset-x-1 top-1 bottom-1/2",
  bottom: "inset-x-1 bottom-1 top-1/2",
};

/** Laid over a pane's content while a tab is dragged: drop on an edge to split, in the middle to join. */
export function PaneDropZone({ pane, dragged }: { readonly pane: Pane; readonly dragged: DraggedTab }) {
  const [drop, setDrop] = useState<PaneDrop | null>(null);
  const fromHere = dragged.paneId === pane.id;
  // Joining the pane it's in changes nothing, and a pane's only tab can't be split off from it.
  const allowed = (target: PaneDrop) => (target === "center" ? !fromHere : !(fromHere && pane.tabs.length === 1));

  return (
    <div
      className="absolute inset-0 z-10"
      onDragOver={(event) => {
        if (!isTabDrag(event)) return;
        const target = paneDrop(event.currentTarget.getBoundingClientRect(), event.clientX, event.clientY);
        setDrop(allowed(target) ? target : null);
        if (allowed(target)) event.preventDefault();
      }}
      onDragLeave={() => setDrop(null)}
      onDrop={(event) => {
        event.preventDefault();
        setDrop(null);
        useTabDrag.getState().end();
        if (drop === "center") editLayout({ type: "move", tabId: dragged.tab.id, paneId: pane.id, index: pane.tabs.length });
        else if (drop) splitPane(pane.id, drop, dragged.tab);
      }}
    >
      {drop && <div className={`pointer-events-none absolute rounded-md bg-primary/10 ring-2 ring-primary/40 ring-inset ${TAKES[drop]}`} />}
    </div>
  );
}
