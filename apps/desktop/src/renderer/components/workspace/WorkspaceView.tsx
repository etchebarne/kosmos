import type { PaneNode, Split, Workspace } from "@kosmos/contracts";
import { Resizable, ResizableHandle, ResizablePanel } from "@ui-sdk/react/resizable";
import { useState } from "react";
import { cn } from "@/lib/class-names";
import { editLayout } from "../../lib/workspace-commands.ts";
import { PaneView } from "./PaneView.tsx";

/** The workspace in view: its panes, split as they were left. */
export function WorkspaceView({ workspace }: { readonly workspace: Workspace }) {
  return (
    <div className="flex min-h-0 min-w-0 flex-1 overflow-hidden">
      <NodeView node={workspace.layout.root} workspace={workspace} />
    </div>
  );
}

function NodeView({ node, workspace }: { readonly node: PaneNode; readonly workspace: Workspace }) {
  if (node.kind === "pane") return <PaneView pane={node} workspace={workspace} focused={node.id === workspace.layout.activePaneId} />;
  return <SplitView split={node} workspace={workspace} />;
}

/** Neither side is dragged narrower than this, unless the whole split is. */
const MIN_SIDE = "240px";

/**
 * Two sides and the hairline between them. A drag shows live and is kept only on release, so it's
 * one change to the layout, not one per frame. Double-clicking the line evens the sides out.
 */
function SplitView({ split, workspace }: { readonly split: Split; readonly workspace: Workspace }) {
  const [dragged, setDragged] = useState<readonly number[] | null>(null);
  const row = split.axis === "row";
  const resize = (ratio: number) => editLayout({ type: "resize", splitId: split.id, ratio });
  return (
    <Resizable
      orientation={row ? "horizontal" : "vertical"}
      layout={[...(dragged ?? [split.ratio * 100, (1 - split.ratio) * 100])]}
      onLayoutChange={setDragged}
      onLayoutCommit={([first]) => (setDragged(null), first !== undefined && resize(first / 100))}
      className={cn("flex min-h-0 min-w-0 flex-1", row ? "flex-row" : "flex-col")}
    >
      <ResizablePanel minSize={MIN_SIDE} className="flex min-h-0 min-w-0 overflow-hidden">
        <NodeView node={split.first} workspace={workspace} />
      </ResizablePanel>
      <ResizableHandle
        aria-label="Resize panes"
        onDoubleClick={() => resize(0.5)}
        className={cn(
          "relative z-20 shrink-0 bg-border outline-none after:absolute focus-visible:after:bg-ring data-hovering:after:bg-ring data-dragging:after:bg-ring",
          row ? "w-px cursor-col-resize after:inset-y-0 after:left-1/2 after:w-0.5 after:-translate-x-1/2" : "h-px cursor-row-resize after:inset-x-0 after:top-1/2 after:h-0.5 after:-translate-y-1/2",
        )}
      />
      <ResizablePanel minSize={MIN_SIDE} className="flex min-h-0 min-w-0 overflow-hidden">
        <NodeView node={split.second} workspace={workspace} />
      </ResizablePanel>
    </Resizable>
  );
}
