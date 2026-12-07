import { type ApprovalRequest, type ChatSnapshot, type FollowUp, type QuestionRequest, type QueuedMessage } from "@kosmos/contracts";
import { Button as UnstyledButton } from "@ui-sdk/react/button";
import { X } from "lucide-react";
import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { type OutgoingMessage, useChats } from "../../stores/chat-store.ts";
import { draftOf, useDrafts } from "../../stores/drafts-store.ts";
import { useSettings } from "../../stores/settings-store.ts";
import { useTimelineViews } from "../../stores/timeline-view-store.ts";
import { Composer, type ComposerAnswer } from "../composer/Composer.tsx";
import { idleCompactionOffer, useNowPast } from "../composer/idle-compaction.ts";
import { Spinner } from "../ui/spinner.tsx";
import { Centered, COLUMN } from "./chat-layout.tsx";
import { Conversation } from "./Conversation.tsx";
import { QuestionPanel, useQuestionFlow } from "./Requests.tsx";
import { promptHistory } from "./timeline.ts";

/** One thread's conversation and the composer that continues it. */
export function ThreadView({ threadId }: { readonly threadId: string }) {
  const chat = useChats((state) => state.chats[threadId]);
  const error = useChats((state) => state.errors[threadId]);
  const scroller = useRef<HTMLElement>(null);
  useEffect(() => useChats.getState().open(threadId), [threadId]);
  if (!chat) return <Centered>{error ? <p className="max-w-md text-center text-sm text-destructive-foreground">{error}</p> : <Spinner label="Opening thread" />}</Centered>;
  const question = chat.state.requests.find((request) => request.kind === "question");
  return (
    <div className="flex min-h-0 flex-1 flex-col" onKeyDown={(event) => pageConversation(event, scroller.current)}>
      <Conversation threadId={threadId} items={chat.items} state={chat.state} cwd={chat.cwd} scroller={scroller} onRespond={(requestId, response) => useChats.getState().respond(threadId, requestId, response)} />
      {/* Pulled up over the conversation's end, so it scrolls away behind the composer's middle, not its rounded top. */}
      <div className={`${COLUMN} relative z-10 -mt-11 flex shrink-0 flex-col pb-3`}>
        {(error || chat.state.queued.length > 0) && (
          <div className="flex flex-col gap-2 bg-background pb-2">
            {error && <p className="text-sm text-destructive-foreground">{error}</p>}
            <QueuedMessages threadId={threadId} queued={chat.state.queued} />
          </div>
        )}
        {question ? <AnsweringComposer key={question.id} chat={chat} question={question} /> : <ThreadComposer chat={chat} />}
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
  readonly answer?: ComposerAnswer;
}

function ThreadComposer({ chat, answer }: ThreadComposerProps) {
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
    if (!useDrafts.getState().drafts[threadId]) useDrafts.getState().restore(threadId, draftOf(message));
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
  const queued = draftOf(message);
  useDrafts.getState().restore(threadId, {
    text: [queued.text, draft?.text ?? ""].filter(Boolean).join("\n\n"),
    attachments: [...queued.attachments, ...(draft?.attachments ?? [])],
  });
}

interface AnsweringComposerProps {
  readonly chat: ChatSnapshot;
  readonly question: QuestionRequest;
}

/** While the agent asks, the question sits above the composer and the composer answers it. */
function AnsweringComposer({ chat, question }: AnsweringComposerProps) {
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
      <ThreadComposer chat={chat} answer={answer} />
    </>
  );
}

/** More queued messages than this fold down to the first few. */
const QUEUE_FOLDS_ABOVE = 3;
const FOLDED_QUEUE = 2;

interface QueuedMessagesProps {
  readonly threadId: string;
  readonly queued: readonly QueuedMessage[];
}

/** Messages waiting for the running turn to end, shown as the bubbles they'll become. */
function QueuedMessages({ threadId, queued }: QueuedMessagesProps) {
  const [showAll, setShowAll] = useState(false);
  if (queued.length === 0) return null;
  const folded = queued.length > QUEUE_FOLDS_ABOVE && !showAll;
  return (
    <ul className="flex flex-col items-end gap-1.5">
      {(folded ? queued.slice(0, FOLDED_QUEUE) : queued).map((message) => (
        <li key={message.id} className="group/queued flex max-w-[80%] flex-col items-end gap-1">
          <p className="line-clamp-4 rounded-2xl border border-dashed px-4 py-2 text-sm leading-relaxed break-words whitespace-pre-wrap text-muted-foreground">
            {message.text || message.attachments.map((attachment) => attachment.name).join(", ")}
          </p>
          <QueuedActions threadId={threadId} message={message} />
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

function QueuedActions({ threadId, message }: { readonly threadId: string; readonly message: QueuedMessage }) {
  return (
    <div className="flex items-center gap-1">
      <span className="px-1 text-xs text-faint-foreground select-none">Queued</span>
      <UnstyledButton onClick={() => useChats.getState().sendNow(threadId, message.id)} className={QUEUED_ACTION}>
        Send now
      </UnstyledButton>
      <UnstyledButton onClick={() => editQueued(threadId, message)} className={QUEUED_ACTION}>
        Edit
      </UnstyledButton>
      <UnstyledButton aria-label="Remove queued message" onClick={() => useChats.getState().unqueue(threadId, message.id)} className={QUEUED_ACTION}>
        <X className="size-3.5" />
      </UnstyledButton>
    </div>
  );
}

