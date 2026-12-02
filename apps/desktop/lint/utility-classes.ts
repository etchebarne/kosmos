/** The whitespace-separated words of a string, each a candidate utility class. */
export function candidateClasses(text: string): string[] {
  return text.split(/\s+/).filter(Boolean);
}

/** The utility a class applies, without its variants (`hover:`, `data-[x]:`), `!` or negative sign. */
export function utilityOf(className: string): string {
  const unprefixed = className.slice(lastVariantColon(className) + 1);
  return unprefixed.replace(/^!|!$/g, "").replace(/^-/, "");
}

/** Where the variants end: the last colon outside brackets and parentheses, or -1 without variants. */
function lastVariantColon(className: string): number {
  let depth = 0;
  let last = -1;
  for (let index = 0; index < className.length; index++) {
    const char = className[index];
    if (char === "[" || char === "(") depth++;
    else if (char === "]" || char === ")") depth--;
    else if (char === ":" && depth === 0) last = index;
  }
  return last;
}
