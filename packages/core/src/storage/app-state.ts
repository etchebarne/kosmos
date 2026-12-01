import type { DatabaseSync } from "node:sqlite";

/** Facts Kosmos records about itself, such as onboarding being done. Not user settings. */
export interface AppState {
  get(key: string): string | null;
  set(key: string, value: string): void;
}

export function createAppState(db: DatabaseSync): AppState {
  const select = db.prepare("SELECT value FROM app_state WHERE key = ?");
  const upsert = db.prepare(
    "INSERT INTO app_state (key, value) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
  );
  return {
    get: (key) => (select.get(key) as { value: string } | undefined)?.value ?? null,
    set: (key, value) => void upsert.run(key, value),
  };
}
