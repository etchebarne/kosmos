import type { AssistantItem, ChatAttachment, CompactionItem, NoticeItem, PlanItem } from "@kosmos/contracts";
import { Button as UnstyledButton } from "@ui-sdk/react/button";
import { Check, Copy, CornerDownRight, FileText, Image, LoaderCircle } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { isImage, referenceTo, splitReferences } from "../../lib/attachment-reference.ts";
import { cn } from "@/lib/class-names";
import { compactionLabel, formatTimestamp } from "./chat-presentation.ts";
import { InlineAttachment } from "./InlineAttachment.tsx";
import { Markdown } from "./Markdown.tsx";

/** A message taller than this folds to half of it, so one long paste doesn't bury the thread. */
const FOLDED_PX = 176;

interface UserMessageProps {
  readonly item: { readonly text: string; readonly attachments: readonly ChatAttachment[]; readonly createdAt?: number; readonly steer?: boolean };
  /** A steer the agent hasn't read yet. */
  readonly unread?: boolean;
}

/** What the user said, set to the right like their side of any conversation. */
export function UserMessage({ item, unread = false }: UserMessageProps) {
  const parts = splitReferences(item.text, item.attachments);
  // An attachment the text points at shows there; only the rest sit above the message.
  const loose = item.attachments.filter((attachment) => !parts.includes(attachment));
  return (
    <div className="group/message flex flex-col items-end gap-1.5">
      {loose.length > 0 && (
        <div className="flex max-w-[80%] flex-wrap justify-end gap-1.5">
          {loose.map((attachment) => (
            <AttachmentChip key={attachment.path} attachment={attachment} />
          ))}
        </div>
      )}
      {item.text && <UserBubble text={item.text} parts={parts} />}
      <div className="flex items-center justify-end gap-1.5">
        {(unread || item.steer) && <SteerBadge unread={unread} />}
        <MessageActions text={item.text} at={item.createdAt ?? 0} />
      </div>
    </div>
  );
}

/** Marks a message that went into a turn already running; always in view, unlike the actions beside it. */
function SteerBadge({ unread }: { readonly unread: boolean }) {
  return (
    <span className="flex h-5 items-center gap-1 text-xs text-faint-foreground select-none">
      <CornerDownRight className="size-3" />
      {unread ? <span className="shimmer-text">Steer · waiting to be read</span> : "Steer"}
    </span>
  );
}

function UserBubble({ text, parts }: { readonly text: string; readonly parts: readonly (string | ChatAttachment)[] }) {
  const body = useRef<HTMLDivElement>(null);
  const [foldable, setFoldable] = useState(false);
  const [expanded, setExpanded] = useState(false);
  useLayoutEffect(() => setFoldable((body.current?.scrollHeight ?? 0) >= FOLDED_PX * 2), [text]);
  const folded = foldable && !expanded;
  return (
    <div className="flex max-w-[80%] flex-col items-end gap-1">
      <div ref={body} className={cn("rounded-2xl bg-secondary px-4 py-2.5 text-sm leading-relaxed break-words whitespace-pre-wrap text-secondary-foreground", folded && "fade-out-bottom max-h-44 overflow-hidden")}>
        {parts.map((part, index) => (typeof part === "string" ? part : <InlineAttachment key={index} {...referenceTo(part)} />))}
      </div>
      {foldable && (
        <UnstyledButton aria-expanded={expanded} onClick={() => setExpanded(!expanded)} className={ACTION}>
          {expanded ? "Show less" : "Show full message"}
        </UnstyledButton>
      )}
    </div>
  );
}

const ACTION = "cursor-pointer rounded-sm px-1 text-xs text-faint-foreground outline-none select-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring";

/** A reply the agent wrote, with its copy and time line when it's the turn's last word. */
export function AssistantMessage({ item, final }: { readonly item: AssistantItem; readonly final: boolean }) {
  const empty = !item.streaming && item.text.trim() === "";
  return (
    <div className="group/message flex flex-col gap-1.5">
      {empty ? <p className="text-sm text-faint-foreground select-none">(empty response)</p> : <Markdown text={item.text} streaming={item.streaming} />}
      {final && !empty && <MessageActions text={item.text} at={item.createdAt} />}
    </div>
  );
}

/** Copy and when, out of the way until the message is pointed at; it keeps its height so nothing moves. */
function MessageActions({ text, at, className }: { readonly text: string; readonly at: number; readonly className?: string }) {
  return (
    <div className={cn("flex h-5 items-center gap-1.5 opacity-0 group-focus-within/message:opacity-100 group-hover/message:opacity-100 [@media(hover:none)]:opacity-100", className)}>
      {at > 0 && (
        <time dateTime={new Date(at).toISOString()} className="text-xs text-faint-foreground select-none">
          {formatTimestamp(at, Date.now())}
        </time>
      )}
      {text && <CopyButton text={text} />}
    </div>
  );
}

const COPIED_MS = 1000;

function CopyButton({ text }: { readonly text: string }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), COPIED_MS);
    return () => clearTimeout(timer);
  }, [copied]);
  const copy = () => void navigator.clipboard.writeText(text).then(() => setCopied(true));
  const Icon = copied ? Check : Copy;
  return (
    <UnstyledButton aria-label={copied ? "Copied" : "Copy message"} disabled={copied} onClick={copy} className={ACTION}>
      <Icon className="size-3.5" />
    </UnstyledButton>
  );
}

export function AttachmentChip({ attachment }: { readonly attachment: ChatAttachment }) {
  const Icon = isImage(attachment) ? Image : FileText;
  return (
    <span className="flex h-7 max-w-56 items-center gap-1.5 rounded-md border px-2 text-xs text-muted-foreground">
      <Icon className="size-3.5 shrink-0" />
      <span className="truncate">{attachment.name}</span>
    </span>
  );
}

/** The agent's own to-do list for the task. */
export function Plan({ item }: { readonly item: PlanItem }) {
  return (
    <ul className="flex flex-col gap-1.5 rounded-xl border px-3.5 py-3 text-sm">
      {item.entries.map((entry, index) => (
        <li key={index} className={cn("flex items-start gap-2.5", entry.status === "completed" ? "text-muted-foreground line-through" : entry.status === "pending" && "text-muted-foreground")}>
          <span className="flex h-5 shrink-0 items-center">
            {entry.status === "completed" && <Check aria-label="Done" className="size-3.5" />}
            {entry.status === "inProgress" && <LoaderCircle aria-label="In progress" className="size-3.5 animate-spin" />}
            {entry.status === "pending" && <span aria-label="To do" className="m-px size-3 rounded-full border border-input" />}
          </span>
          <span className="min-w-0">{entry.text}</span>
        </li>
      ))}
    </ul>
  );
}

/** Something that happened to the conversation: a line across it, red when it's a failure. */
export function Notice({ item }: { readonly item: NoticeItem }) {
  if (item.level === "error") return <p className="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-sm break-words whitespace-pre-wrap text-destructive-foreground">{item.text}</p>;
  return <Divider>{item.text}</Divider>;
}

/** The conversation being summarized to make room: a line across it, alive while it's happening. */
export function Compaction({ item }: { readonly item: CompactionItem }) {
  const label = compactionLabel(item);
  return <Divider className={item.status === "failed" ? "text-destructive-foreground" : undefined}>{item.status === "running" ? <span className="shimmer-text">{label}</span> : label}</Divider>;
}

function Divider({ className, children }: { readonly className?: string | undefined; readonly children: React.ReactNode }) {
  return (
    <p className={cn("flex items-center gap-3 text-xs text-faint-foreground select-none", className)}>
      <span className="h-px flex-1 bg-border" />
      <span className="min-w-0 break-words">{children}</span>
      <span className="h-px flex-1 bg-border" />
    </p>
  );
}
