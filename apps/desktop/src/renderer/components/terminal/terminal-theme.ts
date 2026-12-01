import type { ITheme, Terminal } from "@xterm/xterm";
import { cssColorToHex } from "../../lib/css-color.ts";

/** Reads the app's color tokens, so the terminal sits in the same palette as the page around it. */
export function terminalTheme(): ITheme {
  const style = getComputedStyle(document.documentElement);
  const token = (name: string) => cssColorToHex(style.getPropertyValue(name));
  return {
    background: token("--muted"),
    foreground: token("--foreground"),
    cursor: token("--foreground"),
    selectionBackground: `${token("--primary")}55`,
  };
}

/** Themes switch by changing attributes on <html>; repaint whenever they do. Returns the unsubscribe. */
export function followAppTheme(terminal: Terminal): () => void {
  const observer = new MutationObserver(() => {
    terminal.options.theme = terminalTheme();
  });
  observer.observe(document.documentElement, { attributes: true });
  return () => observer.disconnect();
}
