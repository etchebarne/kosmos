import { type Appearance, AppearanceSchema, type ColorScheme, DEFAULT_SETTINGS } from "@kosmos/contracts";
import { useSettings } from "../stores/settings-store.ts";
import { type PaletteVariables, type ThemeMode, themePalette, windowColors } from "./palette.ts";

const REMEMBERED = "kosmos.appearance";
const NO_TRANSITIONS = "*,*::before,*::after{transition:none!important}";
const prefersDark = () => window.matchMedia("(prefers-color-scheme: dark)");

/** The appearance on screen for a scheme: the one asked for, or the OS's under "system". */
export function resolveMode(scheme: ColorScheme): ThemeMode {
  if (scheme !== "system") return scheme;
  return prefersDark().matches ? "dark" : "light";
}

/**
 * Applies the last appearance this window saw, before the first render, then follows the settings
 * store and, under "system", the OS. Without the first step a custom theme would paint the default
 * for a frame at every launch.
 */
export function followAppearance(): void {
  let current = rememberedAppearance();
  applyAppearance(current);
  useSettings.subscribe(({ settings }) => {
    if (!settings || settings.appearance === current) return;
    current = settings.appearance;
    applyAppearance(current);
    remember(current);
  });
  prefersDark().addEventListener("change", () => current.scheme === "system" && applyAppearance(current));
}

let applied: PaletteVariables = {};

function applyAppearance(appearance: Appearance): void {
  const root = document.documentElement;
  const mode = resolveMode(appearance.scheme);
  const colors = appearance[mode];
  const palette = themePalette(colors, mode);
  withoutTransitions(() => {
    for (const name of Object.keys(applied)) if (!(name in palette)) root.style.removeProperty(name);
    for (const [name, value] of Object.entries(palette)) root.style.setProperty(name, value);
    root.dataset["font"] = appearance.font;
    root.dataset["corners"] = appearance.corners;
    root.dataset["surfaces"] = appearance.surfaces;
    root.classList.toggle("dark", mode === "dark");
    root.classList.toggle("light", mode === "light");
  });
  applied = palette;
  window.kosmos.setWindowAppearance({ scheme: appearance.scheme, ...windowColors(colors, mode) });
}

/**
 * A theme switch would otherwise animate every transitioned color at once, and a window that isn't
 * painting (hidden at startup, occluded) can leave those transitions stuck on the old theme.
 */
function withoutTransitions(change: () => void): void {
  const style = document.createElement("style");
  style.textContent = NO_TRANSITIONS;
  document.head.append(style);
  change();
  // Flush every element's style while transitions are off, so removing the rule has nothing to animate.
  void document.documentElement.offsetHeight;
  style.remove();
}

/** Storage can be missing or full; the server's copy is the real one, this only saves a frame. */
function rememberedAppearance(): Appearance {
  try {
    const parsed = AppearanceSchema.safeParse(JSON.parse(localStorage.getItem(REMEMBERED) ?? "null"));
    if (parsed.success) return parsed.data;
  } catch {
    // Fall through to the default.
  }
  return DEFAULT_SETTINGS.appearance;
}

function remember(appearance: Appearance): void {
  try {
    localStorage.setItem(REMEMBERED, JSON.stringify(appearance));
  } catch {
    // Only costs a frame of the default theme at the next launch.
  }
}
