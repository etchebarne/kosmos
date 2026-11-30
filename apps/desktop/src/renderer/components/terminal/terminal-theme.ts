import type { ITheme, Terminal } from "@xterm/xterm";

/** Reads the app's color tokens so the terminal follows light and dark mode. */
export function terminalTheme(): ITheme {
  const style = getComputedStyle(document.documentElement);
  const token = (name: string) => style.getPropertyValue(name).trim();
  return {
    background: token("--muted"),
    foreground: token("--foreground"),
    cursor: token("--foreground"),
    selectionBackground: `${token("--primary")}55`,
  };
}

/** The theme flips by toggling `.dark` on <html>; repaint whenever it does. Returns the unsubscribe. */
export function followAppTheme(terminal: Terminal): () => void {
  const observer = new MutationObserver(() => {
    terminal.options.theme = terminalTheme();
  });
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });
  return () => observer.disconnect();
}
