import { type AgentChatOptions, type ChatItem, type ChatSettings, type CompactionItem, IDLE_CHAT_STATE, type SlashCommand, type ToolItem } from "@kosmos/contracts";
import { describe, expect, test } from "vitest";
import { compactionLabel, displayPath, formatDuration, formatElapsed, formatTimestamp, formatTokens } from "../src/renderer/components/chat/chat-presentation.ts";
import { buildTimeline, isThinking, promptHistory, reasoningHeadline, reasoningPreview, type TimelineRow, toolFailed, toolLabel, type WorkEntry, workSummary } from "../src/renderer/components/chat/timeline.ts";
import { idleCompactionOffer } from "../src/renderer/components/composer/idle-compaction.ts";
import { followUpFor, primaryAction } from "../src/renderer/components/composer/primary-action.ts";
import { commandWordEnd, matchCommands, slashQuery } from "../src/renderer/components/composer/slash-commands.ts";
import { countChanges, diffLines } from "../src/renderer/components/chat/diff-lines.ts";
import { offeredAccess, resolveSelection } from "../src/renderer/components/composer/composer-selection.ts";
import { suggestedFolders } from "../src/renderer/components/workspace/folder-suggestions.ts";
import { identityHue, monogram } from "../src/renderer/components/workspace/workspace-identity.ts";
import { cn } from "../src/renderer/lib/class-names.ts";

const tool = (id: string, parentId: string | null): ToolItem => ({ kind: "tool", id, createdAt: 0, tool: "command", name: "Bash", title: id, status: "completed", input: null, output: null, diffs: [], exitCode: null, parentId });

const user = (id: string, at: number): ChatItem => ({ kind: "user", id, createdAt: at, text: id, attachments: [], steer: false });
const said = (id: string, at: number, streaming = false): ChatItem => ({ kind: "assistant", id, createdAt: at, text: id, streaming });
const thought = (id: string, text = "hm"): ChatItem => ({ kind: "reasoning", id, createdAt: 0, text, streaming: false, durationMs: null });
const notice = (id: string, at: number, ends: "interrupted" | "failed" | null): ChatItem => ({ kind: "notice", id, createdAt: at, level: "info", ends, text: id });
const compaction = (id: string, trigger: CompactionItem["trigger"], status: CompactionItem["status"] = "completed"): CompactionItem => ({ kind: "compaction", id, createdAt: 0, trigger, status, before: null, after: null, detail: null });
const shape = (rows: readonly TimelineRow[]) => rows.map((row) => (row.kind === "work" ? row.entries.map((entry) => entry.id) : row.id));

describe("the timeline", () => {
  test("a subagent's calls sit under it; a call whose parent isn't here stands alone", () => {
    const { turns, children } = buildTimeline([tool("agent", null), tool("child", "agent"), tool("orphan", "missing")], false);
    expect(shape(turns[0]!.rows)).toEqual([["agent", "orphan"]]);
    expect(children.get("agent")?.map((child) => child.id)).toEqual(["child"]);
  });

  test("a finished turn folds its work behind one line, leaving the answer and what happened to the thread", () => {
    const { turns } = buildTimeline([user("u", 1_000), thought("r"), tool("a", null), said("mid", 2_000), tool("b", null), notice("compacted", 3_000, null), said("end", 63_000)], false);
    const [turn] = turns;
    expect(shape(turn!.rows)).toEqual([["r", "a"], "mid", ["b"], "compacted", "end"]);
    expect(turn!.fold).toMatchObject({ label: "Worked for 1m 2s", defaultOpen: false });
    expect(shape(turn!.fold!.visible)).toEqual(["compacted", "end"]);
    expect(turn!.rows.at(-1)).toMatchObject({ final: true });
  });

  test("a compaction that was asked for is a turn of its own, quiet while it runs; the agent's own stays in the turn it interrupted", () => {
    const asked = buildTimeline([user("u", 1), said("end", 2), compaction("c", "user", "running")], true);
    expect(asked.turns.map((turn) => [turn.id, turn.active, turn.compaction])).toEqual([["u", false, false], ["c", true, true]]);
    expect(isThinking(asked.turns[1]!, false)).toBe(false);
    const own = buildTimeline([user("u", 1), tool("a", null), compaction("c", "agent"), tool("b", null), said("end", 2)], false);
    expect(own.turns).toHaveLength(1);
    expect(shape(own.turns[0]!.fold!.visible)).toEqual(["c", "end"]);
  });

  test("a compaction's line says where it stands and what it saved", () => {
    expect(compactionLabel(compaction("c", "user", "running"))).toBe("Compacting context");
    expect(compactionLabel({ ...compaction("c", "user"), before: 250_000, after: 40_000 })).toBe("Context compacted 250k → 40k tokens");
    expect(compactionLabel({ ...compaction("c", "idle"), before: 250_000 })).toBe("Context compacted while idle from 250k tokens");
    expect(compactionLabel({ ...compaction("c", "user", "failed"), detail: "Not enough messages to compact." })).toBe("Context compaction failed · Not enough messages to compact.");
    expect(compactionLabel(compaction("c", "user", "stopped"))).toBe("Context compaction stopped");
  });

  test("work a steer landed in folds for as long as it ran before the steer was read, and the run goes on under the steer", () => {
    const steer: ChatItem = { ...user("s", 9_000), kind: "user", steer: true } as ChatItem;
    const { turns } = buildTimeline([user("u", 1_000), tool("a", null), steer, said("end", 10_000, true)], true);
    expect(turns.map((turn) => [turn.id, turn.active, turn.fold?.label ?? null])).toEqual([
      ["u", false, "Worked for 8.0s"],
      ["s", true, null],
    ]);
  });

  test("a turn with nothing but its answer has nothing to fold, and empty thinking isn't work", () => {
    const { turns } = buildTimeline([user("u", 1), thought("blank", "  "), said("end", 2)], false);
    expect(turns[0]).toMatchObject({ fold: null });
    expect(shape(turns[0]!.rows)).toEqual(["end"]);
  });

  test("a stopped turn says so and stays open until another begins; a failed one never folds", () => {
    const stopped = [user("u1", 1_000), tool("a", null), notice("stop", 13_000, "interrupted")];
    expect(buildTimeline(stopped, false).turns[0]!.fold).toMatchObject({ label: "You stopped after 12s", defaultOpen: true });
    expect(buildTimeline([...stopped, user("u2", 20_000)], false).turns[0]!.fold).toMatchObject({ defaultOpen: false });
    expect(buildTimeline([user("u", 1), tool("a", null), notice("boom", 2, "failed")], false).turns[0]!.fold).toBeNull();
  });

  test("the running turn isn't folded: its newest work is live, and it's thinking when nothing else shows", () => {
    const working = buildTimeline([user("u1", 1), tool("old", null), said("done", 2), user("u2", 3), tool("a", null), said("mid", 4), tool("b", null)], true);
    const [earlier, active] = working.turns;
    expect(earlier!.fold).not.toBeNull();
    expect(active).toMatchObject({ active: true, fold: null });
    expect(active!.rows.map((row) => row.kind === "work" && row.live)).toEqual([false, false, true]);
    expect(isThinking(active!, false)).toBe(false);
    const waiting = buildTimeline([user("u", 1), said("partial", 2)], true).turns[0]!;
    expect(isThinking(waiting, false)).toBe(true);
    expect(isThinking(waiting, true)).toBe(false);
    expect(isThinking(buildTimeline([user("u", 1), said("writing", 2, true)], true).turns[0]!, false)).toBe(false);
    expect(isThinking(buildTimeline([user("u", 1)], true).turns[0]!, false)).toBe(true);
  });

  test("a group of work reads as a sentence of its two main kinds", () => {
    const of = (kind: ToolItem["tool"], title: string): ToolItem => ({ ...tool(title, null), tool: kind });
    expect(workSummary([of("command", "ls"), of("command", "pwd"), of("read", "a.ts"), of("read", "a.ts"), of("search", "x"), of("mcp", "y")])).toBe("Ran 2 commands, read 1 file, and performed 2 other actions");
    expect(workSummary([of("edit", "a.ts"), of("edit", "b.ts")])).toBe("Edited 2 files");
    expect(workSummary([of("read", "a.ts"), of("command", "ls")])).toBe("Ran 1 command and read 1 file");
    expect(workSummary([thought("a"), thought("b")] as WorkEntry[])).toBe("Thought (×2)");
  });

  test("a tool's line is in the tense of where it stands, and a non-zero exit is a failure", () => {
    const read: ToolItem = { ...tool("/repo/src/a.ts", null), tool: "read" };
    expect(toolLabel(read, "/repo")).toBe("Read src/a.ts");
    expect(toolLabel({ ...read, status: "running" }, "/repo")).toBe("Reading src/a.ts");
    expect(toolLabel({ ...tool("pnpm test\n--watch", null) }, "/repo")).toBe("pnpm test");
    expect(toolFailed({ ...tool("x", null), exitCode: 1 })).toBe(true);
    expect(toolFailed(tool("x", null))).toBe(false);
  });

  test("thinking shows as one plain line, and live as its newest heading", () => {
    expect(reasoningPreview("**Plan**\n\nLook at `a.ts`  first.")).toBe("Plan Look at a.ts first.");
    expect(reasoningHeadline("**Reading**\n\ntext\n\n**Fixing the bug**\n\nmore")).toBe("Fixing the bug");
    expect(reasoningHeadline("Looking around. Then more.")).toBe("Looking around.");
  });

  test("prompt history is the user's messages, with repeats in a row counted once", () => {
    expect(promptHistory([user("a", 1), said("x", 2), user("a", 3), user("b", 4), user("a", 5)])).toEqual(["a", "b", "a"]);
  });

  test("the composer's button stops a turn unless there's something to say, which steers or queues, and resumes a held queue", () => {
    const idle = { answering: false, running: false, hasContent: false, queueHeld: false, followUp: followUpFor("steer", false) };
    expect(primaryAction(idle)).toBe("send");
    expect(primaryAction({ ...idle, running: true })).toBe("stop");
    expect(primaryAction({ ...idle, running: true, hasContent: true })).toBe("steer");
    expect(primaryAction({ ...idle, running: true, hasContent: true, followUp: followUpFor("steer", true) })).toBe("queue");
    expect(followUpFor("queue", true)).toBe("steer");
    expect(primaryAction({ ...idle, queueHeld: true })).toBe("resume");
    expect(primaryAction({ ...idle, queueHeld: true, hasContent: true })).toBe("send");
    expect(primaryAction({ ...idle, running: true, answering: true })).toBe("answer");
  });

  test("paths read from the thread's folder", () => {
    expect(displayPath("/repo/src/a.ts", "/repo")).toBe("src/a.ts");
    expect(displayPath("/repository/a.ts", "/repo")).toBe("/repository/a.ts");
    expect(displayPath("/home/sam/notes.md", "/repo")).toBe("~/notes.md");
  });

  test("durations, clocks and token counts stay short", () => {
    expect([formatDuration(40), formatDuration(3_400), formatDuration(9_960), formatDuration(125_000), formatDuration(3_780_000)]).toEqual(["0.1s", "3.4s", "10s", "2m 5s", "1h 3m"]);
    expect([formatElapsed(900), formatElapsed(59_900), formatElapsed(61_000)]).toEqual(["0s", "59s", "1m 1s"]);
    expect([formatTokens(950), formatTokens(12_400), formatTokens(1_200_000)]).toEqual(["950", "12k", "1.2M"]);
  });

  test("a timestamp is the time today, and says so when it's older", () => {
    const now = new Date(2026, 2, 3, 15, 0).getTime();
    const time = (at: number) => new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" }).format(at);
    const morning = new Date(2026, 2, 3, 9, 5).getTime();
    const lastNight = new Date(2026, 2, 2, 23, 50).getTime();
    expect(formatTimestamp(morning, now)).toBe(time(morning));
    expect(formatTimestamp(lastNight, now)).toBe(`yesterday at ${time(lastNight)}`);
    expect(formatTimestamp(new Date(2026, 1, 1, 9, 5).getTime(), now)).toContain("2026");
  });
});

describe("diff lines", () => {
  test("old and new text compare line by line, keeping only nearby context", () => {
    const before = Array.from({ length: 12 }, (_, index) => `line ${index}`).join("\n");
    const lines = diffLines({ path: "a", oldText: before, newText: before.replace("line 6", "line six"), patch: null });
    expect(countChanges(lines)).toEqual({ added: 1, removed: 1 });
    expect(lines.map((line) => line.text)).toEqual(["line 3", "line 4", "line 5", "line 6", "line six", "line 7", "line 8", "line 9"]);
  });

  test("a new file is all additions, and a patch is shown as the agent gave it", () => {
    expect(diffLines({ path: "a", oldText: null, newText: "one\ntwo\n", patch: null })).toEqual([
      { sign: "+", text: "one" },
      { sign: "+", text: "two" },
    ]);
    const patch = "--- a/x\n+++ b/x\n@@ -1 +1 @@\n-old\n+new\n same";
    expect(diffLines({ path: "x", oldText: null, newText: null, patch })).toEqual([
      { sign: " ", text: "@@ -1 +1 @@" },
      { sign: "-", text: "old" },
      { sign: "+", text: "new" },
      { sign: " ", text: "same" },
    ]);
  });
});

describe("the composer's selection", () => {
  const chat: ChatSettings = { agent: "claude", access: "auto", models: { claude: "gone", codex: "gpt" }, efforts: { codex: "high" }, project: null };
  const options = (accessModes: AgentChatOptions["accessModes"]): AgentChatOptions => ({
    agent: "codex",
    defaultModel: "gpt",
    accessModes,
    images: true,
    models: [{ id: "gpt", name: "GPT", description: null, efforts: [{ id: "high", name: "High" }], defaultEffort: "high" }],
  });

  test("remembered choices hold while the agent still offers them, and fall back when it doesn't", () => {
    expect(resolveSelection(chat, "codex", options(["supervised", "auto", "full"])).selection).toEqual({ model: "gpt", effort: "high", access: "auto" });
    expect(resolveSelection(chat, "claude", { ...options(["full"]), agent: "claude" }).selection).toEqual({ model: "gpt", effort: null, access: "full" });
    expect(resolveSelection(chat, "claude", undefined).selection).toEqual({ model: "gone", effort: null, access: "auto" });
  });

  test("an access mode the agent lacks never becomes a looser one when a stricter exists", () => {
    expect(offeredAccess("auto", ["supervised", "acceptEdits", "full"])).toBe("acceptEdits");
    expect(offeredAccess("supervised", ["acceptEdits", "full"])).toBe("acceptEdits");
  });
});

test("folders from threads are suggested once each, unless already open", () => {
  const a = { path: "/a", name: "a" };
  const b = { path: "/b", name: "b" };
  expect(suggestedFolders([a, null, b, a], [b])).toEqual([a]);
});

test("a type-scale size doesn't knock out the text color beside it", () => {
  expect(cn("text-primary-foreground text-label")).toBe("text-primary-foreground text-label");
  expect(cn("text-sm text-label")).toBe("text-label");
});

describe("the slash menu", () => {
  const command = (name: string, description = ""): SlashCommand => ({ name, description, argumentHint: "" });

  test("a command is being typed only at the very start, while the caret is in its word, and a path isn't one", () => {
    expect(slashQuery("/com", 4)).toBe("com");
    expect(slashQuery("/compact now", 3)).toBe("co");
    expect(slashQuery("/", 1)).toBe("");
    expect(slashQuery("/compact now", 12)).toBeNull();
    expect(slashQuery("see /compact", 12)).toBeNull();
    expect(slashQuery("/home/martin", 12)).toBeNull();
  });

  test("the name ranks before the description, closer matches first, and the listed order breaks ties", () => {
    const commands = [command("review", "Compact report"), command("security-review"), command("compact"), command("context"), command("clear")];
    expect(matchCommands(commands, "").map((entry) => entry.name)).toEqual(["review", "security-review", "compact", "context", "clear"]);
    expect(matchCommands(commands, "co").map((entry) => entry.name)).toEqual(["compact", "context", "review"]);
    expect(matchCommands(commands, "REVIEW").map((entry) => entry.name)).toEqual(["review", "security-review"]);
    expect(matchCommands(commands, "view").map((entry) => entry.name)).toEqual(["review", "security-review"]);
    expect(matchCommands(commands, "zz")).toEqual([]);
  });

  test("a chosen command replaces the word being typed and the one space after it", () => {
    expect(commandWordEnd("/co")).toBe(3);
    expect(commandWordEnd("/co the rest")).toBe(4);
    expect(commandWordEnd("/co\nmore")).toBe(3);
  });
});

describe("compacting on return", () => {
  const cold = { ...IDLE_CHAT_STATE, usage: { used: 250_000, max: 1_000_000 }, cacheExpiresAt: 1_000 };

  test("a long thread whose cache has run out is offered, by its size", () => {
    expect(idleCompactionOffer(cold, "onReturn", 1_000)).toBe(250_000);
  });

  test("nothing is offered while the cache holds, for a short thread, with work under way, or when it isn't wanted", () => {
    expect(idleCompactionOffer(cold, "onReturn", 999)).toBeNull();
    expect(idleCompactionOffer({ ...cold, cacheExpiresAt: null }, "onReturn", 5_000)).toBeNull();
    expect(idleCompactionOffer({ ...cold, usage: { used: 199_999, max: null } }, "onReturn", 5_000)).toBeNull();
    expect(idleCompactionOffer({ ...cold, status: "running" }, "onReturn", 5_000)).toBeNull();
    expect(idleCompactionOffer({ ...cold, queued: [{ id: "q", text: "next", attachments: [] }] }, "onReturn", 5_000)).toBeNull();
    expect(idleCompactionOffer(cold, "beforeCacheExpires", 5_000)).toBeNull();
    expect(idleCompactionOffer(cold, "off", 5_000)).toBeNull();
  });
});

describe("workspace identity", () => {
  test("a folder's monogram takes its words' initials, or a word's first letter and next consonant", () => {
    expect(["project-cube", "TermoCrom", "kosmos", "amekz_landing", "x", "", "ö-dir", "2024 notes"].map(monogram)).toEqual(["PC", "TC", "KS", "AL", "X", "?", "ÖD", "2N"]);
  });

  test("a folder keeps its hue", () => {
    expect(identityHue("/home/a/kosmos")).toBe(identityHue("/home/a/kosmos"));
    expect(new Set(["/a", "/b", "/c", "/d", "/e", "/f"].map(identityHue)).size).toBeGreaterThan(1);
  });
});
