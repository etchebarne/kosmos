import type { ThreadSummary } from "@kosmos/contracts";
import { describe, expect, test } from "vitest";
import { formatAge, inFolder, matchesQuery, pickableThreads, threadActivity } from "../src/renderer/components/threads/thread-presentation.ts";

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

describe("thread picker", () => {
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

  test("a folder holds the threads run in it or below it, not in a sibling sharing its prefix", () => {
    expect(inFolder(thread("a", 0, { cwd: "/w/app/src" }), "/w/app")).toBe(true);
    expect(inFolder(thread("b", 0, { cwd: "/w/application" }), "/w/app")).toBe(false);
    expect(inFolder(thread("c", 0, { cwd: "/elsewhere", project: { path: "/w/app", name: "app" } }), "/w/app")).toBe(true);
  });

  test("offered threads keep their order, active ones ahead of settled ones", () => {
    const threads = [thread("a", 3, { settled: true }), thread("b", 2), thread("c", 1, { cwd: "/other" }), thread("d", 0)];
    expect(pickableThreads(threads, "/r", "").map((t) => t.id)).toEqual(["b", "d", "a"]);
    expect(pickableThreads(threads, null, "").map((t) => t.id)).toEqual(["b", "c", "d", "a"]);
    expect(pickableThreads(threads, null, "thread c").map((t) => t.id)).toEqual(["c"]);
  });

  test("a question for the user outranks a running turn", () => {
    const state = { status: "running", requests: [{}] } as unknown as Parameters<typeof threadActivity>[1];
    expect(threadActivity(undefined, state)).toBe("waiting");
    expect(threadActivity(thread("a", 0, { running: "elsewhere" }), undefined)).toBe("working");
    expect(threadActivity(thread("a", 0), undefined)).toBeNull();
  });
});
