import { layoutPanes, type Workspace } from "@kosmos/contracts";
import { Plus, X } from "lucide-react";
import { type DragEvent, useState } from "react";
import { useChats } from "../../stores/chat-store.ts";
import { useThreads } from "../../stores/threads-store.ts";
import { useWorkspaces } from "../../stores/workspaces-store.ts";
import { KosmosMark } from "../brand/KosmosMark.tsx";
import { ActivityMark } from "../threads/ActivityMark.tsx";
import { type ThreadActivity, threadActivity } from "../threads/thread-presentation.ts";
import { Button } from "../ui/button.tsx";
import { Tooltip, TooltipContent, TooltipTrigger } from "../ui/tooltip.tsx";
import { WorkspaceIcon } from "./WorkspaceIcon.tsx";

const WORKSPACE_DRAG_TYPE = "application/x-kosmos-workspace";

/**
 * The window's title bar: the mark at the start and the workspaces centered, one square tab per
 * folder. The OS keeps its window buttons (Window Controls Overlay); `titlebar-area-*` is the part of
 * the bar they leave free.
 */
export function WorkspaceBar() {
  const { workspaces, activePath } = useWorkspaces((state) => state.snapshot);
  return (
    <header className="relative flex h-10 shrink-0 items-center select-none [-webkit-app-region:drag]">
      <div className="ml-[env(titlebar-area-x,0px)] flex items-center pl-3">
        <KosmosMark className="h-3.5 w-auto shrink-0 text-foreground" />
      </div>
      <div className="absolute inset-y-0 left-1/2 flex max-w-1/2 -translate-x-1/2 items-center gap-1">
        <div role="tablist" aria-label="Workspaces" className="flex min-w-0 items-center gap-0.5 overflow-x-auto p-1 [scrollbar-width:none]">
          {workspaces.map((workspace, index) => (
            <WorkspaceTab key={workspace.path} workspace={workspace} index={index} active={workspace.path === activePath} />
          ))}
        </div>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Open a folder"
          title="Open a folder (Ctrl+O)"
          onClick={() => void useWorkspaces.getState().pick()}
          className="text-muted-foreground [-webkit-app-region:no-drag]"
        >
          <Plus />
        </Button>
      </div>
    </header>
  );
}

// The workspace in view sits in a well; the others are dimmed until hovered.
const TAB =
  "group/workspace relative flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-lg outline-none [-webkit-app-region:no-drag] hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring aria-selected:bg-accent";
const ICON = "opacity-55 transition-opacity group-hover/workspace:opacity-100 group-aria-selected/workspace:opacity-100";
const DROP_LINE = "after:absolute after:inset-y-1 after:-left-1 after:w-0.5 after:rounded-full after:bg-primary";
// A small badge on the corner, shown while hovered; middle-click closes too.
const CLOSE =
  "absolute -top-1 -right-1 flex size-3.5 cursor-pointer items-center justify-center rounded-full border bg-popover text-muted-foreground opacity-0 outline-none hover:text-foreground focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring group-hover/workspace:opacity-100";

interface WorkspaceTabProps {
  readonly workspace: Workspace;
  readonly index: number;
  readonly active: boolean;
}

/** One workspace: click to switch to it, drag to reorder, × or middle-click to close it (its threads stay). */
function WorkspaceTab({ workspace, index, active }: WorkspaceTabProps) {
  const activity = useWorkspaceActivity(workspace);
  const [dropping, setDropping] = useState(false);
  const { change } = useWorkspaces.getState();
  const onDrop = (event: DragEvent) => {
    setDropping(false);
    const path = event.dataTransfer.getData(WORKSPACE_DRAG_TYPE);
    if (!path) return;
    event.preventDefault();
    const from = useWorkspaces.getState().snapshot.workspaces.findIndex((candidate) => candidate.path === path);
    change({ type: "move", path, index: from < index ? index - 1 : index });
  };
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <div
            role="tab"
            aria-selected={active}
            aria-label={workspace.name}
            tabIndex={active ? 0 : -1}
            draggable
            onDragStart={(event) => event.dataTransfer.setData(WORKSPACE_DRAG_TYPE, workspace.path)}
            onDragOver={(event) => {
              if (!event.dataTransfer.types.includes(WORKSPACE_DRAG_TYPE)) return;
              event.preventDefault();
              setDropping(true);
            }}
            onDragLeave={() => setDropping(false)}
            onDrop={onDrop}
            onClick={() => change({ type: "activate", path: workspace.path })}
            onKeyDown={(event) => (event.key === "Enter" || event.key === " ") && change({ type: "activate", path: workspace.path })}
            onAuxClick={(event) => event.button === 1 && change({ type: "close", path: workspace.path })}
            className={dropping ? `${TAB} ${DROP_LINE}` : TAB}
          />
        }
      >
        <WorkspaceIcon workspace={workspace} className={ICON} />
        {activity && (
          <span className="absolute -right-0.5 -bottom-0.5 flex items-center justify-center rounded-full bg-background p-px">
            <ActivityMark activity={activity} />
          </span>
        )}
        <button
          type="button"
          aria-label={`Close ${workspace.name}`}
          onClick={(event) => {
            event.stopPropagation();
            change({ type: "close", path: workspace.path });
          }}
          className={CLOSE}
        >
          <X className="size-2.5" />
        </button>
      </TooltipTrigger>
      <TooltipContent side="bottom" className="flex-col items-start gap-0.5">
        <span className="font-medium">{workspace.name}</span>
        <span className="opacity-70">{workspace.path}</span>
      </TooltipContent>
    </Tooltip>
  );
}

/** The most pressing activity among the workspace's open threads, so a busy workspace shows from any other. */
function useWorkspaceActivity(workspace: Workspace): ThreadActivity {
  const threadIds = layoutPanes(workspace.layout.root).flatMap((pane) => pane.tabs.flatMap((tab) => (tab.kind === "thread" ? [tab.threadId] : [])));
  const threads = useThreads((state) => state.snapshot.threads);
  // Joined into a string, so streaming into a conversation doesn't redraw the bar unless an activity changed.
  const activities = useChats((state) => threadIds.map((id) => threadActivity(threads.find((thread) => thread.id === id), state.chats[id]?.state)).join());
  if (activities.includes("waiting")) return "waiting";
  return activities.includes("working") ? "working" : null;
}
