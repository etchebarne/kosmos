import type { ThreadSummary } from "@kosmos/contracts";
import { describe, expect, test } from "vitest";
import { formatAge, matchesQuery } from "../src/renderer/components/sidebar/thread-presentation.ts";

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;
const thread = (id: string, updatedAt: number, extra: Partial<ThreadSummary> = {}): ThreadSummary => ({
  id,
  agent: "claude",
  nativeId: id,
  title: `Thread ${id}`,
  cwd: "/r",
  branch: null,
  project: null,
  createdAt: updatedAt,
  updatedAt,
  settled: false,
  running: null,
  ...extra,
});

describe("thread list", () => {
  test("search needs every word somewhere in the title, project or branch", () => {
    const t = thread("x", 0, { title: "Fix login bug", project: { path: "/p/web", name: "web" }, branch: "auth-fix" });
    expect(matchesQuery(t, "")).toBe(true);
    expect(matchesQuery(t, "LOGIN web")).toBe(true);
    expect(matchesQuery(t, "auth login")).toBe(true);
    expect(matchesQuery(t, "login mobile")).toBe(false);
  });

  test("ages read compactly", () => {
    const now = 1_000 * DAY;
    expect([0, 59_000, 5 * MINUTE, 3 * 60 * MINUTE, 2 * DAY, 15 * DAY, 70 * DAY, 800 * DAY].map((ago) => formatAge(now - ago, now))).toEqual([
      "now",
      "now",
      "5m",
      "3h",
      "2d",
      "2w",
      "2mo",
      "2y",
    ]);
  });
});
