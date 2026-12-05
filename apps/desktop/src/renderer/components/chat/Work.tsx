import type { ReasoningItem, ToolItem, ToolKind } from "@kosmos/contracts";
import { Bot, Brain, FilePen, FileText, Globe, Hammer, type LucideIcon, Plug, Search, Terminal, Wrench, X } from "lucide-react";
import { cn } from "@/lib/class-names";
import { useRowOpen } from "../../stores/timeline-view-store.ts";
import { Disclosure } from "../ui/disclosure.tsx";
import { useConversation } from "./conversation-context.ts";
import { ChangeCount, DiffView } from "./DiffView.tsx";
import { Markdown } from "./Markdown.tsx";
import { reasoningHeadline, reasoningPreview, toolFailed, toolLabel, type WorkEntry, workSummary } from "./timeline.ts";

const ICONS: Readonly<Record<ToolKind, LucideIcon>> = {
  command: Terminal,
  read: FileText,
  edit: FilePen,
  search: Search,
  fetch: Globe,
  agent: Bot,
  mcp: Plug,
  other: Wrench,
};

const DETAILS = "mt-1 mb-2 ml-1.5 flex flex-col gap-2 border-l pl-4";

interface WorkGroupProps {
  readonly id: string;
  readonly entries: readonly WorkEntry[];
  /** The running turn's newest work: the row says what's happening now rather than summing up. */
  readonly live: boolean;
}

/** A run of the agent's work: alone it's its own row, together it's one line that opens to the list. */
export function WorkGroup({ id, entries, live }: WorkGroupProps) {
  const { threadId } = useConversation();
  const [open, setOpen] = useRowOpen(threadId, id);
  if (entries.length === 1) return <WorkEntryRow entry={entries[0]!} />;
  return (
    <Disclosure open={open} onOpenChange={setOpen} summary={live ? <EntrySummary entry={entries.at(-1)!} /> : <GroupSummary entries={entries} />}>
      <div className="mt-1 mb-2 ml-1.5 flex flex-col border-l pl-4">
        {entries.map((entry) => (
          <WorkEntryRow key={entry.id} entry={entry} />
        ))}
      </div>
    </Disclosure>
  );
}

function GroupSummary({ entries }: { readonly entries: readonly WorkEntry[] }) {
  const newestTool = entries.findLast((entry) => entry.kind === "tool");
  return (
    <>
      <Hammer className="size-3.5 shrink-0" />
      <span className="min-w-0 truncate">{workSummary(entries)}</span>
      {newestTool && toolFailed(newestTool) && <Failed />}
    </>
  );
}

function WorkEntryRow({ entry }: { readonly entry: WorkEntry }) {
  return entry.kind === "reasoning" ? <ReasoningRow item={entry} /> : <ToolRow item={entry} />;
}

function EntrySummary({ entry }: { readonly entry: WorkEntry }) {
  return entry.kind === "reasoning" ? <ReasoningSummary item={entry} /> : <ToolSummary item={entry} />;
}

/** The agent's thinking: a line of it, opening to all of it. */
function ReasoningRow({ item }: { readonly item: ReasoningItem }) {
  const { threadId } = useConversation();
  const [open, setOpen] = useRowOpen(threadId, item.id);
  return (
    <Disclosure open={open} onOpenChange={setOpen} summary={<ReasoningSummary item={item} />}>
      <div className={cn(DETAILS, "max-h-96 overflow-auto")}>
        <Markdown text={item.text} streaming={item.streaming} className="text-muted-foreground select-text" />
      </div>
    </Disclosure>
  );
}

function ReasoningSummary({ item }: { readonly item: ReasoningItem }) {
  const line = item.streaming ? reasoningHeadline(item.text) || "Thinking" : reasoningPreview(item.text);
  return (
    <>
      <Brain className="size-3.5 shrink-0" />
      <span className={cn("min-w-0 truncate", item.streaming && "shimmer-text")}>{line}</span>
    </>
  );
}

/** One thing the agent did: a line saying what, opening to how it went. */
function ToolRow({ item }: { readonly item: ToolItem }) {
  const { threadId, children } = useConversation();
  const [open, setOpen] = useRowOpen(threadId, item.id);
  const calls = children.get(item.id) ?? [];
  const hasDetails = item.input !== null || Boolean(item.output) || item.diffs.length > 0 || calls.length > 0;
  if (!hasDetails) {
    return (
      <div className="flex min-w-0 items-center gap-2 py-1 text-sm text-muted-foreground select-none">
        <ToolSummary item={item} />
      </div>
    );
  }
  return (
    <Disclosure open={open} onOpenChange={setOpen} summary={<ToolSummary item={item} />}>
      <div className={cn(DETAILS, "select-text")}>
        {item.input !== null && <Output text={item.input} />}
        {item.diffs.map((diff, index) => (
          <DiffView key={index} diff={diff} />
        ))}
        {calls.map((call) => (
          <ToolRow key={call.id} item={call} />
        ))}
        {item.output && <Output text={item.output} failed={toolFailed(item)} />}
        {item.exitCode !== null && item.exitCode !== 0 && <p className="text-xs text-faint-foreground select-none">exit {item.exitCode}</p>}
      </div>
    </Disclosure>
  );
}

function ToolSummary({ item }: { readonly item: ToolItem }) {
  const { cwd } = useConversation();
  const Icon = ICONS[item.tool];
  return (
    <>
      <Icon className="size-3.5 shrink-0" />
      <span className={cn("min-w-0 truncate", item.tool === "command" && "font-mono text-label", item.status === "declined" && "line-through", item.status === "running" && "shimmer-text")}>
        {toolLabel(item, cwd)}
      </span>
      {item.tool === "edit" && <ChangeCount diffs={item.diffs} />}
      {item.status !== "running" && toolFailed(item) && <Failed />}
    </>
  );
}

function Failed() {
  return <X aria-label="Failed" className="size-3.5 shrink-0 text-destructive-foreground" />;
}

function Output({ text, failed = false }: { readonly text: string; readonly failed?: boolean }) {
  return (
    <pre className={cn("max-h-80 overflow-auto rounded-md border depth-well px-2.5 py-1.5 font-mono text-xs leading-5 whitespace-pre-wrap", failed ? "text-destructive-foreground" : "text-muted-foreground")}>
      {text}
    </pre>
  );
}
