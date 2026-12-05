import type { ThreadSummary } from "@kosmos/contracts";
import { CircleCheck, Undo2 } from "lucide-react";
import { cn } from "@/lib/class-names";
import { useAgentName } from "../../stores/agents-store.ts";
import { useChats } from "../../stores/chat-store.ts";
import { Spinner } from "../ui/spinner.tsx";
import { AgentLogo } from "../agents/AgentLogo.tsx";
import { Tooltip, TooltipContent, TooltipTrigger } from "../ui/tooltip.tsx";
import { formatAge } from "./thread-presentation.ts";

interface ThreadRowProps {
  readonly thread: ThreadSummary;
  readonly selected: boolean;
  readonly now: number;
  onSelect(): void;
  /** Settles an active thread, or brings a settled one back. */
  onToggleSettled(): void;
}

const ROW = "w-full cursor-pointer rounded-md text-left outline-none select-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset";
// The row's own hover would drop while the pointer is on its action, so the item owns it.
const ROW_STATE = "group-hover/row:bg-sidebar-accent data-[selected=true]:bg-sidebar-accent data-[selected=true]:text-foreground";
// The action takes the age's place while the row is hovered or focused.
const AGE = "shrink-0 tabular-nums group-focus-within/row:invisible group-hover/row:invisible";
const ACTION =
  "absolute flex cursor-pointer items-center gap-1 rounded-md text-xs text-muted-foreground opacity-0 outline-none hover:text-foreground focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring group-focus-within/row:opacity-100 group-hover/row:opacity-100";

/** An active thread: its project, agent and age above the title. */
export function ThreadCard({ thread, selected, now, onSelect, onToggleSettled }: ThreadRowProps) {
  const agentName = useAgentName(thread.agent);
  return (
    <li className="group/row relative py-px [content-visibility:auto] [contain-intrinsic-size:auto_3.5rem]">
      <button type="button" data-selected={selected} onClick={onSelect} title={thread.title} className={cn(ROW, ROW_STATE, "px-2.5 py-2")}>
        <span className="flex h-4 items-center gap-1.5 text-xs text-muted-foreground">
          <AgentLogo agentId={thread.agent} size={13} label={agentName} />
          <span className="min-w-0 truncate">{thread.project?.name ?? "No project"}</span>
          <span className={cn(AGE, "ml-auto flex items-center")}><ThreadActivity thread={thread} age={formatAge(thread.updatedAt, now)} /></span>
        </span>
        <span className="mt-1 block truncate text-sm font-medium text-foreground">{thread.title}</span>
      </button>
      <button type="button" aria-label="Settle thread" onClick={onToggleSettled} className={cn(ACTION, "top-[0.4375rem] right-1.5 h-5 px-1")}>
        <CircleCheck className="size-3" />
        Settle
      </button>
    </li>
  );
}

/** A spinner while a turn runs on the thread, here or in another app; a mark when it waits on the user; else its age. */
function ThreadActivity({ thread, age }: { readonly thread: ThreadSummary; readonly age: string }) {
  const state = useChats((chats) => chats.chats[thread.id]?.state);
  if (state && state.requests.length > 0) return <span role="img" aria-label="Waiting for you" className="size-2 rounded-full bg-warning" />;
  // The open conversation knows first; the list says it for threads this window never opened.
  if (state?.status === "running" || thread.running === "here") return <Spinner label="Working" className="size-3" />;
  if (thread.running === "elsewhere") return <Spinner label="Working in another app" className="size-3" />;
  return age;
}

/** A settled thread: one line, its agent dimmed until hovered. */
export function ThreadSlimRow({ thread, selected, now, onSelect, onToggleSettled }: ThreadRowProps) {
  const agentName = useAgentName(thread.agent);
  return (
    <li className="group/row relative [content-visibility:auto] [contain-intrinsic-size:auto_2.25rem]">
      <button
        type="button"
        data-selected={selected}
        onClick={onSelect}
        title={thread.project ? `${thread.title} · ${thread.project.name}` : thread.title}
        className={cn(ROW, ROW_STATE, "flex h-9 items-center gap-2.5 px-2.5 text-muted-foreground group-hover/row:text-foreground")}
      >
        <span className="opacity-40 grayscale transition group-hover/row:opacity-100 group-hover/row:grayscale-0">
          <AgentLogo agentId={thread.agent} size={14} label={agentName} />
        </span>
        <span className="min-w-0 flex-1 truncate text-sm">{thread.title}</span>
        <span className={cn(AGE, "text-xs")}>{formatAge(thread.updatedAt, now)}</span>
      </button>
      <Tooltip>
        <TooltipTrigger
          render={<button type="button" aria-label="Un-settle thread" onClick={onToggleSettled} className={cn(ACTION, "top-2 right-1.5 size-5 justify-center")} />}
        >
          <Undo2 className="size-3.5" />
        </TooltipTrigger>
        <TooltipContent side="right">Un-settle thread</TooltipContent>
      </Tooltip>
    </li>
  );
}
