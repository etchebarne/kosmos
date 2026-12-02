import { z } from "zod";
import { defineEvent } from "./event.ts";
import { defineMethod } from "./method.ts";

/** Which appearance shows: the OS's, or always one. */
export const ColorSchemeSchema = z.enum(["system", "light", "dark"]);
export type ColorScheme = z.infer<typeof ColorSchemeSchema>;

export const HexColorSchema = z.string().regex(/^#[0-9a-f]{6}$/);

/**
 * One appearance's colors. Background and accent derive the whole palette; the rest are null until
 * the user overrides what was derived.
 */
export const ThemeColorsSchema = z.object({
  background: HexColorSchema,
  accent: HexColorSchema,
  surface: HexColorSchema.nullable(),
  text: HexColorSchema.nullable(),
  border: HexColorSchema.nullable(),
});
export type ThemeColors = z.infer<typeof ThemeColorsSchema>;

export const InterfaceFontSchema = z.enum(["outfit", "inter", "geist", "system"]);
export type InterfaceFont = z.infer<typeof InterfaceFontSchema>;

export const CornersSchema = z.enum(["sharp", "soft", "round"]);
export type Corners = z.infer<typeof CornersSchema>;

/** Textured surfaces are bevelled and lit from above; flat ones are plain fills and hairlines. */
export const SurfacesSchema = z.enum(["textured", "flat"]);
export type Surfaces = z.infer<typeof SurfacesSchema>;

export const AppearanceSchema = z.object({
  scheme: ColorSchemeSchema,
  light: ThemeColorsSchema,
  dark: ThemeColorsSchema,
  font: InterfaceFontSchema,
  corners: CornersSchema,
  surfaces: SurfacesSchema,
});
export type Appearance = z.infer<typeof AppearanceSchema>;

/** Usage percentages count what's spent or what's left. */
export const UsageDisplaySchema = z.enum(["used", "remaining"]);
export type UsageDisplay = z.infer<typeof UsageDisplaySchema>;

export const UsageSettingsSchema = z.object({ display: UsageDisplaySchema });

/** Everything the user can set, by section. Each section is an object of single values. */
export const SettingsSchema = z.object({ appearance: AppearanceSchema, usage: UsageSettingsSchema });
export type Settings = z.infer<typeof SettingsSchema>;

export const DEFAULT_SETTINGS: Settings = {
  appearance: {
    scheme: "dark",
    light: { background: "#f9f9fb", accent: "#1c2024", surface: null, text: null, border: null },
    dark: { background: "#050506", accent: "#ededef", surface: null, text: null, border: null },
    font: "outfit",
    corners: "soft",
    surfaces: "textured",
  },
  usage: { display: "used" },
};

/** Any subset of any sections; whatever is left out stays as it is. */
export const SettingsPatchSchema = z
  .object({ appearance: AppearanceSchema.partial(), usage: UsageSettingsSchema.partial() })
  .partial();
export type SettingsPatch = z.infer<typeof SettingsPatchSchema>;

export const settingsGet = defineMethod({
  name: "settings.get",
  params: z.object({}),
  result: SettingsSchema,
});

export const settingsUpdate = defineMethod({
  name: "settings.update",
  params: SettingsPatchSchema,
  result: SettingsSchema,
});

export const settingsChanged = defineEvent({ name: "settings.changed", payload: SettingsSchema });

/** `settings` with whatever `patch` sets laid over it. Unset and undefined values change nothing. */
export function applySettingsPatch(settings: Settings, patch: SettingsPatch): Settings {
  const next: Record<string, object> = { ...settings };
  for (const [section, values] of Object.entries(patch)) {
    const defined = Object.entries(values ?? {}).filter(([, value]) => value !== undefined);
    next[section] = { ...next[section], ...Object.fromEntries(defined) };
  }
  return next as Settings;
}
