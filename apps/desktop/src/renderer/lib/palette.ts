import type { ThemeColors } from "@kosmos/contracts";
import { hexToOklch, type Oklch, oklchToHex } from "./color-space.ts";

export type ThemeMode = "dark" | "light";

/** CSS custom properties, ready to set on a theme root. */
export type PaletteVariables = Readonly<Record<string, string>>;

/*
 * Lightness (OKLCH) of the neutral steps, after Radix's slate. Surfaces (1 to 8) are offsets from the
 * user's background, so they keep its character; solids (9, 10) and text (11, 12) are fixed so they
 * stay readable whatever the background is.
 */
const DARK = { surfaces: [0, 0.032, 0.072, 0.102, 0.132, 0.167, 0.222, 0.302], solids: [0.56, 0.6], text: [0.78, 0.945] };
const LIGHT = { surfaces: [0.012, 0, -0.025, -0.05, -0.072, -0.095, -0.13, -0.19], solids: [0.6, 0.56], text: [0.5, 0.22] };

/** How strongly each alpha step covers the background, after Radix's slate alpha scale. */
const DARK_ALPHAS = [0, 0.035, 0.075, 0.11, 0.14, 0.18, 0.24, 0.34, 0.43, 0.48, 0.71, 0.93];
const LIGHT_ALPHAS = [0.012, 0.025, 0.055, 0.085, 0.115, 0.15, 0.2, 0.3, 0.46, 0.5, 0.61, 0.88];

/** The palette one appearance derives from its colors: every neutral step, the accent and any overrides. */
export function themePalette(colors: ThemeColors, mode: ThemeMode): PaletteVariables {
  const neutrals = neutralScale(colors.background, mode);
  return {
    ...Object.fromEntries(neutrals.map((hex, index) => [`--neutral-${index + 1}`, hex])),
    ...Object.fromEntries(alphaScale(colors.background, mode).map((color, index) => [`--neutral-a${index + 1}`, color])),
    ...accentVariables(colors.accent),
    ...(colors.text ? { "--neutral-12": colors.text } : {}),
    ...(colors.surface ? { "--card": colors.surface } : {}),
    ...(colors.border ? { "--border": colors.border } : {}),
  };
}

/** Twelve solid steps, with the background itself where the theme paints it (1 dark, 2 light). */
export function neutralScale(background: string, mode: ThemeMode): string[] {
  const base = hexToOklch(background);
  const steps = mode === "dark" ? DARK : LIGHT;
  const surfaces = steps.surfaces.map((offset) => tinted(base, base.l + offset, base.c));
  const solids = steps.solids.map((lightness) => tinted(base, lightness, base.c * 0.8));
  const text = steps.text.map((lightness) => tinted(base, lightness, Math.min(base.c * 0.3, 0.015)));
  const scale = [...surfaces, ...solids, ...text];
  scale[mode === "dark" ? 0 : 1] = background;
  return scale;
}

/** Twelve translucent steps: the theme's text color at rising strength, for fills and borders over anything. */
function alphaScale(background: string, mode: ThemeMode): string[] {
  const base = hexToOklch(background);
  const ink = tinted(base, mode === "dark" ? 1 : 0, Math.min(base.c, 0.03));
  const alphas = mode === "dark" ? DARK_ALPHAS : LIGHT_ALPHAS;
  return alphas.map((alpha) => `${ink}${Math.round(alpha * 255).toString(16).padStart(2, "0")}`);
}

function accentVariables(accent: string): PaletteVariables {
  const color = hexToOklch(accent);
  // Bright accents (white, amber, lime) need dark text to stay legible.
  const contrast = color.l > 0.72 ? oklchToHex({ l: 0.18, c: Math.min(color.c, 0.03), h: color.h }) : "#ffffff";
  return { "--hue-solid": accent, "--hue-contrast": contrast, "--hue-ring": `${accent}80` };
}

function tinted(base: Oklch, lightness: number, chroma: number): string {
  return oklchToHex({ l: lightness, c: chroma, h: base.h });
}

/** The color behind the page and the window buttons' color, for the window's own chrome. */
export function windowColors(colors: ThemeColors, mode: ThemeMode): { background: string; symbols: string } {
  return { background: colors.background, symbols: neutralScale(colors.background, mode)[10]! };
}
