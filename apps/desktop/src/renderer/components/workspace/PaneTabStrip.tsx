import type { Pane } from "@kosmos/contracts";
import { Tabs, TabsList } from "@ui-sdk/react/tabs";
import { Plus } from "lucide-react";
import { type DragEvent, useRef, useState } from "react";
import { editLayout, openNewThread } from "../../lib/workspace-commands.ts";
import { Button } from "../ui/button.tsx";
import { PaneTab } from "./PaneTab.tsx";
import { isTabDrag, tabDropIndex, useTabDrag } from "./tab-drag.ts";

/** A pane's row of tabs and the button for a new one. Splitting is done by dragging a tab to a pane's edge. */
export function PaneTabStrip({ pane, focused }: { readonly pane: Pane; readonly focused: boolean }) {
  const list = useRef<HTMLDivElement>(null);
  const [dropIndex, setDropIndex] = useState<number | null>(null);
  const indexAt = (event: DragEvent) => tabDropIndex([...(list.current?.querySelectorAll("[data-pane-tab]") ?? [])], event.clientX);

  const onDragOver = (event: DragEvent) => {
    if (!isTabDrag(event)) return;
    event.preventDefault();
    setDropIndex(indexAt(event));
  };
  const onDrop = (event: DragEvent) => {
    const dragged = useTabDrag.getState().dragged;
    setDropIndex(null);
    useTabDrag.getState().end();
    if (!dragged || !isTabDrag(event)) return;
    event.preventDefault();
    const index = indexAt(event);
    // The edit counts the place once the tab has left it, which shifts everything after it by one.
    const from = pane.tabs.findIndex((tab) => tab.id === dragged.tab.id);
    editLayout({ type: "move", tabId: dragged.tab.id, paneId: pane.id, index: from !== -1 && from < index ? index - 1 : index });
  };

  return (
    <div
      className="flex h-9 shrink-0 items-stretch border-b bg-card"
      onDragOver={onDragOver}
      onDragLeave={(event) => !event.currentTarget.contains(event.relatedTarget as Node | null) && setDropIndex(null)}
      onDrop={onDrop}
    >
      <Tabs
        value={pane.activeTabId}
        activation="manual"
        onValueChange={(tabId) => tabId && editLayout({ type: "activate", tabId })}
        className="flex min-w-0"
      >
        <TabsList ref={list} aria-label="Tabs" className="flex min-w-0 items-stretch overflow-x-auto [scrollbar-width:none]">
          {pane.tabs.map((tab, index) => (
            <PaneTab
              key={tab.id}
              tab={tab}
              paneId={pane.id}
              focused={focused}
              drop={dropIndex === index ? "before" : dropIndex === pane.tabs.length && index === pane.tabs.length - 1 ? "after" : null}
            />
          ))}
        </TabsList>
      </Tabs>
      <div className="flex shrink-0 items-center gap-0.5 px-1">
        <Button variant="ghost" size="icon-xs" aria-label="New thread" title="New thread (Ctrl+T)" onClick={() => openNewThread(pane.id)}>
          <Plus />
        </Button>
      </div>
    </div>
  );
}

