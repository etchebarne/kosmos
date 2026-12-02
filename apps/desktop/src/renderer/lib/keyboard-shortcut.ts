/**
 * Ctrl+key, or Cmd+key on macOS, the way desktop apps bind their commands. Captured before the
 * page sees the key, so a focused field doesn't swallow it. Returns the unsubscribe.
 */
export function onShortcut(key: string, run: () => void): () => void {
  const listener = (event: KeyboardEvent) => {
    if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || event.key.toLowerCase() !== key) return;
    event.preventDefault();
    run();
  };
  window.addEventListener("keydown", listener, { capture: true });
  return () => window.removeEventListener("keydown", listener, { capture: true });
}
