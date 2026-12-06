import type { Token, TokenCodec, TokenInputController, TokenInputValue } from "@ui-sdk/core/token-input";
import { fromText, toText } from "@ui-sdk/react/token-input";
import { parseReferences, type Reference, type ReferenceKind, referenceText } from "../../lib/attachment-reference.ts";

/** How the editor counts a token in its offsets: one character. */
const TOKEN_CHARACTER = "￼";

/**
 * Attachments sit in the prompt as tokens, written out as their references, so the draft and the
 * message stay plain text that names each attachment where it was put.
 */
export const PROMPT_CODEC: TokenCodec = {
  format: (token) => referenceText({ kind: token.type as ReferenceKind, name: token.value }),
  parse: (text) => parseReferences(text).map((part) => (typeof part === "string" ? part : referenceToken(part))),
};

export function referenceToken(reference: Reference): Token {
  return { type: reference.kind, value: reference.name, label: reference.name };
}

export function promptValue(text: string): TokenInputValue {
  return fromText(text, PROMPT_CODEC);
}

export function promptText(value: TokenInputValue): string {
  return toText(value, PROMPT_CODEC);
}

export interface CaretContext {
  readonly before: string;
  readonly after: string;
  readonly collapsed: boolean;
}

/** The text either side of the selection, a token counting as one character; null while the editor is unfocused. */
export function caretContext(prompt: TokenInputController): CaretContext | null {
  const range = prompt.editor.selection();
  if (!range) return null;
  const text = offsetText(prompt.getValue());
  return { before: text.slice(0, range.start), after: text.slice(range.end), collapsed: range.start === range.end };
}

/** References put at the caret, or the end while the editor is unfocused, spaced off the words around them. */
export function insertReferences(prompt: TokenInputController, references: readonly Reference[]): void {
  if (references.length === 0) return;
  const caret = caretContext(prompt);
  const before = caret?.before ?? offsetText(prompt.getValue());
  const lead = before === "" || /\s$/.test(before) ? [] : [" "];
  prompt.insert([...lead, ...references.flatMap((reference) => [referenceToken(reference), " "])], { at: caret ? "caret" : "end" });
}

/** Takes the tokens for these attachments out of the prompt. */
export function removeReferences(prompt: TokenInputController, names: readonly string[]): void {
  for (const part of prompt.getValue()) {
    if (typeof part !== "string" && part.id && names.includes(part.value)) prompt.removeToken(part.id);
  }
}

function offsetText(value: TokenInputValue): string {
  return value.map((part) => (typeof part === "string" ? part : TOKEN_CHARACTER)).join("");
}
