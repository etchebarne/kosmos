import type { FileDiff } from "@kosmos/contracts";

export interface DiffLine {
  readonly sign: "+" | "-" | " ";
  readonly text: string;
}

/** Past this many lines a side, a line-by-line comparison costs more than it tells. */
const MAX_COMPARED_LINES = 600;
const CONTEXT_LINES = 3;

/** A change as lines to show: the agent's patch as it is, or the old and new text compared. */
export function diffLines(diff: FileDiff): DiffLine[] {
  if (diff.patch !== null) return patchLines(diff.patch);
  const before = splitLines(diff.oldText);
  const after = splitLines(diff.newText);
  if (before.length === 0) return after.map((text) => ({ sign: "+", text }));
  if (after.length === 0) return before.map((text) => ({ sign: "-", text }));
  if (before.length > MAX_COMPARED_LINES || after.length > MAX_COMPARED_LINES) return replaced(before, after);
  return withContext(compare(before, after));
}

export function countChanges(lines: readonly DiffLine[]): { added: number; removed: number } {
  return { added: lines.filter((line) => line.sign === "+").length, removed: lines.filter((line) => line.sign === "-").length };
}

function splitLines(text: string | null): string[] {
  return text ? text.replace(/\n$/, "").split("\n") : [];
}

function replaced(before: readonly string[], after: readonly string[]): DiffLine[] {
  return [...before.map((text) => ({ sign: "-" as const, text })), ...after.map((text) => ({ sign: "+" as const, text }))];
}

/** A unified patch's body: file headers dropped, hunk headers kept as breaks. */
function patchLines(patch: string): DiffLine[] {
  return patch
    .replace(/\n$/, "")
    .split("\n")
    .filter((line) => !/^(diff --git|index |--- |\+\+\+ |\*\*\* )/.test(line))
    .map((line) => (line.startsWith("+") ? { sign: "+", text: line.slice(1) } : line.startsWith("-") ? { sign: "-", text: line.slice(1) } : { sign: " ", text: line.startsWith(" ") ? line.slice(1) : line }));
}

/** The longest common subsequence of lines, walked back into a line diff. */
function compare(before: readonly string[], after: readonly string[]): DiffLine[] {
  const width = after.length + 1;
  const lengths = new Uint16Array((before.length + 1) * width);
  for (let i = before.length - 1; i >= 0; i--) {
    for (let j = after.length - 1; j >= 0; j--) {
      lengths[i * width + j] = before[i] === after[j] ? lengths[(i + 1) * width + j + 1]! + 1 : Math.max(lengths[(i + 1) * width + j]!, lengths[i * width + j + 1]!);
    }
  }
  const lines: DiffLine[] = [];
  let i = 0;
  let j = 0;
  while (i < before.length && j < after.length) {
    if (before[i] === after[j]) {
      lines.push({ sign: " ", text: before[i++]! });
      j++;
    } else if (lengths[(i + 1) * width + j]! >= lengths[i * width + j + 1]!) lines.push({ sign: "-", text: before[i++]! });
    else lines.push({ sign: "+", text: after[j++]! });
  }
  while (i < before.length) lines.push({ sign: "-", text: before[i++]! });
  while (j < after.length) lines.push({ sign: "+", text: after[j++]! });
  return lines;
}

/** Only the changed lines and a few around each, so an edit in a long file stays readable. */
function withContext(lines: readonly DiffLine[]): DiffLine[] {
  const near = lines.map((_, index) => lines.slice(Math.max(0, index - CONTEXT_LINES), index + CONTEXT_LINES + 1).some((line) => line.sign !== " "));
  return lines.filter((_, index) => near[index]);
}
