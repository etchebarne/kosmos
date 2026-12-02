/*
 * What the design system forbids in component code, one check per lint rule. Each check looks at a
 * single class (or a word of an inline style) and returns why it's off the system, or null.
 */

export type Check = (word: string, utility: string, context: CheckContext) => string | null;

export interface CheckContext {
  /** The semantic color names that exist as utilities (`foreground`, `muted-foreground`, …). */
  readonly colorTokens: ReadonlySet<string>;
}

const COLOR_UTILITY =
  "(?:bg|text|border(?:-[xytrblse])?|outline|ring|ring-offset|fill|stroke|from|via|to|shadow|inset-shadow|drop-shadow|divide|decoration|caret|accent|placeholder)";

const DEFAULT_HUE =
  "(?:slate|gray|zinc|neutral|stone|mauve|olive|mist|taupe|red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose)";

const DEFAULT_PALETTE = new RegExp(`^${COLOR_UTILITY}-(?:black|white|${DEFAULT_HUE}-\\d{2,3})(?:/.+)?$`);

const COLOR_FUNCTION = /\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color-mix)\(/;
const HEX_COLOR = /(?:^|[^\w&])#(?:[0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})\b/i;
// Primitive steps (`--neutral-3`, `--danger-a9`, `--black-a4`) belong to styles/, never to components.
const PRIMITIVE_VAR = /var\(--(?:neutral|success|warning|danger|black|white)-a?\d+\)/;
const NAMED_ARBITRARY_COLOR = /-\[(?:white|black)\]/;

export const noDefaultPalette: Check = (_word, utility) =>
  DEFAULT_PALETTE.test(utility)
    ? `"${utility}" is from Tailwind's default palette, which the theme doesn't follow; use a semantic token (text-foreground, bg-destructive, …).`
    : null;

export const noRawColor: Check = (word) =>
  COLOR_FUNCTION.test(word) || HEX_COLOR.test(word) || PRIMITIVE_VAR.test(word) || NAMED_ARBITRARY_COLOR.test(word)
    ? `"${word}" builds a color by hand; use a semantic token, or derive it in styles/ and expose a utility.`
    : null;

export const noArbitraryFontSize: Check = (_word, utility) =>
  /^text-\[(?:length:|[\d.])/.test(utility)
    ? `"${utility}" is off the type scale; use a text-* size from index.css (add one there if it's missing).`
    : null;

export const noArbitraryRadius: Check = (_word, utility) =>
  /^rounded(?:-[a-z]{1,2})?-\[/.test(utility)
    ? `"${utility}" ignores the user's corner setting; use a rounded-* step, which follows --radius.`
    : null;

export const noArbitraryShadow: Check = (_word, utility) =>
  /^(?:inset-shadow|drop-shadow|shadow)-\[/.test(utility)
    ? `"${utility}" bypasses depth; use a depth-* utility or a shadow-* token from index.css.`
    : null;

export const noFadedText: Check = (_word, utility, { colorTokens }) => {
  const match = /^text-([a-z][a-z0-9-]*)\/\S+$/.exec(utility);
  return match?.[1] !== undefined && colorTokens.has(match[1])
    ? `"${utility}" fades a text color ad hoc; use the text token for that emphasis (text-muted-foreground, text-faint-foreground).`
    : null;
};

export const noArbitraryOpacity: Check = (_word, utility) =>
  /\/\[[\d.]+%?\]$/.test(utility) ? `"${utility}" uses an off-scale opacity; use a token or a /5-step modifier.` : null;

const SPACING_UTILITY =
  /^(p[xytrblse]?|m[xytrblse]?|gap(?:-[xy])?|space-[xy]|w|h|size|min-w|min-h|max-w|max-h|inset(?:-[xy])?|top|right|bottom|left|start|end|translate-[xy]|basis|scroll-[mp][xytrblse]?)-\[(\d+)px\]$/;

export const noArbitrarySpacing: Check = (_word, utility) => {
  const match = SPACING_UTILITY.exec(utility);
  if (!match) return null;
  const [, name, pixels] = match;
  return `"${utility}" is on the spacing scale already; write ${name}-${Number(pixels) / 4}.`;
};

/** Every check, keyed by its rule name. */
export const DESIGN_SYSTEM_CHECKS: Readonly<Record<string, Check>> = {
  "no-default-palette": noDefaultPalette,
  "no-raw-color": noRawColor,
  "no-arbitrary-font-size": noArbitraryFontSize,
  "no-arbitrary-radius": noArbitraryRadius,
  "no-arbitrary-shadow": noArbitraryShadow,
  "no-faded-text": noFadedText,
  "no-arbitrary-opacity": noArbitraryOpacity,
  "no-arbitrary-spacing": noArbitrarySpacing,
};

/** The color names `@theme` turns into utilities, read from its `--color-*` declarations. */
export function colorTokensIn(themeCss: string): Set<string> {
  return new Set([...themeCss.matchAll(/--color-([a-z0-9-]+)\s*:/g)].map((match) => match[1] as string));
}
