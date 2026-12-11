import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { afterAll, beforeAll, describe, expect, test, vi } from "vitest";
import { migrate } from "../src/storage/migrations.ts";
import { cleanPrompt, latestClaudeTitle, parseClaudeHead } from "../src/threads/claude-threads.ts";
import { codexThread } from "../src/threads/codex-threads.ts";
import { firstGrokPrompt } from "../src/threads/grok-threads.ts";
import { titleFromPrompt } from "../src/threads/native-thread.ts";
import { createProjectResolver } from "../src/threads/project-root.ts";
import { createThreadIndex, newestPerId } from "../src/threads/thread-index.ts";
import { createSettlementStore, isSettled } from "../src/threads/thread-settlement.ts";
import { createTranscriptCache } from "../src/threads/transcript-cache.ts";

const lines = (...records: object[]) => records.map((record) => JSON.stringify(record)).join("\n");

describe("Claude Code transcripts", () => {
  test("the head gives the directory, branch, start and first real prompt", () => {
    const head = lines(
      { type: "queue-operation", sessionId: "s1" },
      { type: "user", isMeta: true, cwd: "/repo", message: { content: "<local-command-caveat>x</local-command-caveat>" } },
      { type: "user", cwd: "/repo", gitBranch: "main", timestamp: "2026-12-01T10:00:00Z", sessionId: "s1", message: { content: "<local-command-stdout>ok</local-command-stdout>" } },
      { type: "user", cwd: "/repo", message: { content: [{ type: "image" }, { type: "text", text: "Fix the login bug\nand more" }] } },
    );
    expect(parseClaudeHead(head)).toEqual({
      sessionId: "s1",
      cwd: "/repo",
      branch: "main",
      createdAt: Date.parse("2026-12-01T10:00:00Z"),
      title: null,
      prompt: "Fix the login bug",
    });
  });

  test("a transcript without a prompt or a directory holds no thread; a cut-off line is skipped", () => {
    expect(parseClaudeHead(lines({ type: "user", cwd: "/repo", message: { content: "[Request interrupted by user]" } }))).toBeNull();
    expect(parseClaudeHead(lines({ type: "user", message: { content: "hi" } }))).toBeNull();
    expect(parseClaudeHead(`${lines({ type: "user", cwd: "/r", message: { content: "hi" } })}\n{"type":"user","cut`)).toMatchObject({ prompt: "hi" });
  });

  test("the user's own name for the session beats the generated one, latest of each", () => {
    const tail = lines(
      { type: "ai-title", aiTitle: "First guess" },
      { type: "custom-title", customTitle: "Mine" },
      { type: "ai-title", aiTitle: "Better guess" },
    );
    expect(latestClaudeTitle(tail)).toBe("Mine");
    expect(latestClaudeTitle(lines({ type: "ai-title", aiTitle: "A" }, { type: "ai-title", aiTitle: "B" }))).toBe("B");
    expect(latestClaudeTitle(lines({ type: "custom-title", customTitle: "Old" }, { type: "custom-title", customTitle: "" }))).toBeNull();
  });

  test("commands read as typed; tool output and interruptions aren't prompts", () => {
    expect(cleanPrompt("<command-name>/review</command-name><command-args>PR 12</command-args>")).toBe("/review PR 12");
    expect(cleanPrompt("<bash-input>ls -la</bash-input>")).toBe("!ls -la");
    expect(cleanPrompt("<task-notification>done</task-notification>")).toBeNull();
    expect(cleanPrompt("  ")).toBeNull();
  });
});

describe("other agents", () => {
  const row = { id: "t1", cwd: "/r", git_branch: "", created_at_ms: 1, created_at: 0, updated_at_ms: null, updated_at: 5 };

  test("Codex: its generated name first, else the prompt without its preamble", () => {
    expect(codexThread({ ...row, name: "Fix SSH", title: "x", first_user_message: "x" })).toMatchObject({ title: "Fix SSH", branch: null, updatedAt: 5000 });
    const prompt = "# Files mentioned by the user:\n\n## a.ts\n## My request for Codex:\nRename the thing\n";
    expect(codexThread({ ...row, name: null, title: prompt, first_user_message: prompt }).title).toBe("Rename the thing");
  });

  test("Grok: the first typed prompt, skipping turns Grok adds and instructions tools wrap around it", () => {
    const history = lines(
      { type: "system", content: "You are Grok" },
      { type: "user", synthetic_reason: "context", content: [{ type: "text", text: "<user_query>not this</user_query>" }] },
      { type: "user", content: [{ type: "text", text: "<user_query>\n<tool_rules>be nice</tool_rules>\n<user_request>Ship it</user_request>\n</user_query>" }] },
    );
    expect(firstGrokPrompt(history)).toBe("Ship it");
    expect(firstGrokPrompt(lines({ type: "user", content: [{ type: "text", text: "<user_query><rules>x</rules>\nPlain ask</user_query>" }] }))).toBe("Plain ask");
    expect(firstGrokPrompt(lines({ type: "system", content: "only setup" }))).toBeNull();
  });

  test("titles are the first line, cut on a character boundary", () => {
    expect(titleFromPrompt("\n\n  Hello there\nmore")).toBe("Hello there");
    expect([...(titleFromPrompt("é".repeat(150)) ?? "")]).toHaveLength(100);
    expect(titleFromPrompt("   ")).toBeNull();
  });
});

describe("projects", () => {
  let home: string;
  beforeAll(async () => {
    home = await mkdtemp(join(tmpdir(), "kosmos-projects-"));
    await mkdir(join(home, "code", "app", ".git", "worktrees", "feature"), { recursive: true });
    await mkdir(join(home, "code", "app", "src"), { recursive: true });
    await writeFile(join(home, "code", "app", ".git", "worktrees", "feature", "commondir"), "../..\n");
    await mkdir(join(home, "trees", "feature"), { recursive: true });
    await writeFile(join(home, "trees", "feature", ".git"), `gitdir: ${join(home, "code", "app", ".git", "worktrees", "feature")}\n`);
    await mkdir(join(home, "notes"), { recursive: true });
    await mkdir(join(home, ".tool", "scratch", "x"), { recursive: true });
  });
  afterAll(() => rm(home, { recursive: true, force: true }));

  test("a subfolder and a linked worktree both belong to the main checkout", async () => {
    const resolve = createProjectResolver(home, "/no-temp");
    const app = { path: join(home, "code", "app"), name: "app" };
    expect(await resolve(join(home, "code", "app", "src"))).toEqual(app);
    expect(await resolve(join(home, "trees", "feature"))).toEqual(app);
  });

  test("a plain folder is its own project; home and tools' hidden scratch folders are none", async () => {
    const resolve = createProjectResolver(home, "/no-temp");
    expect(await resolve(join(home, "notes"))).toEqual({ path: join(home, "notes"), name: "notes" });
    expect(await resolve(home)).toBeNull();
    expect(await resolve(join(home, ".tool", "scratch", "x"))).toBeNull();
    expect(await resolve(join(home, "gone"))).toBeNull();
  });
});

describe("transcript cache", () => {
  test("a hit needs the same size and mtime; pruning forgets files no longer there", () => {
    const db = new DatabaseSync(":memory:");
    migrate(db);
    const cache = createTranscriptCache(db);
    const thread = { nativeId: "a", title: "T", cwd: "/r", branch: null, createdAt: 1, updatedAt: 2 };
    cache.set("/p/a.jsonl", 10, 100.7, thread);
    cache.set("/p/b.jsonl", 5, 50, null);
    cache.set("/q_x/c.jsonl", 5, 50, null);
    expect(cache.get("/p/a.jsonl", 10, 100.2)).toEqual(thread);
    expect(cache.get("/p/a.jsonl", 11, 100)).toBeUndefined();
    expect(cache.get("/p/b.jsonl", 5, 50)).toBeNull();
    cache.prune("/p/", new Set(["/p/a.jsonl"]));
    expect(cache.get("/p/b.jsonl", 5, 50)).toBeUndefined();
    expect(cache.get("/q_x/c.jsonl", 5, 50)).toBeNull();
  });
});

describe("thread index", () => {
  test("a session found twice is listed once, as its latest copy, newest first", () => {
    const t = (id: string, updatedAt: number) => ({ id, agent: "claude" as const, nativeId: id, title: id, cwd: "/r", branch: null, project: null, createdAt: 0, updatedAt });
    expect(newestPerId([t("a", 1), t("b", 5), t("a", 9)]).map((thread) => [thread.id, thread.updatedAt])).toEqual([
      ["a", 9],
      ["b", 5],
    ]);
  });
});

describe("thread index scans", () => {
  test("a thread asked for during the first scan is found once that scan ends", async () => {
    const db = new DatabaseSync(":memory:");
    migrate(db);
    let list!: (threads: object[]) => void;
    const native = { nativeId: "a", title: "A", cwd: "/nowhere", branch: null, createdAt: 1, updatedAt: 1 };
    const index = createThreadIndex({
      db,
      env: {},
      sources: [{ agent: "claude", list: () => new Promise((resolve) => (list = resolve as typeof list)) }],
      emit: () => undefined,
    });
    index.refresh();
    expect(index.find("claude:a")).toBeUndefined();
    const scanned = index.whenScanned();
    list([native]);
    await scanned;
    expect(index.find("claude:a")?.title).toBe("A");
  });
});

describe("settling threads", () => {
  const DAY = 24 * 60 * 60 * 1000;
  const now = 100 * DAY;

  test("threads from before the first scan start settled, later ones active", () => {
    expect(isSettled({ updatedAt: now - DAY }, undefined, now)).toBe(true);
    expect(isSettled({ updatedAt: now }, undefined, now)).toBe(true);
    expect(isSettled({ updatedAt: now + 1 }, undefined, now)).toBe(false);
  });

  test("a settled thread stays settled until its agent works on it again", () => {
    const choice = { settled: true, at: now - DAY };
    expect(isSettled({ updatedAt: now - 2 * DAY }, choice, 0)).toBe(true);
    expect(isSettled({ updatedAt: now - DAY }, choice, 0)).toBe(true);
    expect(isSettled({ updatedAt: now - DAY + 1 }, choice, 0)).toBe(false);
  });

  test("an un-settled thread stays active however old", () => {
    expect(isSettled({ updatedAt: 0 }, { settled: false, at: now - 30 * DAY }, now)).toBe(false);
  });

  test("the first scan's time is recorded once", () => {
    const db = new DatabaseSync(":memory:");
    migrate(db);
    expect(createSettlementStore(db).firstScanAt(5)).toBe(5);
    expect(createSettlementStore(db).firstScanAt(9)).toBe(5);
  });

  test("choices survive a restart, the latest one winning", () => {
    const db = new DatabaseSync(":memory:");
    migrate(db);
    createSettlementStore(db).set("claude:a", { settled: true, at: 5 });
    createSettlementStore(db).set("claude:a", { settled: false, at: 9 });
    expect(createSettlementStore(db).all()).toEqual(new Map([["claude:a", { settled: false, at: 9 }]]));
  });

  test("settling publishes the moved thread and ignores unknown ones", async () => {
    const db = new DatabaseSync(":memory:");
    migrate(db);
    const emitted: boolean[][] = [];
    const native = { nativeId: "a", title: "A", cwd: "/nowhere", branch: null, createdAt: now - DAY, updatedAt: now - DAY };
    createSettlementStore(db).firstScanAt(now - 2 * DAY);
    const index = createThreadIndex({
      db,
      env: {},
      sources: [{ agent: "claude", list: async () => [native] }],
      emit: (event) => {
        if (event.name === "threads.changed") emitted.push(event.payload.threads.map((thread) => thread.settled));
      },
      now: () => now,
    });
    index.refresh();
    await vi.waitFor(() => expect(index.snapshot().scanning).toBe(false));
    expect(index.snapshot().threads[0]?.settled).toBe(false);
    index.settle("claude:a", true);
    index.settle("claude:missing", true);
    expect(emitted.at(-1)).toEqual([true]);
    expect(createSettlementStore(db).all().has("claude:missing")).toBe(false);
  });
});
