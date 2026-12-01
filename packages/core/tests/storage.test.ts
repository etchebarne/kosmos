import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { afterEach, describe, expect, test } from "vitest";
import { createOnboarding } from "../src/onboarding.ts";
import { createAppState } from "../src/storage/app-state.ts";
import { openDatabase } from "../src/storage/database.ts";
import { migrate, migrations, schemaVersion } from "../src/storage/migrations.ts";

const dirs: string[] = [];
afterEach(() => dirs.splice(0).forEach((dir) => rmSync(dir, { recursive: true, force: true })));

function dataDir(): string {
  const dir = mkdtempSync(join(tmpdir(), "kosmos-storage-"));
  dirs.push(dir);
  return dir;
}

function tableNames(db: DatabaseSync): string[] {
  const rows = db.prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name").all();
  return rows.map((row) => String(row["name"]));
}

describe("migrate", () => {
  test("brings a new database to the latest version", () => {
    const db = new DatabaseSync(":memory:");
    migrate(db);
    expect(schemaVersion(db)).toBe(migrations.length);
    expect(tableNames(db)).toContain("app_state");
  });

  test("runs only the migrations a database hasn't had", () => {
    const db = new DatabaseSync(":memory:");
    migrate(db, ["CREATE TABLE a (x INTEGER)"]);
    migrate(db, ["CREATE TABLE a (x INTEGER)", "CREATE TABLE b (x INTEGER)"]);
    expect(schemaVersion(db)).toBe(2);
    expect(tableNames(db)).toEqual(["a", "b"]);
  });

  test("rolls a failing migration back whole, keeping the ones before it", () => {
    const db = new DatabaseSync(":memory:");
    const steps = ["CREATE TABLE a (x INTEGER)", "CREATE TABLE b (x INTEGER); CREATE TABLE a (x INTEGER)"];
    expect(() => migrate(db, steps)).toThrow();
    expect(schemaVersion(db)).toBe(1);
    expect(tableNames(db)).toEqual(["a"]);
  });

  test("refuses a database from a newer Kosmos", () => {
    const db = new DatabaseSync(":memory:");
    db.exec("PRAGMA user_version = 99");
    expect(() => migrate(db, ["CREATE TABLE a (x INTEGER)"])).toThrow(/newer Kosmos/);
  });
});

describe("onboarding", () => {
  test("stays completed across restarts", () => {
    const dir = dataDir();
    const first = openDatabase(dir);
    const onboarding = createOnboarding(createAppState(first), () => new Date("2026-01-01T00:00:00Z"));
    expect(onboarding.state()).toEqual({ completed: false });
    expect(onboarding.complete()).toEqual({ completed: true });
    first.close();

    const second = openDatabase(dir);
    const appState = createAppState(second);
    expect(createOnboarding(appState, () => new Date()).state()).toEqual({ completed: true });
    expect(appState.get("onboarding.completedAt")).toBe("2026-01-01T00:00:00.000Z");
    second.close();
  });

  test("keeps the first completion time", () => {
    const db = new DatabaseSync(":memory:");
    migrate(db);
    const appState = createAppState(db);
    let now = new Date("2026-01-01T00:00:00Z");
    const onboarding = createOnboarding(appState, () => now);
    onboarding.complete();
    now = new Date("2026-02-01T00:00:00Z");
    onboarding.complete();
    expect(appState.get("onboarding.completedAt")).toBe("2026-01-01T00:00:00.000Z");
  });
});
