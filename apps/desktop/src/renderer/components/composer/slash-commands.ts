import type { SlashCommand } from "@kosmos/contracts";

/**
 * The command being typed, without its slash: the message opens with one and the caret is still
 * in the word. Null otherwise, and for a path, which has a second slash.
 */
export function slashQuery(text: string, caret: number): string | null {
  const typed = text.slice(0, caret);
  return /^\/[^\s/\\]*$/.test(typed) ? typed.slice(1) : null;
}

/** The commands a query brings up, best first; all of them, as listed, for an empty one. */
export function matchCommands(commands: readonly SlashCommand[], query: string): SlashCommand[] {
  const wanted = query.toLowerCase();
  if (wanted === "") return [...commands];
  const scored = commands.map((command, order) => ({ command, order, score: commandScore(command, wanted) }));
  return scored
    .filter((entry) => entry.score !== null)
    .toSorted((a, b) => a.score! - b.score! || a.order - b.order)
    .map((entry) => entry.command);
}

const IN_DESCRIPTION = 20;

/** Lower is closer; null doesn't match. A name beats a description. */
function commandScore(command: SlashCommand, wanted: string): number | null {
  const inName = textScore(command.name.toLowerCase(), wanted);
  if (inName !== null) return inName;
  const inDescription = textScore(command.description.toLowerCase(), wanted);
  return inDescription === null ? null : IN_DESCRIPTION + inDescription;
}

/** Exact, then a prefix, then the start of a word, then anywhere. */
function textScore(text: string, wanted: string): number | null {
  if (text === wanted) return 0;
  const at = text.indexOf(wanted);
  if (at === -1) return null;
  if (at === 0) return 2;
  return /[\s\-_/:]/.test(text[at - 1]!) ? 4 : 6;
}

/** Where the command's word ends in the message, counting one space after it as its own. */
export function commandWordEnd(text: string): number {
  const end = /^\S*/.exec(text)![0].length;
  return text[end] === " " ? end + 1 : end;
}
