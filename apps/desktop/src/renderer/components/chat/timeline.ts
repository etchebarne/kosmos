import type { AssistantItem, ChatItem, CompactionItem, NoticeItem, PlanItem, ReasoningItem, ToolItem, ToolKind, UserItem } from "@kosmos/contracts";
import { displayPath, formatDuration } from "./chat-presentation.ts";

/** Something the agent did on the way to its answer. */
export type WorkEntry = ReasoningItem | ToolItem;

export type TimelineRow =
  | { readonly kind: "assistant"; readonly id: string; readonly item: AssistantItem; /** The turn's last word, which gets the copy and time line. */ readonly final: boolean }
  | { readonly kind: "work"; readonly id: string; readonly entries: readonly WorkEntry[]; /** The running turn's newest work, shown as the one thing happening now. */ readonly live: boolean }
  | { readonly kind: "plan"; readonly id: string; readonly item: PlanItem }
  | { readonly kind: "notice"; readonly id: string; readonly item: NoticeItem }
  | { readonly kind: "compaction"; readonly id: string; readonly item: CompactionItem };

/** A finished turn's work, tucked behind one line under its prompt. */
export interface TurnFold {
  readonly label: string;
  /** What stays in view while the rest is folded. */
  readonly visible: readonly TimelineRow[];
  readonly defaultOpen: boolean;
}

/** One prompt and everything that came of it. */
export interface Turn {
  readonly id: string;
  /** Null for what an agent's history holds before the first prompt. */
  readonly prompt: UserItem | null;
  readonly rows: readonly TimelineRow[];
  readonly fold: TurnFold | null;
  /** The turn still running. */
  readonly active: boolean;
  /** A compaction that was asked for, which is the whole turn: its own line says all there is to say. */
  readonly compaction: boolean;
}

export interface Timeline {
  readonly turns: readonly Turn[];
  /** Each subagent's own calls, by the id of the call that ran it. */
  readonly children: ReadonlyMap<string, readonly ToolItem[]>;
}

export function buildTimeline(items: readonly ChatItem[], running: boolean): Timeline {
  const children = subagentCalls(items);
  const nested = new Set([...children.values()].flat().map((item) => item.id));
  const sections = turnSections(items.filter((item) => !nested.has(item.id)));
  return { turns: sections.map((section, index) => turn(section, sections[index + 1]?.prompt ?? null, running && index === sections.length - 1)), children };
}

function subagentCalls(items: readonly ChatItem[]): Map<string, ToolItem[]> {
  const ids = new Set(items.map((item) => item.id));
  const children = new Map<string, ToolItem[]>();
  for (const item of items) {
    if (item.kind !== "tool" || item.parentId === null || !ids.has(item.parentId)) continue;
    children.set(item.parentId, [...(children.get(item.parentId) ?? []), item]);
  }
  return children;
}

interface TurnSection {
  readonly prompt: UserItem | null;
  readonly entries: ChatItem[];
}

function turnSections(items: readonly ChatItem[]): TurnSection[] {
  const sections: TurnSection[] = [];
  for (const item of items) {
    if (item.kind === "user") sections.push({ prompt: item, entries: [] });
    else if (sections.length === 0 || isAskedCompaction(item)) sections.push({ prompt: null, entries: [item] });
    else sections.at(-1)!.entries.push(item);
  }
  return sections;
}

/** One the agent didn't begin by itself in the middle of other work, so it is a turn of its own with no prompt. */
function isAskedCompaction(item: ChatItem | undefined): boolean {
  return item?.kind === "compaction" && item.trigger !== "agent";
}

/** `next` is the prompt that follows this one's work, if a prompt does; `active` is the newest turn still running. */
function turn(section: TurnSection, next: UserItem | null, active: boolean): Turn {
  const rows = turnRows(section.entries, active);
  const id = section.prompt?.id ?? section.entries[0]!.id;
  return { id, prompt: section.prompt, rows, fold: active ? null : turnFold(section, rows, next), active, compaction: section.prompt === null && isAskedCompaction(section.entries[0]) };
}

function turnRows(entries: readonly ChatItem[], active: boolean): TimelineRow[] {
  const rows: TimelineRow[] = [];
  let group: WorkEntry[] = [];
  const closeGroup = (live: boolean) => {
    if (group.length > 0) rows.push({ kind: "work", id: `${group[0]!.id}:work`, entries: group, live });
    group = [];
  };
  const finalId = active ? null : entries.findLast((entry) => entry.kind === "assistant")?.id;
  for (const entry of entries) {
    if (isWork(entry)) {
      if (isShownWork(entry)) group.push(entry);
      continue;
    }
    closeGroup(false);
    if (entry.kind === "assistant") rows.push({ kind: "assistant", id: entry.id, item: entry, final: entry.id === finalId });
    else if (entry.kind === "plan") rows.push({ kind: "plan", id: entry.id, item: entry });
    else if (entry.kind === "notice") rows.push({ kind: "notice", id: entry.id, item: entry });
    else if (entry.kind === "compaction") rows.push({ kind: "compaction", id: entry.id, item: entry });
  }
  closeGroup(active);
  return rows;
}

function isWork(item: ChatItem): item is WorkEntry {
  return item.kind === "reasoning" || item.kind === "tool";
}

/** Thinking with nothing in it is only noise. */
function isShownWork(entry: WorkEntry): boolean {
  return entry.kind === "tool" || entry.streaming || entry.text.trim() !== "";
}

function turnFold(section: TurnSection, rows: readonly TimelineRow[], next: UserItem | null): TurnFold | null {
  const notices = section.entries.filter((entry) => entry.kind === "notice");
  // A failed turn stays open: what went wrong is the thing to read.
  if (notices.some((notice) => notice.ends === "failed")) return null;
  const stopped = notices.find((notice) => notice.ends === "interrupted");
  const answer = rows.findLast((row) => row.kind === "assistant");
  const visible = rows.filter((row) => row === answer || row.kind === "compaction" || (row.kind === "notice" && row.item.ends === null));
  if (visible.length === rows.length - (stopped ? 1 : 0)) return null;
  // Work a steer landed in went on until the steer was read, whatever its last item says.
  const end = next?.steer ? next : (stopped ?? answer?.item ?? section.entries.at(-1));
  return { label: foldLabel(stopped !== undefined, elapsedBetween(section.prompt, end)), visible, defaultOpen: stopped !== undefined && next === null };
}

function elapsedBetween(from: ChatItem | null, to: ChatItem | undefined): number | null {
  if (!from || !to || from.createdAt === 0 || to.createdAt < from.createdAt) return null;
  return to.createdAt - from.createdAt;
}

function foldLabel(stopped: boolean, elapsed: number | null): string {
  if (stopped) return elapsed === null ? "You stopped this response" : `You stopped after ${formatDuration(elapsed)}`;
  return elapsed === null ? "Worked" : `Worked for ${formatDuration(elapsed)}`;
}

/** Nothing is being written or run right now, so the agent must be thinking. */
export function isThinking(turn: Turn, awaitingUser: boolean): boolean {
  if (!turn.active || turn.compaction || awaitingUser) return false;
  const newest = turn.rows.at(-1);
  if (!newest) return true;
  return newest.kind === "assistant" ? !newest.item.streaming : newest.kind !== "work";
}

interface Clause {
  readonly kinds: readonly ToolKind[];
  /** Lower reads first, and survives when there are too many clauses. */
  readonly rank: number;
  readonly one: string;
  readonly many: string;
  /** Count the files touched rather than the calls. */
  readonly byTitle?: boolean;
}

const CLAUSES: readonly Clause[] = [
  { kinds: ["command"], rank: 0, one: "ran 1 command", many: "ran # commands" },
  { kinds: ["edit"], rank: 0, one: "edited 1 file", many: "edited # files", byTitle: true },
  { kinds: ["read"], rank: 1, one: "read 1 file", many: "read # files", byTitle: true },
  { kinds: ["search"], rank: 1, one: "searched once", many: "searched # times" },
  { kinds: ["fetch"], rank: 1, one: "fetched 1 page", many: "fetched # pages" },
  { kinds: ["agent"], rank: 1, one: "ran 1 subagent", many: "ran # subagents" },
  { kinds: ["mcp", "other"], rank: 2, one: "used 1 tool", many: "used # tools" },
];

const SHOWN_CLAUSES = 2;

/** A group of work in one sentence: `Ran 3 commands, read 2 files, and performed 1 other action`. */
export function workSummary(entries: readonly WorkEntry[]): string {
  const tools = entries.filter((entry) => entry.kind === "tool");
  if (tools.length === 0) return entries.length > 1 ? `Thought (×${entries.length})` : "Thought";
  const counted = CLAUSES.map((clause) => ({ clause, count: clauseCount(clause, tools) })).filter(({ count }) => count > 0);
  const ranked = counted.toSorted((a, b) => a.clause.rank - b.clause.rank);
  const shown = ranked.slice(0, SHOWN_CLAUSES).map(({ clause, count }) => (count === 1 ? clause.one : clause.many.replace("#", String(count))));
  const others = ranked.slice(SHOWN_CLAUSES).reduce((sum, { count }) => sum + count, 0);
  if (others > 0) shown.push(`performed ${others} other ${others === 1 ? "action" : "actions"}`);
  return capitalized(sentenceList(shown));
}

function clauseCount(clause: Clause, tools: readonly ToolItem[]): number {
  const matching = tools.filter((tool) => clause.kinds.includes(tool.tool));
  return clause.byTitle ? new Set(matching.map((tool) => tool.title)).size : matching.length;
}

function sentenceList(parts: readonly string[]): string {
  if (parts.length <= 2) return parts.join(" and ");
  return `${parts.slice(0, -1).join(", ")}, and ${parts.at(-1)}`;
}

function capitalized(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** A tool call failed if it says so, was refused, or exited non-zero whatever else it claims. */
export function toolFailed(tool: ToolItem): boolean {
  return tool.status === "failed" || tool.status === "declined" || (tool.exitCode !== null && tool.exitCode !== 0);
}

const PREVIEW_LENGTH = 240;

/** Thinking as one line: its markdown flattened, long enough to fill a row and no longer. */
export function reasoningPreview(text: string): string {
  return plainLine(text.slice(0, PREVIEW_LENGTH * 4)).slice(0, PREVIEW_LENGTH);
}

/** What the agent is thinking about right now: its newest bold heading, else its first sentence. */
export function reasoningHeadline(text: string): string {
  const heading = [...text.matchAll(/\*\*(.+?)\*\*/g)].at(-1)?.[1];
  if (heading) return heading.trim();
  return /^(.*?[.!?])(\s|$)/.exec(plainLine(text))?.[1] ?? plainLine(text).slice(0, PREVIEW_LENGTH);
}

function plainLine(markdown: string): string {
  return markdown
    .replace(/[*_`#>]+/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

/** The user's own messages, oldest first, for stepping back through them; repeats in a row count once. */
export function promptHistory(items: readonly ChatItem[]): string[] {
  const prompts = items.filter((item) => item.kind === "user" && item.text !== "").map((item) => (item as UserItem).text);
  return prompts.filter((prompt, index) => prompt !== prompts[index - 1]);
}

/** The one line that says what a tool call does, in the tense of where it stands. */
export function toolLabel(tool: ToolItem, cwd: string): string {
  const running = tool.status === "running";
  const subject = tool.tool === "read" || tool.tool === "edit" ? displayPath(tool.title, cwd) : (tool.title.split("\n")[0] ?? "");
  if (subject === "") return tool.name;
  if (tool.tool === "read") return `${running ? "Reading" : "Read"} ${subject}`;
  if (tool.tool === "search") return `${running ? "Searching" : "Searched"} ${subject}`;
  return subject;
}
