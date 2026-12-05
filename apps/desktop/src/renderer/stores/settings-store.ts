import { applySettingsPatch, type Settings, type SettingsPatch } from "@kosmos/contracts";
import { create } from "zustand";
import { onServerReturn, serverClient } from "../lib/server.ts";

/** Changes made within this window go to the server as one: a color drag is dozens of them. */
const SAVE_DELAY_MS = 150;

interface SettingsState {
  /** Null until the server answers. */
  readonly settings: Settings | null;
  load(): Promise<void>;
  /** Shows the change at once and saves it shortly after; a rejected save puts the server's copy back. */
  update(patch: SettingsPatch): void;
}

let pending: SettingsPatch = {};
let timer: ReturnType<typeof setTimeout> | undefined;

export const useSettings = create<SettingsState>((set, get) => ({
  settings: null,
  async load() {
    const client = await serverClient();
    // A change of ours still on its way would be undone by an older broadcast; it wins until it lands.
    client.on("settings.changed", (settings) => set({ settings: applySettingsPatch(settings, pending) }));
    const read = async () => set({ settings: applySettingsPatch(await client.call("settings.get", {}), pending) });
    onServerReturn(() => void read());
    await read();
  },
  update(patch) {
    const current = get().settings;
    if (current) set({ settings: applySettingsPatch(current, patch) });
    pending = mergePatches(pending, patch);
    clearTimeout(timer);
    timer = setTimeout(() => void save(set), SAVE_DELAY_MS);
  },
}));

async function save(set: (state: Partial<SettingsState>) => void): Promise<void> {
  const patch = pending;
  pending = {};
  const client = await serverClient();
  try {
    await client.call("settings.update", patch);
  } catch {
    set({ settings: applySettingsPatch(await client.call("settings.get", {}), pending) });
  }
}

function mergePatches(first: SettingsPatch, second: SettingsPatch): SettingsPatch {
  const merged: Record<string, object | undefined> = { ...first };
  for (const [section, values] of Object.entries(second)) {
    merged[section] = { ...merged[section], ...values };
  }
  return merged as SettingsPatch;
}
