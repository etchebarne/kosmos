import type { DatabaseSync } from "node:sqlite";
import {
  applySettingsPatch,
  DEFAULT_SETTINGS,
  type ServerEvent,
  type Settings,
  type SettingsPatch,
  SettingsPatchSchema,
  SettingsSchema,
} from "@kosmos/contracts";
import type { z } from "zod";
import { transaction } from "../storage/transaction.ts";

export interface SettingsService {
  read(): Settings;
  /** Applies whatever the patch sets, all or nothing, and tells every client. */
  update(patch: SettingsPatch): Settings;
}

type Sections = Record<string, Record<string, unknown>>;

export function createSettingsService(db: DatabaseSync, emit: (event: ServerEvent) => void): SettingsService {
  const upsert = db.prepare(
    "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
  );
  let settings = loadSettings(db);
  return {
    read: () => settings,
    update(patch) {
      const changes = settingChanges(SettingsPatchSchema.parse(patch));
      if (changes.length === 0) return settings;
      transaction(db, () => changes.forEach(({ key, value }) => upsert.run(key, JSON.stringify(value))));
      settings = applySettingsPatch(settings, patch);
      emit({ name: "settings.changed", payload: settings });
      return settings;
    },
  };
}

/**
 * Starts from the defaults and takes each stored value that still fits the schema. A value from a
 * setting since removed, or one whose options changed, is skipped rather than failing the rest.
 */
export function loadSettings(db: DatabaseSync): Settings {
  const rows = db.prepare("SELECT key, value FROM settings").all() as { key: string; value: string }[];
  const stored = rows.flatMap(({ key, value }) => {
    const parsed = parseStored(key, value);
    return parsed ? [parsed] : [];
  });
  return applySettingsPatch(DEFAULT_SETTINGS, asPatch(stored));
}

interface SettingChange {
  readonly key: string;
  readonly value: unknown;
}

function parseStored(key: string, json: string): SettingChange | null {
  const [section, name, ...rest] = key.split(".");
  if (!section || !name || rest.length > 0) return null;
  const schema = fieldSchema(section, name);
  if (!schema) return null;
  try {
    const result = schema.safeParse(JSON.parse(json));
    return result.success ? { key, value: result.data } : null;
  } catch {
    return null;
  }
}

/** Own keys only, so a stored `appearance.constructor` can't reach the prototype. */
function fieldSchema(section: string, name: string): z.ZodType | null {
  const sections: Record<string, z.ZodObject> = SettingsSchema.shape;
  if (!Object.hasOwn(sections, section)) return null;
  const fields: Record<string, z.ZodType> = sections[section]!.shape;
  return Object.hasOwn(fields, name) ? fields[name]! : null;
}

function settingChanges(patch: SettingsPatch): SettingChange[] {
  return Object.entries(patch).flatMap(([section, values]) =>
    Object.entries(values ?? {})
      .filter(([, value]) => value !== undefined)
      .map(([name, value]) => ({ key: `${section}.${name}`, value })),
  );
}

function asPatch(changes: readonly SettingChange[]): SettingsPatch {
  const patch: Sections = {};
  for (const { key, value } of changes) {
    const [section, name] = key.split(".") as [string, string];
    patch[section] = { ...patch[section], [name]: value };
  }
  return patch as SettingsPatch;
}
