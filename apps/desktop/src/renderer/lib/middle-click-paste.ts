import { useEffect } from "react";

/** How long after a middle click its selection paste can still arrive; it lands a few milliseconds later. */
const PASTE_WINDOW_MS = 250;

/**
 * On Linux a middle click pastes the primary selection into whatever has focus. Middle-clicking a tab
 * to close it hands focus to the composer first, which would then take that paste. A middle click
 * that wasn't on a text field isn't asking to paste, so its paste is stopped before anything gets it.
 */
export function useMiddleClickPasteGuard() {
  useEffect(() => {
    let strayClickAt = Number.NEGATIVE_INFINITY;
    const onMouseUp = (event: MouseEvent) => {
      if (event.button === 1 && !isTextField(event.target)) strayClickAt = event.timeStamp;
    };
    const onPaste = (event: ClipboardEvent) => {
      if (event.timeStamp - strayClickAt > PASTE_WINDOW_MS) return;
      event.preventDefault();
      event.stopImmediatePropagation();
    };
    window.addEventListener("mouseup", onMouseUp, true);
    window.addEventListener("paste", onPaste, true);
    return () => {
      window.removeEventListener("mouseup", onMouseUp, true);
      window.removeEventListener("paste", onPaste, true);
    };
  }, []);
}

function isTextField(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest("input, textarea, [contenteditable]:not([contenteditable='false'])") !== null;
}
