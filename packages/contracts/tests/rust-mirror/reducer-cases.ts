import {
  type AgentJob,
  type AgentJobOutput,
  applyChatChange,
  applyJobOutput,
  applyLayoutEdit,
  applySettingsPatch,
  applyWorkspacesChange,
  type ChatAttachment,
  type ChatChange,
  type ChatChanged,
  type ChatItem,
  type ChatSnapshot,
  DEFAULT_SETTINGS,
  IDLE_CHAT_STATE,
  isCompactCommand,
  isSlashCommand,
  type Layout,
  type LayoutEdit,
  layoutPanes,
  type PaneNode,
  type Settings,
  type SettingsPatch,
  singlePaneLayout,
  type Tab,
  type WorkspacesChange,
  type WorkspacesSnapshot,
} from "../../src/index.ts";
import { type Choices, seededChoices } from "./seeded-random.ts";

/**
 * A state and changes to it, each with what the TypeScript reducer made of it: `steps` one after
 * another, each applied to what the last left, or `branches` each applied to the state itself.
 */
export interface ReducerWalk {
  readonly reducer: string;
  readonly state: unknown;
  readonly steps?: readonly Outcome[];
  readonly branches?: readonly Outcome[];
}

interface Outcome {
  readonly change: unknown;
  readonly expected: unknown;
}

export interface PredicateCase {
  readonly predicate: string;
  readonly message: { readonly text: string; readonly attachments: readonly ChatAttachment[] };
  readonly expected: boolean;
}

function walk<State, Change>(reducer: string, apply: (state: State, change: Change) => State, start: State, changes: readonly Change[]): ReducerWalk {
  let state = start;
  const steps = changes.map((change) => ({ change, expected: (state = apply(state, change)) }));
  return { reducer, state: start, steps };
}

/** A walk whose every change is chosen looking at the state it will meet. */
function wander<State, Change>(reducer: string, apply: (state: State, change: Change) => State, start: State, length: number, choose: (state: State) => Change): ReducerWalk {
  let state = start;
  const steps = Array.from({ length }, () => {
    const change = choose(state);
    return { change, expected: (state = apply(state, change)) };
  });
  return { reducer, state: start, steps };
}

function branches<State, Change>(reducer: string, apply: (state: State, change: Change) => State, state: State, changes: readonly Change[]): ReducerWalk {
  return { reducer, state, branches: changes.map((change) => ({ change, expected: apply(state, change) })) };
}

const JOB: AgentJob = { id: "j", kind: "install", command: "x", phase: "running", exitCode: null, output: "a😀", outputStart: 10 };
const chunk = (offset: number, data: string, jobId = "j"): AgentJobOutput => ({ agentId: "claude", jobId, offset, data });

// Offsets count UTF-16 code units: the job above ends at 13, its emoji taking two.
const jobOutputWalks = [
  branches("jobOutput", applyJobOutput, JOB, [
    chunk(13, "b"),
    chunk(13, ""),
    chunk(13, "😀é\n"),
    chunk(11, "😀b"),
    chunk(10, "a😀"),
    chunk(10, "a😀 and more"),
    chunk(0, "0123456789a😀xyz"),
    chunk(0, "short"),
    chunk(14, "gap"),
    chunk(13, "other", "k"),
  ]),
  walk("jobOutput", applyJobOutput, { ...JOB, output: "", outputStart: 0 }, [chunk(0, "ab"), chunk(0, "ab"), chunk(1, "b😀c"), chunk(5, "d"), chunk(9, "gap"), chunk(6, "e")]),
];

const CUSTOM_SETTINGS: Settings = {
  appearance: { ...DEFAULT_SETTINGS.appearance, light: { background: "#ffffff", accent: "#0055ff", surface: "#f0f0f0", text: "#111111", border: null } },
  usage: { pickedWindows: { claude: 300, codex: 10080 }, spotlight: "codex" },
  chat: { ...DEFAULT_SETTINGS.chat, models: { claude: "opus", codex: "gpt-5" }, efforts: { claude: "high" }, autoCompactAt: 150000 },
};

const SETTINGS_PATCHES: SettingsPatch[] = [
  {},
  { appearance: {}, usage: {}, chat: {} },
  { appearance: { scheme: "light", font: "inter", corners: "sharp", surfaces: "flat" } },
  { appearance: { dark: { background: "#101010", accent: "#fafafa", surface: null, text: "#eeeeee", border: null } } },
  { usage: { spotlight: null } },
  { usage: { spotlight: "gemini" } },
  { usage: { pickedWindows: { grok: 43200 } } },
  { usage: { pickedWindows: {} } },
  { chat: { autoCompactAt: null } },
  { chat: { autoCompactAt: 1000000 } },
  { chat: { models: { gemini: "pro" } } },
  { chat: { agent: "grok", access: "supervised", efforts: {}, followUp: "queue", idleCompaction: "off" } },
  { appearance: { scheme: "system" }, usage: { spotlight: "claude" }, chat: { idleCompaction: "beforeCacheExpires" } },
];

const settingsWalks = [
  branches("settingsPatch", applySettingsPatch, DEFAULT_SETTINGS, SETTINGS_PATCHES),
  branches("settingsPatch", applySettingsPatch, CUSTOM_SETTINGS, SETTINGS_PATCHES),
  walk("settingsPatch", applySettingsPatch, DEFAULT_SETTINGS, SETTINGS_PATCHES),
];

const CHAT_ITEMS: ChatItem[] = [
  { kind: "user", id: "u", createdAt: 1, text: "hi", attachments: [], steer: false },
  { kind: "assistant", id: "a", createdAt: 2, text: "He", streaming: true },
  { kind: "reasoning", id: "r", createdAt: 3, text: "", streaming: true, durationMs: null },
  { kind: "tool", id: "t", createdAt: 4, tool: "command", name: "Bash", title: "ls", status: "running", input: null, output: null, images: [], diffs: [], exitCode: null, parentId: null },
  { kind: "plan", id: "p", createdAt: 5, entries: [] },
];

const CHAT_SNAPSHOT: ChatSnapshot = { threadId: "claude:abc", agent: "claude", cwd: "/w", revision: 5, items: [], state: IDLE_CHAT_STATE };

/** Revisions as given, so a walk can hand in stale and skipped ones. */
const changed = (revision: number, change: ChatChange): ChatChanged => ({ threadId: "claude:abc", revision, change });

const chatWalks = [
  walk("chatChange", applyChatChange, CHAT_SNAPSHOT, [
    changed(5, { type: "item", item: CHAT_ITEMS[0]! }),
    changed(4, { type: "state", state: { ...IDLE_CHAT_STATE, status: "running" } }),
    changed(0, { type: "items", items: CHAT_ITEMS }),
    ...CHAT_ITEMS.map((item, index) => changed(6 + index, { type: "item", item })),
    changed(11, { type: "text", itemId: "a", text: "llo 👋" }),
    changed(12, { type: "text", itemId: "r", text: "hm" }),
    changed(13, { type: "text", itemId: "t", text: "not for tools" }),
    changed(14, { type: "text", itemId: "u", text: "nor for users" }),
    changed(15, { type: "text", itemId: "gone", text: "nobody" }),
    changed(16, { type: "output", itemId: "t", text: "file" }),
    changed(17, { type: "output", itemId: "t", text: "\nother" }),
    changed(17, { type: "output", itemId: "t", text: "twice" }),
    changed(18, { type: "output", itemId: "a", text: "not for text" }),
    changed(19, { type: "output", itemId: "gone", text: "nobody" }),
    changed(20, { type: "item", item: { kind: "assistant", id: "a", createdAt: 2, text: "Hello!", streaming: false } }),
    changed(21, { type: "item", item: { kind: "notice", id: "t", createdAt: 9, level: "warning", ends: null, text: "replaces a tool by id" } }),
    changed(30, { type: "state", state: { ...IDLE_CHAT_STATE, status: "running", turnStartedAt: 99.5, usage: { used: 10.5, max: null } } }),
    changed(31, { type: "items", items: [CHAT_ITEMS[1]!, CHAT_ITEMS[1]!, CHAT_ITEMS[3]!] }),
    changed(32, { type: "text", itemId: "a", text: " both" }),
    changed(33, { type: "item", item: { kind: "plan", id: "a", createdAt: 0, entries: [{ text: "first of two", status: "pending" }] } }),
    changed(34, { type: "items", items: [] }),
    changed(35, { type: "output", itemId: "t", text: "gone with the rest" }),
  ]),
];

const TAB_IDS = ["a", "b", "c", "d", "e", "f", "g", "h"];
const THREAD_IDS = ["t-a", "t-b", "t-c", "t-d"];
const PANE_IDS = ["left", "right", "p1", "p2", "p3", "p4", "p5", "gone"];
const SPLIT_IDS = ["s", "s1", "s2", "s3"];
const RATIOS = [0.3, 0.5, 0.7, 0, 1, 2, -1, 0.05, 0.95, 0.049, 1e300];

const thread = (id: string, threadId = `t-${id}`): Tab => ({ id, kind: "thread", threadId });
const draft = (id: string): Tab => ({ id, kind: "newThread" });

/** Three panes: `left` showing b of a, b and c beside `top` with d, above `bottom` showing the draft f after e. */
const THREE_PANES: Layout = {
  root: {
    kind: "split",
    id: "s",
    axis: "row",
    ratio: 0.4,
    first: { kind: "pane", id: "left", tabs: [thread("a"), thread("b"), draft("c")], activeTabId: "b" },
    second: {
      kind: "split",
      id: "s1",
      axis: "column",
      ratio: 0.5,
      first: { kind: "pane", id: "top", tabs: [thread("d")], activeTabId: "d" },
      second: { kind: "pane", id: "bottom", tabs: [thread("e"), draft("f")], activeTabId: "f" },
    },
  },
  activePaneId: "top",
};

/** Every edit of a small space of them, so each branch of each edit is met whatever the random walks happen on. */
function everyLayoutEdit(): LayoutEdit[] {
  const tabIds = ["a", "b", "c", "d", "e", "f", "gone"];
  const paneIds = ["left", "top", "bottom", "gone"];
  const tabs = [thread("a"), thread("d"), draft("f"), thread("x"), thread("x", "t-b"), draft("y"), draft("c"), thread("c", "t-e")];
  const edges = ["left", "right", "top", "bottom"] as const;
  return [
    ...tabs.flatMap((tab) => [null, ...paneIds].map((paneId): LayoutEdit => ({ type: "open", tab, paneId }))),
    ...tabIds.map((tabId): LayoutEdit => ({ type: "activate", tabId })),
    ...paneIds.map((paneId): LayoutEdit => ({ type: "focusPane", paneId })),
    ...tabIds.map((tabId): LayoutEdit => ({ type: "close", tabId })),
    ...tabIds.flatMap((tabId) => paneIds.flatMap((paneId) => [0, 1, 7].map((index): LayoutEdit => ({ type: "move", tabId, paneId, index })))),
    ...tabs.flatMap((tab, nth) => paneIds.flatMap((paneId, at) => [0, 1].map((turn): LayoutEdit => ({ type: "split", tab, paneId, edge: edges[(nth + at + turn * 2) % 4]!, newPaneId: turn === 0 ? "new" : "top", splitId: "s2" })))),
    ...["s", "s1"].flatMap((splitId) => RATIOS.map((ratio): LayoutEdit => ({ type: "resize", splitId, ratio }))),
    ...["left", "gone"].map((splitId): LayoutEdit => ({ type: "resize", splitId, ratio: 0.7 })),
    ...tabIds.flatMap((tabId) => ["t-a", "t-e", "t-new"].map((threadId): LayoutEdit => ({ type: "retarget", tabId, threadId }))),
  ];
}

function splitIds(node: PaneNode): string[] {
  return node.kind === "pane" ? [] : [node.id, ...splitIds(node.first), ...splitIds(node.second)];
}

/** An edit that mostly names what the layout holds and now and then something it doesn't. */
function randomLayoutEdit(layout: Layout, choices: Choices): LayoutEdit {
  const panes = layoutPanes(layout.root);
  const tabs = panes.flatMap((pane) => pane.tabs);
  const splits = splitIds(layout.root);
  const paneId = (): string => (choices.chance(0.9) ? choices.of(panes).id : choices.of(PANE_IDS));
  const tabId = (): string => (tabs.length > 0 && choices.chance(0.9) ? choices.of(tabs).id : choices.of(TAB_IDS));
  const tab = (): Tab => (choices.chance(0.6) ? thread(choices.of(TAB_IDS), choices.of(THREAD_IDS)) : draft(choices.of(TAB_IDS)));
  const kinds = ["open", "open", "open", "open", "activate", "activate", "focusPane", "close", "move", "move", "move", "split", "split", "split", "resize", "resize", "retarget"] as const;
  switch (choices.of(kinds)) {
    case "open":
      return { type: "open", tab: tab(), paneId: choices.chance(0.4) ? null : paneId() };
    case "activate":
      return { type: "activate", tabId: tabId() };
    case "focusPane":
      return { type: "focusPane", paneId: paneId() };
    case "close":
      return { type: "close", tabId: tabId() };
    case "move":
      return { type: "move", tabId: tabId(), paneId: paneId(), index: choices.below(5) };
    case "split":
      return { type: "split", tab: choices.chance(0.5) && tabs.length > 0 ? choices.of(tabs) : tab(), paneId: paneId(), edge: choices.of(["left", "right", "top", "bottom"] as const), newPaneId: choices.of(PANE_IDS), splitId: choices.of(SPLIT_IDS) };
    case "resize":
      return { type: "resize", splitId: splits.length > 0 && choices.chance(0.8) ? choices.of(splits) : choices.of(SPLIT_IDS), ratio: choices.of(RATIOS) };
    case "retarget":
      return { type: "retarget", tabId: tabId(), threadId: choices.of(THREAD_IDS) };
  }
}

/** Now and then the same change again, since each must leave on its second go what it left on its first. */
function sometimesTwice<State, Change>(choices: Choices, choose: (state: State) => Change): (state: State) => Change {
  let last: Change | undefined;
  return (state) => (last = last !== undefined && choices.chance(0.2) ? last : choose(state));
}

function layoutWalk(seed: number): ReducerWalk {
  const choices = seededChoices(seed);
  return wander("layoutEdit", applyLayoutEdit, singlePaneLayout("left", thread("a")), 30, sometimesTwice(choices, (layout) => randomLayoutEdit(layout, choices)));
}

const WORKSPACE_PATHS = ["/a", "/b", "/c", "/d", "/gone"];
const workspace = (path: string) => ({ path, name: path.slice(1), layout: singlePaneLayout(`${path}-p`, draft(`${path}-t`)) });

function randomWorkspacesChange(snapshot: WorkspacesSnapshot, choices: Choices): WorkspacesChange {
  const path = choices.of(WORKSPACE_PATHS);
  const open = snapshot.workspaces.find((candidate) => candidate.path === path);
  switch (choices.of(["activate", "activate", "move", "move", "move", "close", "edit", "edit", "edit", "edit", "edit", "edit"] as const)) {
    case "activate":
      return { type: "activate", path };
    case "move":
      return { type: "move", path, index: choices.below(6) };
    case "close":
      return { type: "close", path };
    case "edit":
      return { type: "edit", path, edit: randomLayoutEdit(open?.layout ?? singlePaneLayout("left", draft("a")), choices) };
  }
}

function workspacesWalk(seed: number): ReducerWalk {
  const choices = seededChoices(seed);
  const start: WorkspacesSnapshot = { workspaces: ["/a", "/b", "/c", "/d"].map(workspace), activePath: "/b" };
  return wander("workspacesChange", applyWorkspacesChange, start, 20, sometimesTwice(choices, (snapshot) => randomWorkspacesChange(snapshot, choices)));
}

export const reducerWalks: readonly ReducerWalk[] = [
  ...jobOutputWalks,
  ...settingsWalks,
  ...chatWalks,
  branches("layoutEdit", applyLayoutEdit, THREE_PANES, everyLayoutEdit()),
  branches("layoutEdit", applyLayoutEdit, { ...THREE_PANES, activePaneId: "bottom" }, everyLayoutEdit().filter((edit) => edit.type === "close" || edit.type === "move" || edit.type === "retarget")),
  ...[1, 2, 3].map(layoutWalk),
  workspacesWalk(11),
];

const ATTACHMENT: ChatAttachment = { name: "a.png", mediaType: "image/png", path: "/tmp/a.png" };

// Where JavaScript and Rust disagree on what whitespace is: U+FEFF is to JavaScript only, U+0085 to Rust only.
const MESSAGE_TEXTS = [
  "/compact",
  " /compact\n",
  "\t/COMPACT\r\n",
  "/Compact now",
  "/compact ",
  "﻿/compact",
  "/compact﻿",
  "/compact\u0085",
  "\u0085/compact",
  "/compact ",
  "/compact́",
  "/Kompact",
  "/review src",
  "/a:b-c_d9",
  "/x\ty",
  "/x　y",
  "/x\u0085y",
  "/x﻿y",
  "/x.y",
  "/é",
  "/",
  "//",
  "/ x",
  "hello /x",
  "x",
  "",
  "   ",
];

export const predicateCases: readonly PredicateCase[] = MESSAGE_TEXTS.flatMap((text) =>
  [[], [ATTACHMENT]].flatMap((attachments) => {
    const message = { text, attachments };
    return [
      { predicate: "isSlashCommand", message, expected: isSlashCommand(message) },
      { predicate: "isCompactCommand", message, expected: isCompactCommand(message) },
    ];
  }),
);
