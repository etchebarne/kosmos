import type { ChatItem, ChatResponse, ChatState } from "@kosmos/contracts";
import { ArrowDown, Brain } from "lucide-react";
import { type RefObject, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { StickToBottom, useStickToBottomContext } from "use-stick-to-bottom";
import { cn } from "@/lib/class-names";
import { savedScroll, saveScroll, useRowOpen, useTimelineViews } from "../../stores/timeline-view-store.ts";
import { Button } from "../ui/button.tsx";
import { DisclosureButton } from "../ui/disclosure.tsx";
import { formatElapsed } from "./chat-presentation.ts";
import { ConversationContext, useConversation } from "./conversation-context.ts";
import { AssistantMessage, Compaction, Notice, Plan, UserMessage } from "./MessageItems.tsx";
import { ApprovalCard } from "./Requests.tsx";
import { buildTimeline, isThinking, type TimelineRow, type Turn } from "./timeline.ts";
import { WorkGroup } from "./Work.tsx";

/** Turns this close to the end always render; older ones are skipped while off screen. */
const ALWAYS_RENDERED_TURNS = 8;
/** The scroll-to-latest button waits this long, so a brief drift from the end doesn't flash it. */
const SCROLL_BUTTON_DELAY_MS = 150;

interface ConversationProps {
  readonly threadId: string;
  readonly items: readonly ChatItem[];
  readonly state: ChatState;
  readonly cwd: string;
  /** Receives the scrolling element, for whoever pages it from outside. */
  readonly scroller: RefObject<HTMLElement | null>;
  onRespond(requestId: string, response: ChatResponse): void;
}

/** The thread itself: everything said and done, pinned to the newest unless the user scrolls away. */
export function Conversation({ threadId, items, state, cwd, scroller, onRespond }: ConversationProps) {
  const running = state.status === "running" || state.elsewhere;
  const timeline = useMemo(() => buildTimeline(items, running), [items, running]);
  const context = useMemo(() => ({ threadId, cwd, children: timeline.children }), [threadId, cwd, timeline.children]);
  const returning = savedScroll(threadId);
  return (
    <ConversationContext.Provider value={context}>
      <StickToBottom className="relative min-h-0 flex-1 [container-type:size]" initial={returning && !returning.atEnd ? false : "instant"} resize="instant">
        <StickToBottom.Content scrollClassName="[scrollbar-gutter:stable_both-edges]" className="mx-auto flex w-full max-w-3xl flex-col gap-6 px-6 pt-6 pb-21">
          <Turns turns={timeline.turns} state={state} onRespond={onRespond} />
        </StickToBottom.Content>
        <ScrollMemory threadId={threadId} scroller={scroller} />
        <ScrollToBottom />
      </StickToBottom>
    </ConversationContext.Provider>
  );
}

interface TurnsProps {
  readonly turns: readonly Turn[];
  readonly state: ChatState;
  onRespond(requestId: string, response: ChatResponse): void;
}

function Turns({ turns, state, onRespond }: TurnsProps) {
  const newest = turns.at(-1);
  // A compaction is one line, with nothing to grow into: the turn before it keeps the view.
  const anchored = useAnchoredTurn(turns.findLast((turn) => !turn.compaction)?.id);
  const approvals = state.requests.filter((request) => request.kind === "approval");
  return (
    <>
      {turns.map((turn, index) => (
        <TurnSection key={turn.id} turn={turn} since={state.turnStartedAt} elsewhere={state.elsewhere} anchored={turn.id === anchored} skippable={index < turns.length - ALWAYS_RENDERED_TURNS}>
          {turn === newest && isThinking(turn, state.requests.length > 0) && <Thinking />}
          {turn === newest && state.steering.map((steer) => <UserMessage key={steer.id} item={steer} unread />)}
          {turn === newest && approvals.map((request) => <ApprovalCard key={request.id} request={request} onRespond={(response) => onRespond(request.id, response)} />)}
        </TurnSection>
      ))}
    </>
  );
}

/**
 * The turn that began while this thread was open. It's given the height of the view, so following
 * the end puts its prompt at the top with room below for the answer to grow into.
 */
function useAnchoredTurn(newestId: string | undefined): string | null {
  const { scrollToBottom, isAtBottom } = useStickToBottomContext();
  const seen = useRef(newestId);
  // Read when a turn begins, never a reason to look again: scrolling away later must not re-anchor.
  const following = useRef(isAtBottom);
  following.current = isAtBottom;
  const [anchored, setAnchored] = useState<string | null>(null);
  useEffect(() => {
    if (newestId === seen.current) return;
    seen.current = newestId;
    if (newestId && following.current) setAnchored(newestId);
  }, [newestId]);
  const { threadId } = useConversation();
  const followRequests = useTimelineViews((state) => state.views[threadId]?.followRequests ?? 0);
  const answered = useRef(followRequests);
  useEffect(() => {
    if (followRequests === answered.current) return;
    answered.current = followRequests;
    void scrollToBottom();
  }, [followRequests, scrollToBottom]);
  return anchored;
}

interface TurnSectionProps {
  readonly turn: Turn;
  readonly since: number | null;
  /** The turn is another app's, so it has no clock here. */
  readonly elsewhere: boolean;
  readonly anchored: boolean;
  readonly skippable: boolean;
  readonly children: React.ReactNode;
}

function TurnSection({ turn, since, elsewhere, anchored, skippable, children }: TurnSectionProps) {
  const { threadId } = useConversation();
  const [open, setOpen] = useRowOpen(threadId, `${turn.id}:fold`, turn.fold?.defaultOpen);
  const rows = turn.fold && !open ? turn.fold.visible : turn.rows;
  return (
    <section className={cn("flex flex-col gap-3", anchored && "min-h-[calc(100cqh-4rem)]", skippable && "[content-visibility:auto] [contain-intrinsic-size:auto_6rem]")}>
      {turn.prompt && <UserMessage item={turn.prompt} />}
      {turn.active && !turn.compaction && since !== null && <Working since={since} />}
      {turn.active && elsewhere && <WorkingElsewhere />}
      {turn.fold && (
        <DisclosureButton open={open} onToggle={() => setOpen(!open)}>
          {turn.fold.label}
        </DisclosureButton>
      )}
      {rows.map((row) => (turn.fold && isStopNotice(row) ? null : <Row key={row.id} row={row} />))}
      {children}
    </section>
  );
}

/** The fold's own line already says the turn was stopped. */
function isStopNotice(row: TimelineRow): boolean {
  return row.kind === "notice" && row.item.ends === "interrupted";
}

function Row({ row }: { readonly row: TimelineRow }) {
  switch (row.kind) {
    case "assistant":
      return <AssistantMessage item={row.item} final={row.final} />;
    case "work":
      return <WorkGroup id={row.id} entries={row.entries} live={row.live} />;
    case "plan":
      return <Plan item={row.item} />;
    case "notice":
      return <Notice item={row.item} />;
    case "compaction":
      return <Compaction item={row.item} />;
  }
}

/** Heads the running turn: the agent is at it, and for how long. */
function Working({ since }: { readonly since: number }) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  return (
    <p className="py-1 text-sm select-none">
      <span className="shimmer-text">Working for {formatElapsed(now - since)}</span>
    </p>
  );
}

/** Heads a turn another app is running: it can be watched here, and nothing says when it began. */
function WorkingElsewhere() {
  return (
    <p className="py-1 text-sm select-none">
      <span className="shimmer-text">Working in another app</span>
    </p>
  );
}

/** Ends the running turn while nothing is being written or run. */
function Thinking() {
  return (
    <p className="flex items-center gap-2 py-1 text-sm text-muted-foreground select-none">
      <Brain className="size-3.5 shrink-0" />
      <span className="shimmer-text">Thinking</span>
    </p>
  );
}

/** Puts the thread back where it was left, and remembers where it's left this time. */
function ScrollMemory({ threadId, scroller }: { readonly threadId: string; readonly scroller: RefObject<HTMLElement | null> }) {
  const { scrollRef, isAtBottom } = useStickToBottomContext();
  const atEnd = useRef(isAtBottom);
  atEnd.current = isAtBottom;
  useLayoutEffect(() => {
    const element = scrollRef.current;
    if (!element) return;
    scroller.current = element;
    const saved = savedScroll(threadId);
    if (saved && !saved.atEnd) element.scrollTop = saved.top;
    return () => {
      saveScroll(threadId, { top: element.scrollTop, atEnd: atEnd.current });
      scroller.current = null;
    };
  }, [threadId, scrollRef, scroller]);
  return null;
}

function ScrollToBottom() {
  const { isAtBottom, scrollToBottom } = useStickToBottomContext();
  const [shown, setShown] = useState(false);
  useEffect(() => {
    if (isAtBottom) return setShown(false);
    const timer = setTimeout(() => setShown(true), SCROLL_BUTTON_DELAY_MS);
    return () => clearTimeout(timer);
  }, [isAtBottom]);
  if (!shown) return null;
  return (
    <Button variant="secondary" size="icon-sm" aria-label="Scroll to latest" onClick={() => void scrollToBottom()} className="absolute bottom-14 left-1/2 -translate-x-1/2 rounded-full">
      <ArrowDown />
    </Button>
  );
}
