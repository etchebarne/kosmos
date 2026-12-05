import type { Appearance, ColorScheme, Corners, InterfaceFont, Surfaces, ThemeColors } from "@kosmos/contracts";
import { Collapsible, CollapsiblePanel, CollapsibleTrigger } from "@ui-sdk/react/collapsible";
import { ChevronDown, Monitor, Moon, Sun } from "lucide-react";
import { useState } from "react";
import { cn } from "@/lib/class-names";
import { resolveMode } from "../../lib/appearance.ts";
import { neutralScale, type ThemeMode, themePalette } from "../../lib/palette.ts";
import { sameColors, THEME_PRESETS, type ThemePreset } from "../../lib/theme-presets.ts";
import { useSettings } from "../../stores/settings-store.ts";
import { Choice, ChoiceGroup, SegmentedChoice, SegmentedChoices } from "./ChoiceGroup.tsx";
import { ColorField } from "./ColorField.tsx";
import { Field } from "./Field.tsx";

const SCHEMES: readonly { readonly id: ColorScheme; readonly label: string; readonly icon: typeof Sun }[] = [
  { id: "system", label: "System", icon: Monitor },
  { id: "light", label: "Light", icon: Sun },
  { id: "dark", label: "Dark", icon: Moon },
];

const MODES: readonly { readonly id: ThemeMode; readonly label: string }[] = [
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
];

const FONTS: readonly { readonly id: InterfaceFont; readonly label: string; readonly family: string }[] = [
  { id: "outfit", label: "Outfit", family: '"Outfit Variable"' },
  { id: "inter", label: "Inter", family: '"Inter Variable"' },
  { id: "geist", label: "Geist", family: '"Geist Variable"' },
  { id: "system", label: "System", family: "system-ui" },
];

const CORNERS: readonly { readonly id: Corners; readonly label: string }[] = [
  { id: "sharp", label: "Sharp" },
  { id: "soft", label: "Soft" },
  { id: "round", label: "Round" },
];

const SURFACES: readonly { readonly id: Surfaces; readonly label: string }[] = [
  { id: "textured", label: "Textured" },
  { id: "flat", label: "Flat" },
];

const CUSTOM = "custom";

export function AppearanceSettings() {
  const appearance = useSettings((state) => state.settings?.appearance);
  const update = useSettings((state) => state.update);
  if (!appearance) return null;
  const change = (next: Partial<Appearance>) => update({ appearance: next });
  const preset = THEME_PRESETS.find((theme) => sameColors(theme.light, appearance.light) && sameColors(theme.dark, appearance.dark));

  return (
    <div className="flex flex-col gap-9">
      <Field label="Mode">
        <SegmentedChoices label="Mode" value={appearance.scheme} onChange={(scheme) => change({ scheme })}>
          {SCHEMES.map(({ id, label, icon: Icon }) => (
            <SegmentedChoice key={id} value={id} className="gap-2">
              <Icon className="size-4" />
              {label}
            </SegmentedChoice>
          ))}
        </SegmentedChoices>
      </Field>

      <Field label="Theme">
        <ChoiceGroup
          label="Theme"
          value={preset?.id ?? CUSTOM}
          onChange={(id) => {
            const picked = THEME_PRESETS.find((theme) => theme.id === id);
            if (picked) change({ light: picked.light, dark: picked.dark });
          }}
          className="grid grid-cols-[repeat(auto-fill,minmax(10rem,1fr))] gap-3"
        >
          {THEME_PRESETS.map((theme) => (
            <Choice
              key={theme.id}
              value={theme.id}
              className="group flex flex-col gap-2 rounded-xl border-2 border-transparent p-1 text-left transition-colors data-checked:border-primary"
            >
              <PresetPreview preset={theme} />
              <span className="px-1 pb-0.5 text-sm font-medium text-muted-foreground group-data-checked:text-foreground">
                {theme.label}
              </span>
            </Choice>
          ))}
        </ChoiceGroup>
      </Field>

      {/* Keyed by the mode, so switching it brings the editor to the appearance now on screen. */}
      <ColorsEditor key={appearance.scheme} appearance={appearance} onChange={change} />

      <Field label="Interface font">
        <SegmentedChoices label="Interface font" value={appearance.font} onChange={(font) => change({ font })}>
          {FONTS.map(({ id, label, family }) => (
            <SegmentedChoice key={id} value={id}>
              <span style={{ fontFamily: family }}>{label}</span>
            </SegmentedChoice>
          ))}
        </SegmentedChoices>
      </Field>

      <div className="flex flex-wrap gap-x-12 gap-y-9">
        <Field label="Corners">
          <SegmentedChoices label="Corners" value={appearance.corners} onChange={(corners) => change({ corners })}>
            {CORNERS.map(({ id, label }) => (
              <SegmentedChoice key={id} value={id}>
                {label}
              </SegmentedChoice>
            ))}
          </SegmentedChoices>
        </Field>
        <Field label="Surfaces">
          <SegmentedChoices label="Surfaces" value={appearance.surfaces} onChange={(surfaces) => change({ surfaces })}>
            {SURFACES.map(({ id, label }) => (
              <SegmentedChoice key={id} value={id}>
                {label}
              </SegmentedChoice>
            ))}
          </SegmentedChoices>
        </Field>
      </div>
    </div>
  );
}

interface ColorsEditorProps {
  readonly appearance: Appearance;
  onChange(next: Partial<Appearance>): void;
}

/** One appearance's colors at a time; it opens on the one on screen. */
function ColorsEditor({ appearance, onChange }: ColorsEditorProps) {
  const [mode, setMode] = useState<ThemeMode>(() => resolveMode(appearance.scheme));
  const [more, setMore] = useState(false);
  const colors = appearance[mode];
  const set = (next: Partial<ThemeColors>) => onChange({ [mode]: { ...colors, ...next } });
  const scale = neutralScale(colors.background, mode);

  return (
    <Field
      label="Colors"
      aside={
        <SegmentedChoices label="Appearance to edit" value={mode} onChange={(next) => setMode(next)}>
          {MODES.map(({ id, label }) => (
            <SegmentedChoice key={id} value={id}>
              {label}
            </SegmentedChoice>
          ))}
        </SegmentedChoices>
      }
    >
      <Collapsible open={more} onOpenChange={setMore} className="divide-y rounded-xl border px-4 depth-surface">
        <ColorField label="Background" value={colors.background} onChange={(background) => set({ background })} />
        <ColorField
          label="Accent"
          description="Primary buttons, focus rings and selections."
          value={colors.accent}
          onChange={(accent) => set({ accent })}
        />
        <CollapsiblePanel className="divide-y">
          <ColorField
            label="Surface"
            description="Cards and panels."
            value={colors.surface}
            derived={scale[mode === "dark" ? 1 : 0]!}
            onChange={(surface) => set({ surface })}
            onReset={() => set({ surface: null })}
          />
          <ColorField
            label="Text"
            value={colors.text}
            derived={scale[11]!}
            onChange={(text) => set({ text })}
            onReset={() => set({ text: null })}
          />
          <ColorField
            label="Border"
            value={colors.border}
            derived={scale[5]!}
            onChange={(border) => set({ border })}
            onReset={() => set({ border: null })}
          />
        </CollapsiblePanel>
        <CollapsibleTrigger className="group/more flex w-full items-center gap-1.5 py-3 text-sm text-muted-foreground outline-none hover:text-foreground focus-visible:text-foreground">
          <ChevronDown className="size-4 transition-transform duration-200 ease-out-strong group-data-open/more:rotate-180" />
          {more ? "Fewer colors" : "More colors"}
        </CollapsibleTrigger>
      </Collapsible>
    </Field>
  );
}

/** The preset's light and dark versions side by side, each drawn in its own derived palette. */
function PresetPreview({ preset }: { readonly preset: ThemePreset }) {
  return (
    <div aria-hidden className="flex h-24 overflow-hidden rounded-lg border">
      <MiniWindow colors={preset.light} mode="light" />
      <MiniWindow colors={preset.dark} mode="dark" />
    </div>
  );
}

function MiniWindow({ colors, mode }: { readonly colors: ThemeColors; readonly mode: ThemeMode }) {
  return (
    <div className={cn(mode, "flex flex-1 flex-col gap-1.5 bg-background p-2 text-foreground")} style={themePalette(colors, mode)}>
      <div className="h-1.5 w-3/4 rounded-full bg-foreground" />
      <div className="h-1.5 w-1/2 rounded-full bg-muted-foreground/60" />
      <div className="mt-auto h-3.5 w-8 self-end rounded-sm bg-primary" />
    </div>
  );
}
