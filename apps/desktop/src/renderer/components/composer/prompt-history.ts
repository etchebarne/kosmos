import { type KeyboardEvent, useRef } from "react";
import type { CaretContext } from "./prompt-editor.ts";

interface PromptHistoryOptions {
  /** The user's earlier messages, oldest first. */
  readonly prompts: readonly string[];
  readonly text: string;
  /** False while the draft holds more than text, which recalling a prompt would silently drop. */
  readonly enabled: boolean;
  setText(text: string): void;
  /** Where the caret is in the message; null while it isn't there. */
  caret(): CaretContext | null;
}

/**
 * Up and Down step through what the user already sent, the way a shell does. Only from an empty
 * composer or an untouched recalled prompt, and only when the caret has no line left to move to.
 */
export function usePromptHistory({ prompts, text, enabled, setText, caret }: PromptHistoryOptions): (event: KeyboardEvent) => boolean {
  const recalled = useRef<{ readonly index: number; readonly text: string } | null>(null);
  return (event) => {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return false;
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || !enabled) return false;
    const current = recalled.current?.text === text ? recalled.current : null;
    if (text !== "" && !current) return false;
    const up = event.key === "ArrowUp";
    if (!caretOnEdgeLine(caret(), up)) return false;
    const index = (current?.index ?? prompts.length) + (up ? -1 : 1);
    if (index < 0 || (!current && !up)) return false;
    event.preventDefault();
    const prompt = prompts[index] ?? "";
    recalled.current = index < prompts.length ? { index, text: prompt } : null;
    setText(prompt);
    return true;
  };
}

function caretOnEdgeLine(caret: CaretContext | null, first: boolean): boolean {
  if (!caret?.collapsed) return false;
  return !(first ? caret.before : caret.after).includes("\n");
}
