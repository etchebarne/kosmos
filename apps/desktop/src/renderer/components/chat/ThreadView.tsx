import { type ApprovalRequest, type ChatSnapshot, type FollowUp, isSlashCommand, type QuestionRequest, type QueuedMessage, type ThreadSummary } from "@kosmos/contracts";
import { Button as UnstyledButton } from "@ui-sdk/react/button";
import { X } from "lucide-react";
import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { type OutgoingMessage, useChats } from "../../stores/chat-store.ts";
import { useDrafts } from "../../stores/drafts-store.ts";
import { useSettings } from "../../stores/settings-store.ts";
import { useThreads } from "../../stores/threads-store.ts";
import { useTimelineViews } from "../../stores/timeline-view-store.ts";
import { Composer, type ComposerAnswer } from "../composer/Composer.tsx";
import { FolderRow } from "../composer/FolderRow.tsx";
import { idleCompactionOffer, useNowPast } from "../composer/idle-compaction.ts";
import { Spinner } from "../ui/spinner.tsx";
import { Centered, COLUMN } from "./chat-layout.tsx";
import { Conversation } from "./Conversation.tsx";
import { QuestionPanel, useQuestionFlow } from "./Requests.tsx";
import { promptHistory } from "./timeline.ts";

/** One thread's conversation and the composer that continues it. */
export function ThreadView({ threadId }: { readonly threadId: string }) {
  const thread = useThreads((state) => state.snapshot.threads.find((candidate) => candidate.id === threadId));
  const chat = useChats((state) => state.chats[threadId]);
  const error = useChats((state) => state.errors[threadId]);
  const scroller = useRef<HTMLElement>(null);
  useEffect(() => useChats.getState().open(threadId), [threadId]);
  if (!chat) return <Centered>{error ? <p className="max-w-md text-center text-sm text-destructive-foreground">{error}</p> : <Spinner label="Opening thread" />}</Centered>;
  const question = chat.state.requests.find((request) => request.kind === "question");
  return (
    <div className="flex min-h-0 flex-1 flex-col" onKeyDown={(event) => pageConversation(event, scroller.current)}>
      <Conversation threadId={threadId} items={chat.items} state={chat.state} cwd={chat.cwd} scroller={scroller} onRespond={(requestId, response) => useChats.getState().respond(threadId, requestId, response)} />
      <div className={`${COLUMN} flex shrink-0 flex-col gap-2 pb-3`}>
        {error && <p className="text-sm text-destructive-foreground">{error}</p>}
        <QueuedMessages threadId={threadId} queued={chat.state.queued} running={chat.state.status === "running"} compacting={chat.state.compacting} />
        {question ? <AnsweringComposer key={question.id} chat={chat} thread={thread} question={question} /> : <ThreadComposer chat={chat} thread={thread} />}
      </div>
    </div>
  );
}

/** A page is the view less this much, so the last lines read stay in sight. */
const PAGE_OVERLAP_PX = 36;

/** PageUp and PageDown scroll the conversation from wherever the keys are, the composer included. */
function pageConversation(event: KeyboardEvent, scroller: HTMLElement | null) {
  if (!scroller || (event.key !== "PageUp" && event.key !== "PageDown")) return;
  event.preventDefault();
  const page = scroller.clientHeight - PAGE_OVERLAP_PX;
  scroller.scrollBy({ top: event.key === "PageUp" ? -page : page, behavior: "smooth" });
}

interface ThreadComposerProps {
  readonly chat: ChatSnapshot;
  readonly thread: ThreadSummary | undefined;
  readonly answer?: ComposerAnswer;
}

function ThreadComposer({ chat, thread, answer }: ThreadComposerProps) {
  const { threadId, state } = chat;
  const running = state.status === "running";
  const [stopping, setStopping] = useState(false);
  useEffect(() => {
    if (!running) setStopping(false);
  }, [running]);
  const prompts = useMemo(() => promptHistory(chat.items), [chat.items]);
  const approvals = state.requests.filter((request) => request.kind === "approval");

  const idleCompaction = useSettings((settings) => settings.settings?.chat.idleCompaction) ?? "off";
  const compactOffer = idleCompactionOffer(state, idleCompaction, useNowPast(state.cacheExpiresAt));

  const send = async (message: OutgoingMessage, followUp: FollowUp, compactFirst: boolean) => {
    declineAll(threadId, approvals);
    useTimelineViews.getState().follow(threadId);
    if (await useChats.getState().send(threadId, message, followUp, compactFirst)) return;
    // Nothing typed is lost to a message that couldn't be sent, unless something new was typed since.
    if (!useDrafts.getState().drafts[threadId]) useDrafts.getState().restore(threadId, { text: message.text, attachments: message.attachments.map((attachment) => ({ ...attachment, previewUrl: null })) });
  };

  return (
    <Composer
      draftKey={threadId}
      agentId={chat.agent}
      cwd={chat.cwd}
      canChangeAgent={false}
      running={running}
      usage={state.usage}
      blocked={state.elsewhere ? "Another app is running this thread; you can send once its turn ends" : null}
      hint={approvals.length > 0 ? "Send a message to decline and redirect the agent" : null}
      prompts={prompts}
      stopping={stopping}
      queueHeld={state.queueHeld}
      followUp={settledFollowUp(approvals.length > 0, state.compacting)}
      answer={answer ?? null}
      compactOffer={compactOffer}
      workspace={<ThreadWorkspace chat={chat} thread={thread} running={running} />}
      onSend={(message, followUp, compactFirst) => void send(message, followUp, compactFirst)}
      onStop={() => (setStopping(true), useChats.getState().interrupt(threadId))}
      onResume={() => useChats.getState().resume(threadId)}
      onSendQueuedNow={() => state.queued[0] && useChats.getState().sendNow(threadId, state.queued[0].id)}
      onEditQueued={() => state.queued.at(-1) && editQueued(threadId, state.queued.at(-1)!)}
    />
  );
}

/**
 * What a message must do to the running turn when that isn't the user's to choose: declining an
 * approval to say something else only makes sense said to the turn that asked, and a compaction
 * reads nothing until it's done.
 */
function settledFollowUp(declining: boolean, compacting: boolean): FollowUp | null {
  if (declining) return "steer";
  return compacting ? "queue" : null;
}

/** A message sent over a pending approval answers it with a no: the agent is being told to do something else. */
function declineAll(threadId: string, approvals: readonly ApprovalRequest[]) {
  for (const approval of approvals) {
    const deny = approval.options.find((option) => option.intent === "deny");
    if (deny) useChats.getState().respond(threadId, approval.id, { kind: "approval", optionId: deny.id });
  }
}

/** Takes a queued message back into the composer, ahead of whatever is already being written. */
function editQueued(threadId: string, message: QueuedMessage) {
  const draft = useDrafts.getState().drafts[threadId];
  useChats.getState().unqueue(threadId, message.id);
  useDrafts.getState().restore(threadId, {
    text: [message.text, draft?.text ?? ""].filter(Boolean).join("\n\n"),
    attachments: [...message.attachments.map((attachment) => ({ ...attachment, previewUrl: null })), ...(draft?.attachments ?? [])],
  });
}

interface AnsweringComposerProps {
  readonly chat: ChatSnapshot;
  readonly thread: ThreadSummary | undefined;
  readonly question: QuestionRequest;
}

/** While the agent asks, the question sits above the composer and the composer answers it. */
function AnsweringComposer({ chat, thread, question }: AnsweringComposerProps) {
  const flow = useQuestionFlow(question, (response) => useChats.getState().respond(chat.threadId, question.id, response));
  const hasOptions = flow.question.options.length > 0;
  const answer: ComposerAnswer = {
    placeholder: hasOptions ? "Type your own answer, or leave this blank to use the selected option" : "Type your answer",
    allowEmpty: flow.chosen.length > 0,
    label: flow.index < flow.count - 1 ? "Next question" : "Submit answer",
    submit: flow.submit,
  };
  return (
    <>
      <QuestionPanel flow={flow} />
      <ThreadComposer chat={chat} thread={thread} answer={answer} />
    </>
  );
}

function ThreadWorkspace({ chat, thread, running }: { readonly chat: ChatSnapshot; readonly thread: ThreadSummary | undefined; readonly running: boolean }) {
  return <FolderRow path={chat.cwd} name={thread?.project?.name ?? chat.cwd} disabled={running} />;
}

/** More queued messages than this fold down to the first few. */
const QUEUE_FOLDS_ABOVE = 3;
const FOLDED_QUEUE = 2;

interface QueuedMessagesProps {
  readonly threadId: string;
  readonly queued: readonly QueuedMessage[];
  readonly running: boolean;
  /** The running turn is a compaction, which a message sent now cuts short. */
  readonly compacting: boolean;
}

/** Messages waiting for the running turn to end, shown as the bubbles they'll become. */
function QueuedMessages({ threadId, queued, running, compacting }: QueuedMessagesProps) {
  const [showAll, setShowAll] = useState(false);
  if (queued.length === 0) return null;
  const folded = queued.length > QUEUE_FOLDS_ABOVE && !showAll;
  return (
    <ul className="flex flex-col items-end gap-1.5">
      {(folded ? queued.slice(0, FOLDED_QUEUE) : queued).map((message, index) => (
        <li key={message.id} className="group/queued flex max-w-[80%] flex-col items-end gap-1">
          <p className="line-clamp-4 rounded-2xl border border-dashed px-4 py-2 text-sm leading-relaxed break-words whitespace-pre-wrap text-muted-foreground">
            {message.text || message.attachments.map((attachment) => attachment.name).join(", ")}
          </p>
          <QueuedActions threadId={threadId} message={message} hint={sendNowHint(sendNowEffect(message, running, compacting), index === 0)} />
        </li>
      ))}
      {folded && (
        <li>
          <UnstyledButton onClick={() => setShowAll(true)} className={QUEUED_ACTION}>
            Show all {queued.length} queued
          </UnstyledButton>
        </li>
      )}
    </ul>
  );
}

const QUEUED_ACTION = "cursor-pointer rounded-sm px-1 text-xs text-faint-foreground outline-none select-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring";

/** What sending a queued message now does to whatever is running. */
function sendNowEffect(message: QueuedMessage, running: boolean, compacting: boolean): string {
  if (!running) return "Start a turn with this message";
  if (compacting) return "Skip the compaction and send this message";
  return isSlashCommand(message) ? "Move this command to the front of the queue" : "Send into the current turn";
}

/** The effect, with the shortcut that brings it about for the first message in line. */
function sendNowHint(effect: string, first: boolean): string {
  return first ? `${effect} (Ctrl+Shift+Enter)` : effect;
}

function QueuedActions({ threadId, message, hint }: { readonly threadId: string; readonly message: QueuedMessage; readonly hint: string }) {
  return (
    <div className="flex items-center gap-1">
      <span className="px-1 text-xs text-faint-foreground select-none">Queued</span>
      <UnstyledButton title={hint} onClick={() => useChats.getState().sendNow(threadId, message.id)} className={QUEUED_ACTION}>
        Send now
      </UnstyledButton>
      <UnstyledButton title="Edit in the composer (Alt+Up for the last one)" onClick={() => editQueued(threadId, message)} className={QUEUED_ACTION}>
        Edit
      </UnstyledButton>
      <UnstyledButton aria-label="Remove queued message" title="Remove" onClick={() => useChats.getState().unqueue(threadId, message.id)} className={QUEUED_ACTION}>
        <X className="size-3.5" />
      </UnstyledButton>
    </div>
  );
}

