import { FolderPlus, Search, SquarePen, X } from "lucide-react";
import { useState } from "react";
import { useProjects } from "../../stores/projects-store.ts";
import { useSettings } from "../../stores/settings-store.ts";
import { useSidebar } from "../../stores/sidebar-store.ts";
import { useThreads } from "../../stores/threads-store.ts";
import { KosmosMark } from "../brand/KosmosMark.tsx";
import { Button } from "../ui/button.tsx";
import type { SidebarDrag } from "./use-sidebar-drag.ts";
import { useSidebarDrag } from "./use-sidebar-drag.ts";
import { ThreadList } from "./ThreadList.tsx";
import { MIN_SIDEBAR_WIDTH } from "./sidebar-width.ts";

/** Where the window's title-bar controls start, clear of the fixed sidebar toggle. */
export const TITLEBAR_CONTENT_LEFT = "pl-13";

/** The full-height column on the left: every agent's threads. */
export function Sidebar() {
  const open = useSidebar((state) => state.open);
  const width = useSidebar((state) => state.width);
  const { drag, start } = useSidebarDrag();
  const [query, setQuery] = useState("");
  const shownWidth = drag ? drag.width : open ? width : 0;

  return (
    <>
      {/* The rail sits outside the clipped column, so its grab area straddles the edge. */}
      <div className="relative h-full shrink-0" style={{ width: shownWidth }}>
        <aside
          aria-label="Threads"
          inert={!open && !drag}
          className="flex h-full w-full flex-col overflow-hidden bg-sidebar data-[shown=true]:border-r"
          data-shown={shownWidth > 0}
        >
          {/* Never narrower than the minimum: below it the column clips its content instead of squeezing it. */}
          <div className="flex h-full flex-col" style={{ width: Math.max(shownWidth, MIN_SIDEBAR_WIDTH) }}>
            <header className={`flex h-10 shrink-0 items-center ${TITLEBAR_CONTENT_LEFT} [-webkit-app-region:drag]`}>
              <span className="flex items-center gap-2 select-none">
                <KosmosMark className="h-3.5 w-auto shrink-0 text-foreground" />
                <span aria-hidden className="text-sm font-medium tracking-tight">
                  Kosmos
                </span>
              </span>
            </header>
            <ThreadsHeader query={query} onQueryChange={setQuery} />
            <div className="min-h-0 flex-1 overflow-y-auto px-2">
              <ThreadList query={query} />
            </div>
          </div>
        </aside>
        {(open || drag) && <SidebarRail onPointerDown={(event) => start(event, "open")} />}
      </div>
      {!open && <RestoreHandle drag={drag} onPointerDown={(event) => start(event, "hidden")} />}
    </>
  );
}

function ThreadsHeader({ query, onQueryChange }: { readonly query: string; onQueryChange(query: string): void }) {
  return (
    <div className="flex shrink-0 items-center gap-1 p-2">
      <label className="flex h-8 min-w-0 flex-1 items-center gap-2 rounded-md px-2 text-sm font-medium text-muted-foreground transition-colors focus-within:bg-sidebar-accent focus-within:text-foreground focus-within:ring-1 focus-within:ring-ring/70 focus-within:ring-inset hover:bg-sidebar-accent hover:text-foreground">
        <Search className="size-4 shrink-0" />
        <input
          value={query}
          onChange={(event) => onQueryChange(event.target.value)}
          placeholder="Search"
          aria-label="Search threads"
          className="min-w-0 flex-1 bg-transparent outline-none placeholder:text-muted-foreground"
        />
        {query && (
          <button type="button" aria-label="Clear thread search" onClick={() => onQueryChange("")} className="shrink-0 rounded-sm p-0.5 hover:text-foreground">
            <X className="size-3" />
          </button>
        )}
      </label>
      <Button variant="ghost" size="icon-sm" aria-label="Add project" title="Add project" onClick={() => void addProject()}>
        <FolderPlus className="size-4" />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label="New thread" title="New thread (Ctrl+N)" onClick={() => useThreads.getState().select(null)}>
        <SquarePen className="size-4" />
      </Button>
    </div>
  );
}

/** Asks for a folder and, once it is a project, opens a new thread set to start in it. */
async function addProject(): Promise<void> {
  const added = await useProjects.getState().pick();
  if (!added) return;
  useSettings.getState().update({ chat: { project: added.path } });
  useThreads.getState().select(null);
}

/** The edge to drag: a wide, invisible hit area with a hairline that shows on hover. Double-click resets the width. */
function SidebarRail({ onPointerDown }: { onPointerDown(event: React.PointerEvent<HTMLElement>): void }) {
  return (
    <button
      type="button"
      tabIndex={-1}
      aria-label="Resize sidebar"
      onPointerDown={onPointerDown}
      onDoubleClick={() => useSidebar.getState().resetWidth()}
      className="absolute inset-y-0 -right-2 z-20 w-4 cursor-col-resize touch-none after:absolute after:inset-y-0 after:left-1/2 after:w-0.5 after:-translate-x-1/2 hover:after:bg-sidebar-border"
    />
  );
}

/** While hidden: a grip at the window's left edge that shows on hover. Click to open, or drag it out. */
function RestoreHandle({ drag, onPointerDown }: { drag: SidebarDrag | null; onPointerDown(event: React.PointerEvent<HTMLElement>): void }) {
  return (
    <div className="group/restore fixed top-1/2 left-2 z-40 h-16 w-4 -translate-y-1/2 [-webkit-app-region:no-drag]">
      <button
        type="button"
        tabIndex={-1}
        aria-label="Show sidebar"
        onPointerDown={onPointerDown}
        onClick={() => useSidebar.getState().setOpen(true)}
        className={`absolute inset-0 cursor-e-resize opacity-0 transition-opacity group-hover/restore:opacity-100 before:absolute before:inset-y-0 before:left-0 before:w-1/2 before:rounded-md before:bg-sidebar-border ${drag ? "opacity-100" : ""}`}
      />
    </div>
  );
}
