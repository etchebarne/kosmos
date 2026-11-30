import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { z } from "zod";

const SettingsSchema = z.object({
  onboardingCompletedAt: z.iso.datetime().nullable().default(null),
});
export type Settings = z.infer<typeof SettingsSchema>;

export interface SettingsStore {
  read(): Settings;
  update(change: Partial<Settings>): Promise<Settings>;
}

/** Settings live in memory and are written through to `<dataDir>/settings.json`. */
export async function openSettingsStore(dataDir: string): Promise<SettingsStore> {
  const file = join(dataDir, "settings.json");
  let settings = await load(file);
  let writes = Promise.resolve();
  return {
    read: () => settings,
    update(change) {
      settings = { ...settings, ...change };
      const snapshot = settings;
      writes = writes.then(() => save(file, snapshot));
      return writes.then(() => snapshot);
    },
  };
}

async function load(file: string): Promise<Settings> {
  try {
    return SettingsSchema.parse(JSON.parse(await readFile(file, "utf8")));
  } catch {
    return SettingsSchema.parse({});
  }
}

/** Write-then-rename, so a crash mid-write never leaves a torn file behind. */
async function save(file: string, settings: Settings): Promise<void> {
  await mkdir(dirname(file), { recursive: true });
  const temporary = `${file}.${process.pid}.tmp`;
  await writeFile(temporary, `${JSON.stringify(settings, null, 2)}\n`);
  await rename(temporary, file);
}
