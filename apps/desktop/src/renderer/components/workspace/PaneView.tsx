import type { Pane, Workspace } from "@kosmos/contracts";
import { History, SquarePen } from "lucide-react";
import { editLayout, openNewThread } from "../../lib/workspace-commands.ts";
import { useThreadPicker } from "../../stores/thread-picker-store.ts";
import { Button } from "../ui/button.tsx";
import { PaneDropZone } from "./PaneDropZone.tsx";
import { PaneFocus } from "./pane-focus.ts";
import { PaneTabStrip } from "./PaneTabStrip.tsx";
import { TabContent } from "./TabContent.tsx";
import { useTabDrag } from "./tab-drag.ts";

interface PaneViewProps {
  readonly pane: Pane;
  readonly workspace: Workspace;
  readonly focused: boolean;
}

/** One pane: its tabs, and the one in view. Any click inside gives it focus. */
export function PaneView({ pane, workspace, focused }: PaneViewProps) {
  const dragged = useTabDrag((state) => state.dragged);
  const tab = pane.tabs.find((candidate) => candidate.id === pane.activeTabId);
  return (
    <PaneFocus value={focused}>
      <section
        aria-label="Pane"
        // Whatever a pane holds stays inside it, however small a split leaves it.
        className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden"
        onPointerDownCapture={() => focused || editLayout({ type: "focusPane", paneId: pane.id })}
      >
        <PaneTabStrip pane={pane} focused={focused} />
        <div className="relative flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
          {tab ? <TabContent key={tab.id} tab={tab} workspace={workspace} /> : <EmptyPane paneId={pane.id} />}
          {dragged && <PaneDropZone pane={pane} dragged={dragged} />}
        </div>
      </section>
    </PaneFocus>
  );
}

function EmptyPane({ paneId }: { readonly paneId: string }) {
  return (
    <div className="flex min-h-0 flex-1 flex-col items-center justify-center-safe gap-3 overflow-y-auto p-4 pb-16">
      <p className="text-sm text-faint-foreground select-none">No tabs open</p>
      <div className="flex flex-wrap justify-center gap-2">
        <Button variant="secondary" size="sm" onClick={() => openNewThread(paneId)}>
          <SquarePen />
          New thread
        </Button>
        <Button variant="secondary" size="sm" onClick={() => useThreadPicker.getState().show(paneId)}>
          <History />
          Resume a thread
        </Button>
      </div>
    </div>
  );
}
