import { activeWorkspace, threadTab, type ThreadSummary, type Workspace } from "@kosmos/contracts";
import { Command, CommandEmpty, CommandInput, CommandItem, CommandList } from "@ui-sdk/react/command";
import { Search } from "lucide-react";
import { useMemo, useState } from "react";
import { cn } from "@/lib/class-names";
import { openThread } from "../../lib/workspace-commands.ts";
import { useAgentName } from "../../stores/agents-store.ts";
import { useThreadPicker } from "../../stores/thread-picker-store.ts";
import { useThreads } from "../../stores/threads-store.ts";
import { useWorkspaces } from "../../stores/workspaces-store.ts";
import { AgentLogo } from "../agents/AgentLogo.tsx";
import { ActivityMark, useThreadActivity } from "../threads/ActivityMark.tsx";
import { formatAge, pickableThreads } from "../threads/thread-presentation.ts";
import { useMinuteClock } from "../threads/use-minute-clock.ts";
import { Dialog, DialogContent, DialogTitle } from "../ui/dialog.tsx";

/** More than this many matches are cut, so a long history stays quick to search. */
const SHOWN = 200;

/**
 * Brings a thread into a tab: one started here before, or in the agent's own app or another tool.
 * Nothing opens by itself; this is the way in.
 */
export function ThreadPicker() {
  const open = useThreadPicker((state) => state.open);
  const workspace = useWorkspaces((state) => activeWorkspace(state.snapshot));
  return (
    <Dialog open={open && workspace !== undefined} onOpenChange={(next) => !next && useThreadPicker.getState().close()}>
      <DialogContent showCloseButton={false} className="gap-0 overflow-hidden p-0 sm:max-w-xl">
        <DialogTitle className="sr-only">Resume a thread</DialogTitle>
        {workspace && <PickerBody workspace={workspace} />}
      </DialogContent>
    </Dialog>
  );
}

function PickerBody({ workspace }: { readonly workspace: Workspace }) {
  const threads = useThreads((state) => state.snapshot.threads);
  const loaded = useThreads((state) => state.loaded);
  const [query, setQuery] = useState("");
  const now = useMinuteClock();
  const shown = useMemo(() => pickableThreads(threads, workspace.path, query).slice(0, SHOWN), [threads, workspace.path, query]);

  return (
    // `pickableThreads` already ranks the matches, so the list keeps its order.
    <Command filter={false} query={query} onQueryChange={setQuery} onAction={(id) => pick(id)}>
      <div className="flex items-center gap-2 border-b px-3">
        <Search className="size-4 shrink-0 text-muted-foreground" />
        <CommandInput
          autoFocus
          placeholder="Search threads"
          aria-label="Search threads"
          className="h-11 min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground"
        />
      </div>
      <CommandEmpty className="px-3 py-8 not-data-empty:hidden text-center text-xs text-faint-foreground">{emptyMessage(loaded, query)}</CommandEmpty>
      <CommandList aria-label="Threads" className="max-h-96 overflow-y-auto p-1.5 empty:hidden">
        {shown.map((thread) => (
          <PickerRow key={thread.id} thread={thread} open={threadTab(workspace.layout, thread.id) !== undefined} now={now} />
        ))}
      </CommandList>
    </Command>
  );
}

/** Opens the thread where the picker was asked for, and closes it. */
function pick(threadId: string): void {
  const { paneId, close } = useThreadPicker.getState();
  openThread(threadId, paneId);
  close();
}

function emptyMessage(loaded: boolean, query: string): string {
  if (!loaded) return "Loading threads…";
  if (query) return "No threads found";
  return "No threads in this folder yet";
}

interface PickerRowProps {
  readonly thread: ThreadSummary;
  /** Already a tab in this workspace, which picking it switches to. */
  readonly open: boolean;
  readonly now: number;
}

function PickerRow({ thread, open, now }: PickerRowProps) {
  const agentName = useAgentName(thread.agent);
  const activity = useThreadActivity(thread.id);
  return (
    <CommandItem
      value={thread.id}
      label={thread.title}
      className={cn("flex h-11 cursor-pointer items-center gap-3 rounded-md px-2.5 select-none data-highlighted:bg-accent", thread.settled && "text-muted-foreground")}
    >
      <span className={cn(thread.settled && "opacity-50 grayscale")}>
        <AgentLogo agentId={thread.agent} size={16} label={agentName} />
      </span>
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="truncate text-sm">{thread.title}</span>
        {thread.branch && <span className="truncate text-xs text-muted-foreground">{thread.branch}</span>}
      </span>
      {open && <span className="shrink-0 text-xs text-muted-foreground">Open</span>}
      <span className="flex shrink-0 items-center text-xs text-muted-foreground tabular-nums">
        {activity ? <ActivityMark activity={activity} /> : formatAge(thread.updatedAt, now)}
      </span>
    </CommandItem>
  );
}
