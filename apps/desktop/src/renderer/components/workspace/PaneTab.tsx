import type { AgentId, Tab } from "@kosmos/contracts";
import { SquarePen, X } from "lucide-react";
import type { KeyboardEvent } from "react";
import { closeTab, editLayout } from "../../lib/workspace-commands.ts";
import { useAgentName } from "../../stores/agents-store.ts";
import { useChats } from "../../stores/chat-store.ts";
import { useSettings } from "../../stores/settings-store.ts";
import { useThreads } from "../../stores/threads-store.ts";
import { AgentLogo } from "../agents/AgentLogo.tsx";
import { ActivityMark, useThreadActivity } from "../threads/ActivityMark.tsx";
import { TAB_DRAG_TYPE, useTabDrag } from "./tab-drag.ts";

interface PaneTabProps {
  readonly tab: Tab;
  readonly paneId: string;
  readonly selected: boolean;
  /** The pane holding it has focus. */
  readonly focused: boolean;
  /** Where a tab being dragged over the strip would land, relative to this one. */
  readonly drop: "before" | "after" | null;
}

const TAB =
  "group/tab relative flex h-full max-w-56 min-w-28 shrink cursor-pointer items-center gap-2 border-r pr-1 pl-3 text-label text-muted-foreground outline-none select-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset aria-selected:bg-background aria-selected:text-foreground";
// The pane with focus marks its tab in view with a line along the top.
const FOCUS_LINE = "data-[focused=true]:before:absolute data-[focused=true]:before:inset-x-0 data-[focused=true]:before:top-0 data-[focused=true]:before:h-0.5 data-[focused=true]:before:bg-primary";
const DROP_LINE =
  "after:absolute after:inset-y-1.5 after:w-0.5 after:rounded-full after:bg-primary data-[drop=before]:after:-left-px data-[drop=after]:after:-right-px data-[drop=none]:after:hidden";
const CLOSE =
  "ml-auto flex size-5 shrink-0 cursor-pointer items-center justify-center rounded-sm text-muted-foreground opacity-0 outline-none hover:bg-accent hover:text-foreground focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring group-hover/tab:opacity-100 group-aria-selected/tab:opacity-100";

/** One tab in a pane's strip: click to show it, drag it anywhere, middle-click or × to close it. */
export function PaneTab({ tab, paneId, selected, focused, drop }: PaneTabProps) {
  const activate = () => editLayout({ type: "activate", tabId: tab.id });
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    activate();
  };
  return (
    <div
      role="tab"
      data-pane-tab
      aria-selected={selected}
      tabIndex={selected ? 0 : -1}
      draggable
      data-focused={focused && selected}
      data-drop={drop ?? "none"}
      onDragStart={(event) => {
        event.dataTransfer.setData(TAB_DRAG_TYPE, tab.id);
        event.dataTransfer.effectAllowed = "move";
        // Panes grow their drop targets a frame later: changing the page as a drag starts can cancel it.
        requestAnimationFrame(() => useTabDrag.getState().start({ tab, paneId }));
      }}
      onDragEnd={() => useTabDrag.getState().end()}
      onClick={activate}
      onKeyDown={onKeyDown}
      onAuxClick={(event) => event.button === 1 && closeTab(tab)}
      className={`${TAB} ${FOCUS_LINE} ${DROP_LINE}`}
    >
      {tab.kind === "thread" ? <ThreadTabLabel threadId={tab.threadId} /> : <NewThreadTabLabel />}
      <button
        type="button"
        aria-label="Close tab"
        title="Close (Ctrl+W)"
        onClick={(event) => {
          event.stopPropagation();
          closeTab(tab);
        }}
        className={CLOSE}
      >
        <X className="size-3.5" />
      </button>
    </div>
  );
}

function ThreadTabLabel({ threadId }: { readonly threadId: string }) {
  const thread = useThreads((state) => state.snapshot.threads.find((candidate) => candidate.id === threadId));
  // A thread opened before the index has it still knows its agent from its own conversation.
  const agent = useChats((state) => state.chats[threadId]?.agent) ?? thread?.agent;
  const activity = useThreadActivity(threadId);
  const title = thread?.title ?? "Thread";
  return (
    <>
      {agent ? <TabAgentLogo agentId={agent} /> : null}
      <span title={title} className="min-w-0 truncate">
        {title}
      </span>
      <ActivityMark activity={activity} />
    </>
  );
}

function TabAgentLogo({ agentId }: { readonly agentId: AgentId }) {
  return <AgentLogo agentId={agentId} size={13} label={useAgentName(agentId)} />;
}

/** Shows the agent the thread will start with, which changes as another is picked in the composer. */
function NewThreadTabLabel() {
  const agent = useSettings((state) => state.settings?.chat.agent);
  return (
    <>
      {agent ? <TabAgentLogo agentId={agent} /> : <SquarePen className="size-3.5 shrink-0" />}
      <span className="min-w-0 truncate">New thread</span>
    </>
  );
}
