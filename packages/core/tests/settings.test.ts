import { DatabaseSync } from "node:sqlite";
import { DEFAULT_SETTINGS, type ServerEvent } from "@kosmos/contracts";
import { describe, expect, test } from "vitest";
import { createSettingsService, loadSettings } from "../src/settings/settings-service.ts";
import { migrate } from "../src/storage/migrations.ts";

function database(): DatabaseSync {
  const db = new DatabaseSync(":memory:");
  migrate(db);
  return db;
}

function store(db: DatabaseSync, key: string, value: string): void {
  db.prepare("INSERT INTO settings (key, value) VALUES (?, ?)").run(key, value);
}

describe("settings", () => {
  test("start from the defaults", () => {
    expect(loadSettings(database())).toEqual(DEFAULT_SETTINGS);
  });

  test("keep what was set and leave the rest alone", () => {
    const db = database();
    const service = createSettingsService(db, () => {});
    const dark = { ...DEFAULT_SETTINGS.appearance.dark, accent: "#8e7cf0" };
    service.update({ appearance: { scheme: "system" } });
    service.update({ appearance: { dark } });
    expect(loadSettings(db).appearance).toEqual({ ...DEFAULT_SETTINGS.appearance, scheme: "system", dark });
  });

  test("tell clients about each change", () => {
    const events: ServerEvent[] = [];
    const service = createSettingsService(database(), (event) => events.push(event));
    const settings = service.update({ appearance: { corners: "round" } });
    expect(events).toEqual([{ name: "settings.changed", payload: settings }]);
  });

  test("reject an invalid patch without writing any of it", () => {
    const db = database();
    const service = createSettingsService(db, () => {});
    const dark = { ...DEFAULT_SETTINGS.appearance.dark, accent: "plaid" };
    expect(() => service.update({ appearance: { scheme: "light", dark } })).toThrow();
    expect(service.read()).toEqual(DEFAULT_SETTINGS);
    expect(loadSettings(db)).toEqual(DEFAULT_SETTINGS);
  });

  test("skip stored values that no longer fit, keeping the ones that do", () => {
    const db = database();
    store(db, "appearance.theme", JSON.stringify("a setting since removed"));
    store(db, "appearance.scheme", "not json");
    store(db, "appearance.light", JSON.stringify({ background: "#fff", accent: "#000000" }));
    store(db, "appearance.font", JSON.stringify("inter"));
    store(db, "appearance.constructor", JSON.stringify("x"));
    store(db, "removed.section", JSON.stringify(true));
    store(db, "appearance", JSON.stringify("x"));
    expect(loadSettings(db).appearance).toEqual({ ...DEFAULT_SETTINGS.appearance, font: "inter" });
  });

  test("usage picks persist per agent, and the old used/left choice is ignored", () => {
    const db = database();
    store(db, "usage.display", JSON.stringify("remaining"));
    const service = createSettingsService(db, () => {});
    service.update({ usage: { pickedWindows: { claude: 10_080 }, spotlight: "codex" } });
    expect(loadSettings(db).usage).toEqual({ pickedWindows: { claude: 10_080 }, spotlight: "codex" });
    expect(() => service.update({ usage: { pickedWindows: { cursor: 300 } as never } })).toThrow();
    expect(() => service.update({ usage: { pickedWindows: { claude: 0 } } })).toThrow();
  });
});
