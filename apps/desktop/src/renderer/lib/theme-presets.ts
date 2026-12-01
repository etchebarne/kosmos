import { DEFAULT_SETTINGS, type ThemeColors } from "@kosmos/contracts";

export interface ThemePreset {
  readonly id: string;
  readonly label: string;
  readonly light: ThemeColors;
  readonly dark: ThemeColors;
}

const derived = (background: string, accent: string): ThemeColors => ({
  background,
  accent,
  surface: null,
  text: null,
  border: null,
});

/** Starting points: picking one sets both appearances, and any color can be changed after. */
export const THEME_PRESETS: readonly ThemePreset[] = [
  { id: "void", label: "Void", light: DEFAULT_SETTINGS.appearance.light, dark: DEFAULT_SETTINGS.appearance.dark },
  { id: "ocean", label: "Ocean", light: derived("#f3f7fb", "#0d74ce"), dark: derived("#0a111c", "#3b9eff") },
  { id: "dusk", label: "Dusk", light: derived("#f8f6fc", "#6e56cf"), dark: derived("#13111b", "#9b8afb") },
  { id: "forest", label: "Forest", light: derived("#f4f8f5", "#218358"), dark: derived("#0c1310", "#3dd68c") },
  { id: "ember", label: "Ember", light: derived("#fbf6f3", "#d9480f"), dark: derived("#15100d", "#ff7a45") },
  { id: "rose", label: "Rose", light: derived("#fcf5f8", "#c2185b"), dark: derived("#170f13", "#f76b9c") },
  { id: "dune", label: "Dune", light: derived("#faf8f2", "#9a5b00"), dark: derived("#13110d", "#ffc53d") },
  { id: "graphite", label: "Graphite", light: derived("#f5f5f5", "#2a2a2a"), dark: derived("#161616", "#e0e0e0") },
];

export function sameColors(a: ThemeColors, b: ThemeColors): boolean {
  return (
    a.background === b.background &&
    a.accent === b.accent &&
    a.surface === b.surface &&
    a.text === b.text &&
    a.border === b.border
  );
}
