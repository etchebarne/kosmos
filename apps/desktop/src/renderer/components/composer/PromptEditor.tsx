import type { SlashCommand } from "@kosmos/contracts";
import type { Token, TokenInputController, TokenInputValue } from "@ui-sdk/core/token-input";
import { TokenInput, TokenInputEditor, TokenInputToken } from "@ui-sdk/react/token-input";
import { type ClipboardEvent, type KeyboardEvent, type RefObject, useEffect, useRef, useState } from "react";
import type { ReferenceKind } from "../../lib/attachment-reference.ts";
import { type DraftAttachment, useDrafts } from "../../stores/drafts-store.ts";
import { InlineAttachment } from "../chat/InlineAttachment.tsx";
import { PROMPT_CODEC, promptText, promptValue } from "./prompt-editor.ts";
import { SlashMenu, type SlashMenuState } from "./SlashMenu.tsx";

interface PromptEditorProps {
  readonly prompt: TokenInputController;
  readonly draftKey: string;
  readonly text: string;
  readonly attachments: readonly DraftAttachment[];
  readonly placeholder: string;
  readonly slashMenu: SlashMenuState;
  readonly commands: readonly SlashCommand[];
  /** The composer, which the command list floats above. */
  readonly anchor: RefObject<HTMLElement | null>;
  /** Runs before the editor's own keys, so a handled key can be kept from it. */
  onKeyDown(event: KeyboardEvent<HTMLDivElement>): void;
  /** True when the paste was taken as attachments, so the editor doesn't paste it as text too. */
  takePaste(data: DataTransfer): boolean;
}

/** The message as it's written: text, with each attachment a chip where it was put. */
export function PromptEditor({ prompt, draftKey, text, attachments, placeholder, slashMenu, commands, anchor, onKeyDown, takePaste }: PromptEditorProps) {
  const [initial] = useState(() => promptValue(text));
  // The draft is the source of truth; this is the last text the editor itself wrote to it.
  const written = useRef(text);
  useEffect(() => {
    if (text === written.current) return;
    written.current = text;
    prompt.setValue(promptValue(text));
  }, [prompt, text]);

  const onValueChange = (value: TokenInputValue) => {
    written.current = promptText(value);
    useDrafts.getState().setText(draftKey, written.current);
  };
  const onPaste = (event: ClipboardEvent<HTMLDivElement>) => {
    if (!takePaste(event.clipboardData)) return;
    // Kept from the editor too, which would otherwise paste a long text a second time.
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    <TokenInput
      controller={prompt}
      defaultValue={initial}
      codec={PROMPT_CODEC}
      tokenDeletion="whole"
      onValueChange={onValueChange}
      renderToken={(token) => <AttachmentToken token={token} attachment={attachments.find((attachment) => attachment.name === token.value)} />}
    >
      <TokenInputEditor
        aria-label="Message"
        placeholder={placeholder}
        onKeyDownCapture={onKeyDown}
        onPasteCapture={onPaste}
        className="max-h-52 min-h-12 w-full overflow-y-auto px-4 pt-3.5 pb-1 text-sm leading-relaxed break-words whitespace-pre-wrap outline-none data-empty:before:pointer-events-none data-empty:before:text-faint-foreground data-empty:before:content-[attr(aria-placeholder)]"
      />
      <SlashMenu menu={slashMenu} commands={commands} anchor={anchor} />
    </TokenInput>
  );
}

function AttachmentToken({ token, attachment }: { readonly token: Token; readonly attachment: DraftAttachment | undefined }) {
  return (
    <TokenInputToken className="mx-px rounded-md data-pending:opacity-60 data-selected:ring-2 data-selected:ring-ring">
      <InlineAttachment kind={token.type as ReferenceKind} name={token.label} previewUrl={attachment?.previewUrl ?? null} size={attachment?.size ?? null} />
    </TokenInputToken>
  );
}
