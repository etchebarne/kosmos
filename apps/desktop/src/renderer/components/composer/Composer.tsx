import { type AgentId, type ChatUsage, type FollowUp, isSlashCommand, type SlashCommand } from "@kosmos/contracts";
import { Button as UnstyledButton } from "@ui-sdk/react/button";
import { FileInput, FileInputTrigger } from "@ui-sdk/react/file-input";
import { Toggle } from "@ui-sdk/react/toggle";
import { TriggerMenuInput } from "@ui-sdk/react/trigger-menu";
import { ArrowUp, CornerDownRight, ListPlus, type LucideIcon, Minimize2, Paperclip, Play, Square, X } from "lucide-react";
import { type ClipboardEvent, type DragEvent, type KeyboardEvent, type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { cn } from "@/lib/class-names";
import { useChatOptions } from "../../stores/chat-options-store.ts";
import type { OutgoingMessage } from "../../stores/chat-store.ts";
import { type DraftAttachment, useDraft, useDrafts } from "../../stores/drafts-store.ts";
import { useSettings } from "../../stores/settings-store.ts";
import { commandsKey, useSlashCommands } from "../../stores/slash-commands-store.ts";
import { formatTokens } from "../chat/chat-presentation.ts";
import { Button, buttonVariants } from "../ui/button.tsx";
import { useAlternateModifier } from "./alternate-modifier.ts";
import { intakeFiles, intakePastedText, LARGE_PASTE_CHARS } from "./attachment-intake.ts";
import { AccessMenu, EffortMenu, ModelMenu } from "./ComposerMenus.tsx";
import { resolveSelection } from "./composer-selection.ts";
import { ContextMeter } from "./ContextMeter.tsx";
import { followUpFor, type PrimaryAction, primaryAction } from "./primary-action.ts";
import { usePromptHistory } from "./prompt-history.ts";
import { SlashMenu, slashMenuTakes, useSlashMenu } from "./SlashMenu.tsx";
import { useTypeToFocus } from "./type-to-focus.ts";
import { usePaneFocused } from "../workspace/pane-focus.ts";

/** An agent's question the composer is answering instead of sending a message. */
export interface ComposerAnswer {
  readonly placeholder: string;
  /** An option is chosen, so nothing needs typing. */
  readonly allowEmpty: boolean;
  /** `Next question`, `Submit answer`. */
  readonly label: string;
  submit(text: string): void;
}

interface ComposerProps {
  /** Which draft this edits: a thread's id, or the new thread's. */
  readonly draftKey: string;
  readonly agentId: AgentId;
  /** The folder the thread works in, whose slash commands are offered; null before one is chosen. */
  readonly cwd: string | null;
  readonly canChangeAgent: boolean;
  readonly running: boolean;
  readonly usage: ChatUsage | null;
  /** Why nothing can be sent yet, shown in place of the prompt hint. */
  readonly blocked?: string | null;
  /** Said in the empty input instead of the usual hint. */
  readonly hint?: string | null;
  /** The user's earlier messages here, oldest first, to step back through. */
  readonly prompts?: readonly string[];
  /** A stop was asked for and hasn't landed yet. */
  readonly stopping?: boolean;
  readonly queueHeld?: boolean;
  /** What a message must do to the running turn, when that isn't the user's to choose. */
  readonly followUp?: FollowUp | null;
  readonly answer?: ComposerAnswer | null;
  /** Tokens of history worth compacting before the next message, when the thread has sat idle past its cache. */
  readonly compactOffer?: number | null;
  /** The row under the input: where the thread works. */
  readonly workspace: ReactNode;
  /** `followUp` only matters to a turn already running; `compactFirst` only to an idle thread. */
  onSend(message: OutgoingMessage, followUp: FollowUp, compactFirst: boolean): void;
  onStop(): void;
  onResume?(): void;
  /** Ctrl+Shift+Enter: the first queued message shouldn't wait. */
  onSendQueuedNow?(): void;
  /** Alt+Up at the very start: bring the last queued message back to edit. */
  onEditQueued?(): void;
}

const NO_PROMPTS: readonly string[] = [];
const NO_COMMANDS: readonly SlashCommand[] = [];
const NO_FILES: File[] = [];

const ACTIONS: Readonly<Record<PrimaryAction, { readonly label: string; readonly icon: LucideIcon; readonly variant: "default" | "secondary" }>> = {
  send: { label: "Send", icon: ArrowUp, variant: "default" },
  steer: { label: "Steer message", icon: CornerDownRight, variant: "default" },
  queue: { label: "Queue message", icon: ListPlus, variant: "default" },
  stop: { label: "Stop", icon: Square, variant: "secondary" },
  resume: { label: "Resume queued messages", icon: Play, variant: "default" },
  answer: { label: "Answer", icon: ArrowUp, variant: "default" },
};

/** Where a message is written: the text, what's attached, and what the turn will run with. */
export function Composer(props: ComposerProps) {
  const { draftKey, agentId, cwd, canChangeAgent, running, usage, blocked = null, hint = null, prompts = NO_PROMPTS, stopping = false, queueHeld = false, answer = null, compactOffer = null, workspace } = props;
  const draft = useDraft(draftKey);
  const chat = useSettings((state) => state.settings?.chat);
  const options = useChatOptions((state) => state.options[agentId]);
  const input = useRef<HTMLTextAreaElement>(null);
  const form = useRef<HTMLFormElement>(null);
  const [dragging, setDragging] = useState(false);
  /** The user turned the offered compaction down for this message. */
  const [keepHistory, setKeepHistory] = useState(false);
  const alternate = useAlternateModifier();
  const offered = useSlashCommands((state) => (cwd === null ? undefined : state.commands[commandsKey(agentId, cwd)])) ?? NO_COMMANDS;
  useEffect(() => useChatOptions.getState().load(agentId), [agentId]);
  useEffect(() => void (cwd !== null && useSlashCommands.getState().load(agentId, cwd)), [agentId, cwd]);
  const focused = usePaneFocused();
  // Whatever thread is opened, or whichever pane is turned to, typing goes to it.
  useEffect(() => void (focused && input.current?.focus()), [draftKey, focused]);

  const setText = (text: string) => useDrafts.getState().setText(draftKey, text);
  const attach = useCallback((attachments: Promise<DraftAttachment[]>) => void attachments.then((added) => useDrafts.getState().attach(draftKey, added)), [draftKey]);
  const takeClipboard = useCallback(
    (data: DataTransfer): boolean => {
      const files = [...data.files];
      const text = data.getData("text/plain");
      if (files.length > 0) attach(intakeFiles(files));
      else if (text.length >= LARGE_PASTE_CHARS) attach(intakePastedText(text));
      else return false;
      return true;
    },
    [attach],
  );
  const pasteUnfocused = useCallback(
    (data: DataTransfer) => {
      if (takeClipboard(data)) return;
      const draftText = useDrafts.getState().drafts[draftKey]?.text ?? "";
      useDrafts.getState().setText(draftKey, draftText + data.getData("text/plain"));
    },
    [draftKey, takeClipboard],
  );
  useTypeToFocus(input, pasteUnfocused, focused);
  // A compaction takes the whole thread and nothing else, so it isn't offered to a message with files on it.
  const commands = useMemo(() => (draft.attachments.length > 0 ? offered.filter((command) => command.name !== "compact") : offered), [offered, draft.attachments.length]);
  const slashMenu = useSlashMenu();
  const recallPrompt = usePromptHistory({ prompts, text: draft.text, enabled: draft.attachments.length === 0 && answer === null, setText });
  if (!chat) return null;

  const { selection, model } = resolveSelection(chat, agentId, options);
  const text = draft.text.trim();
  const hasContent = text !== "" || draft.attachments.length > 0;
  // A command is a turn of its own, so it waits for the running one whatever a message would do.
  const settled = props.followUp ?? (isSlashCommand({ text, attachments: draft.attachments }) ? "queue" : null);
  const followUp = settled ?? followUpFor(chat.followUp, alternate);
  const action = primaryAction({ answering: answer !== null, running, hasContent, queueHeld, followUp });
  const compactFirst = action === "send" && compactOffer !== null && !keepHistory;
  const enabled = isEnabled(action, { blocked: blocked !== null, hasContent, stopping, answerable: answer?.allowEmpty === true || text !== "" });

  const act = () => {
    if (!enabled) return;
    if (action === "stop") return props.onStop();
    if (action === "resume") return props.onResume?.();
    if (action === "answer") answer?.submit(text);
    else props.onSend({ text, attachments: draft.attachments.map(({ name, mediaType, path }) => ({ name, mediaType, path })), selection }, followUp, compactFirst);
    useDrafts.getState().clear(draftKey);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (slashMenuTakes(slashMenu, commands, event)) return;
    if (event.key === "ArrowUp" && event.altKey && event.currentTarget.selectionEnd === 0) return props.onEditQueued?.();
    if (recallPrompt(event)) return;
    if (event.key !== "Enter" || event.nativeEvent.isComposing || event.repeat) return;
    const mod = event.ctrlKey || event.metaKey;
    if (event.shiftKey && !mod) return;
    event.preventDefault();
    if (event.shiftKey) return props.onSendQueuedNow?.();
    if (event.altKey) return insertNewline(event.currentTarget, setText);
    // Enter never stops a turn; that takes the button.
    if (action !== "stop") act();
  };
  const onPaste = (event: ClipboardEvent<HTMLTextAreaElement>) => {
    if (takeClipboard(event.clipboardData)) event.preventDefault();
  };
  const onDrop = (event: DragEvent<HTMLFormElement>) => {
    event.preventDefault();
    setDragging(false);
    attach(intakeFiles([...event.dataTransfer.files]));
  };
  const onDragLeave = (event: DragEvent<HTMLFormElement>) => {
    if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDragging(false);
  };
  const { label, icon: Icon, variant } = ACTIONS[action];
  const title = action === "answer" ? (answer?.label ?? label) : stopping ? "Stopping" : compactFirst ? "Compact and send" : label;
  const choosesFollowUp = (action === "steer" || action === "queue") && !settled;
  const tooltip = choosesFollowUp ? followUpTooltip(chat.followUp) : title;

  return (
    <div className="flex flex-col gap-1.5">
      <form
        ref={form}
        onSubmit={(event) => {
          event.preventDefault();
          act();
        }}
        onDragOver={(event) => {
          event.preventDefault();
          setDragging(true);
        }}
        onDragLeave={onDragLeave}
        onDrop={onDrop}
        className={cn("relative flex flex-col rounded-2xl depth-surface focus-within:ring-2 focus-within:ring-ring/40", dragging && "ring-2 ring-ring")}
      >
        {draft.attachments.length > 0 && <AttachmentTray attachments={draft.attachments} onRemove={(path) => useDrafts.getState().detach(draftKey, path)} />}
        <SlashMenu menu={slashMenu} commands={commands} anchor={form}>
          <TriggerMenuInput
            ref={input}
            value={draft.text}
            onChange={(event) => setText(event.target.value)}
            onKeyDown={onKeyDown}
            onPaste={onPaste}
            rows={1}
            placeholder={blocked ?? answer?.placeholder ?? hint ?? (!running ? "Ask for anything" : followUp === "steer" ? "Steer the agent" : "Queue a message")}
            aria-label="Message"
            className="max-h-52 min-h-12 w-full resize-none bg-transparent px-4 pt-3.5 pb-1 text-sm leading-relaxed outline-none [field-sizing:content] placeholder:text-faint-foreground"
          />
        </SlashMenu>
        {/* In a narrow pane the menus give way, their labels truncating, and the send button stays. */}
        <div className="flex min-w-0 items-center gap-0.5 p-2">
          {/* Always empty: each pick hands its files to the draft, which holds them from then on. */}
          <FileInput multiple value={NO_FILES} onValueChange={(files) => attach(intakeFiles(files))}>
            <FileInputTrigger aria-label="Attach files" title="Attach files" className={cn(buttonVariants({ variant: "ghost", size: "icon-sm" }), "text-muted-foreground")}>
              <Paperclip />
            </FileInputTrigger>
          </FileInput>
          <ModelMenu agentId={agentId} canChangeAgent={canChangeAgent} options={options} model={model} />
          <EffortMenu agentId={agentId} model={model} effort={selection.effort} />
          <AccessMenu access={selection.access} offered={options?.accessModes ?? [selection.access]} />
          <span className="ml-auto flex shrink-0 items-center gap-2 pl-2">
            {compactOffer !== null && action === "send" && <CompactFirstToggle tokens={compactOffer} keep={keepHistory} onToggle={() => setKeepHistory(!keepHistory)} />}
            <ContextMeter usage={usage} />
            <Button type="submit" variant={variant} size="icon-sm" aria-label={title} title={tooltip} aria-disabled={!enabled} className="rounded-full">
              <Icon className={cn(action === "stop" && "size-3 fill-current", action === "resume" && "fill-current")} />
            </Button>
          </span>
        </div>
      </form>
      <div className="flex min-h-7 min-w-0 items-center gap-0.5 px-2">{workspace}</div>
    </div>
  );
}

interface ActionConditions {
  readonly blocked: boolean;
  readonly hasContent: boolean;
  readonly stopping: boolean;
  readonly answerable: boolean;
}

function isEnabled(action: PrimaryAction, { blocked, hasContent, stopping, answerable }: ActionConditions): boolean {
  if (action === "stop") return !stopping;
  if (action === "answer") return answerable;
  return action === "resume" || (!blocked && hasContent);
}

interface CompactFirstToggleProps {
  readonly tokens: number;
  readonly keep: boolean;
  onToggle(): void;
}

/** Offered on coming back to a long thread: its cache is gone, so sending it whole pays for all of it again. */
function CompactFirstToggle({ tokens, keep, onToggle }: CompactFirstToggleProps) {
  const size = formatTokens(tokens);
  const title = keep
    ? `Sending with the full ${size} tokens of history, which are no longer cached. Click to compact first.`
    : `This thread's cache has expired. Summarize ${size} tokens of history, then send. Click to keep the full history.`;
  return (
    <Toggle pressed={!keep} onPressedChange={onToggle} title={title} className={cn(buttonVariants({ variant: keep ? "ghost" : "secondary", size: "sm" }), "px-2 text-muted-foreground")}>
      <Minimize2 className="size-3.5" />
      {keep ? "Keep history" : `Compact ${size}`}
    </Toggle>
  );
}

/** Says both follow-ups and how to get each, whichever the button does right now. */
function followUpTooltip(usual: FollowUp): string {
  return usual === "steer" ? "Click to steer, Ctrl-click or Ctrl+Enter to queue" : "Click to queue, Ctrl-click or Ctrl+Enter to steer";
}

function insertNewline(input: HTMLTextAreaElement, setText: (text: string) => void) {
  input.setRangeText("\n", input.selectionStart, input.selectionEnd, "end");
  setText(input.value);
}

function AttachmentTray({ attachments, onRemove }: { readonly attachments: readonly DraftAttachment[]; onRemove(path: string): void }) {
  return (
    <ul className="flex flex-wrap gap-2 px-3 pt-3">
      {attachments.map((attachment) => (
        <li key={attachment.path} title={attachment.path} className={cn("group/attachment relative flex h-12 items-center overflow-hidden rounded-lg border text-xs text-muted-foreground", !attachment.previewUrl && "max-w-56 px-3")}>
          {attachment.previewUrl ? <img src={attachment.previewUrl} alt={attachment.name} className="size-12 object-cover" /> : <span className="truncate">{attachment.name}</span>}
          <UnstyledButton
            aria-label={`Remove ${attachment.name}`}
            onClick={() => onRemove(attachment.path)}
            className="absolute top-0.5 right-0.5 flex size-4 cursor-pointer items-center justify-center rounded-full bg-foreground text-background opacity-0 outline-none group-hover/attachment:opacity-100 focus-visible:opacity-100"
          >
            <X className="size-3" />
          </UnstyledButton>
        </li>
      ))}
    </ul>
  );
}
