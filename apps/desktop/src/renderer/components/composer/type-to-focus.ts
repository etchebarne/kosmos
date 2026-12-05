import { type RefObject, useEffect } from "react";

/**
 * Typing with nothing focused goes to the composer: the first key focuses it, and the browser then
 * types the character there. A paste with no target is handed over the same way. Only the composer
 * in the pane with focus takes them, so several open side by side never compete.
 */
export function useTypeToFocus(input: RefObject<HTMLTextAreaElement | null>, onPaste: (data: DataTransfer) => void, enabled: boolean) {
  useEffect(() => {
    if (!enabled) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key.length !== 1 || event.ctrlKey || event.metaKey || event.altKey || event.key === " ") return;
      if (!isFree(event.target)) return;
      input.current?.focus();
    };
    const onWindowPaste = (event: ClipboardEvent) => {
      if (!event.clipboardData || !isFree(event.target)) return;
      event.preventDefault();
      input.current?.focus();
      onPaste(event.clipboardData);
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("paste", onWindowPaste);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("paste", onWindowPaste);
    };
  }, [input, onPaste, enabled]);
}

/** Nothing is taking the keys: no field, no control, and no menu or dialog in front. */
function isFree(target: EventTarget | null): boolean {
  if (target instanceof HTMLElement && (target.isContentEditable || target.closest("input, textarea, select, button, a, [role='button']"))) return false;
  return document.querySelector("[role='dialog'], [role='menu'], [role='listbox']") === null;
}
