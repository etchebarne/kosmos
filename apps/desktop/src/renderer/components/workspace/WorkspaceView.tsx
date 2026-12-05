import type { PaneNode, Split, Workspace } from "@kosmos/contracts";
import { useRef } from "react";
import { cn } from "@/lib/class-names";
import { editLayout } from "../../lib/workspace-commands.ts";
import { PaneView } from "./PaneView.tsx";
import { useSplitDrag } from "./use-split-drag.ts";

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

function SplitView({ split, workspace }: { readonly split: Split; readonly workspace: Workspace }) {
  const container = useRef<HTMLDivElement>(null);
  const { ratio, start } = useSplitDrag(split, container);
  const row = split.axis === "row";
  return (
    <div ref={container} className={cn("flex min-h-0 min-w-0 flex-1", row ? "flex-row" : "flex-col")}>
      {/* Shares of what the divider leaves, so the two sides never add up to more than the split. */}
      <div className="flex min-h-0 min-w-0 overflow-hidden" style={{ flex: `${ratio} 1 0` }}>
        <NodeView node={split.first} workspace={workspace} />
      </div>
      <Divider row={row} onPointerDown={start} onReset={() => editLayout({ type: "resize", splitId: split.id, ratio: 0.5 })} />
      <div className="flex min-h-0 min-w-0 overflow-hidden" style={{ flex: `${1 - ratio} 1 0` }}>
        <NodeView node={split.second} workspace={workspace} />
      </div>
    </div>
  );
}

interface DividerProps {
  readonly row: boolean;
  onPointerDown(event: React.PointerEvent<HTMLElement>): void;
  onReset(): void;
}

/** A hairline between the two sides, with a wider grab area around it. Double-click evens them out. */
function Divider({ row, onPointerDown, onReset }: DividerProps) {
  return (
    <div className={cn("relative z-20 shrink-0 bg-border", row ? "w-px" : "h-px")}>
      <button
        type="button"
        tabIndex={-1}
        aria-label="Resize panes"
        onPointerDown={onPointerDown}
        onDoubleClick={onReset}
        className={cn(
          "absolute touch-none after:absolute hover:after:bg-ring",
          row ? "inset-y-0 -left-1.5 w-3 cursor-col-resize after:inset-y-0 after:left-1/2 after:w-0.5 after:-translate-x-1/2" : "inset-x-0 -top-1.5 h-3 cursor-row-resize after:inset-x-0 after:top-1/2 after:h-0.5 after:-translate-y-1/2",
        )}
      />
    </div>
  );
}
