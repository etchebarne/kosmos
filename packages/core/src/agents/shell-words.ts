const SAFE_WORD = /^[\w./:@=+-]+$/;

/** Renders a command the way a user would type it, for display only; never executed. */
export function formatCommand(executable: string, args: readonly string[]): string {
  return [executable, ...args].map(quoteWord).join(" ");
}

function quoteWord(word: string): string {
  return SAFE_WORD.test(word) ? word : `'${word.replaceAll("'", "'\\''")}'`;
}
