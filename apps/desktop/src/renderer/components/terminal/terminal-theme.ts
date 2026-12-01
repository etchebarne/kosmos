import type { ITheme } from "@xterm/xterm";

/** Reads the app's color tokens, so the terminal sits in the same palette as the page around it. */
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
