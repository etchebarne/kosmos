import type {
  AgentChatOptions,
  AgentJob,
  AgentStatus,
  ChatAttachment,
  ChatItem,
  ChatRequest,
  ChatSnapshot,
  ChatState,
  Layout,
  LayoutEdit,
  ProviderUsage,
  Settings,
  SettingsPatch,
  ThreadSummary,
  WorkspacesChange,
  WorkspacesSnapshot,
} from "../../src/index.ts";
import { DEFAULT_SETTINGS, IDLE_CHAT_STATE } from "../../src/index.ts";

/**
 * Values as the server emits them and as a client may send them, for every shape on the wire. Each
 * nullable field appears both null and set, each union in every variant, and each number that need
 * not be whole appears with a fraction, so a mirror that gets any of those wrong fails on one.
 */

const runningJob: AgentJob = { id: "job-1", kind: "signIn", command: "claude /login", phase: "running", exitCode: null, output: "Opening browser…\r\n", outputStart: 4096 };
const failedJob: AgentJob = { id: "job-2", kind: "install", command: "npm i -g @openai/codex", phase: "failed", exitCode: -1, output: "", outputStart: 0 };

const readyAgent: AgentStatus = {
  id: "claude",
  name: "Claude Code",
  readiness: "ready",
  checking: false,
  installed: true,
  version: "2.1.0",
  channel: "native",
  auth: { status: "authenticated", account: "someone@example.com" },
  update: { latestVersion: "2.2.0", command: "claude update", automatic: true },
  message: "Update available",
  job: runningJob,
};
const missingAgent: AgentStatus = {
  id: "grok",
  name: "Grok",
  readiness: "install",
  checking: true,
  installed: false,
  version: null,
  channel: null,
  auth: { status: "unknown", account: null },
  update: null,
  message: null,
  job: null,
};

const attachment: ChatAttachment = { name: "shot.png", mediaType: "image/png", path: "/tmp/kosmos/shot.png" };

const chatOptions: AgentChatOptions = {
  agent: "codex",
  models: [
    { id: "gpt-5", name: "GPT-5", description: "The big one", efforts: [{ id: "high", name: "High" }], defaultEffort: "high" },
    { id: "mini", name: "Mini", description: null, efforts: [], defaultEffort: null },
  ],
  defaultModel: "gpt-5",
  accessModes: ["supervised", "acceptEdits", "auto", "full"],
  images: true,
};

const items: ChatItem[] = [
  { kind: "user", id: "u1", createdAt: 1765238400000.5, text: "hello", attachments: [attachment], steer: false },
  { kind: "user", id: "u2", createdAt: 0, text: "", attachments: [], steer: true },
  { kind: "assistant", id: "a1", createdAt: 1765238400123, text: "Hi — “there” 👋", streaming: true },
  { kind: "reasoning", id: "r1", createdAt: 1.5, text: "thinking", streaming: false, durationMs: 1234.5 },
  { kind: "reasoning", id: "r2", createdAt: 2, text: "", streaming: true, durationMs: null },
  {
    kind: "tool",
    id: "t1",
    createdAt: 3,
    tool: "edit",
    name: "apply_patch",
    title: "src/main.rs",
    status: "completed",
    input: "{}",
    output: "ok",
    images: ["/home/someone/.kosmos/tool-images/ab12.png", "shots/after.png"],
    diffs: [
      { path: "src/main.rs", oldText: "a", newText: "b", patch: null },
      { path: "src/lib.rs", oldText: null, newText: null, patch: "@@ -1 +1 @@" },
    ],
    exitCode: 0.5,
    parentId: "t0",
  },
  { kind: "tool", id: "t2", createdAt: 4, tool: "mcp", name: "x", title: "y", status: "declined", input: null, output: null, images: [], diffs: [], exitCode: null, parentId: null },
  { kind: "plan", id: "p1", createdAt: 5, entries: [{ text: "one", status: "pending" }, { text: "two", status: "inProgress" }, { text: "three", status: "completed" }] },
  { kind: "notice", id: "n1", createdAt: 6, level: "error", ends: "failed", text: "It broke" },
  { kind: "notice", id: "n2", createdAt: 7, level: "info", ends: null, text: "fyi" },
  { kind: "compaction", id: "c1", createdAt: 8, trigger: "idle", status: "completed", before: 210000.5, after: 9000, detail: null },
  { kind: "compaction", id: "c2", createdAt: 9, trigger: "user", status: "stopped", before: null, after: null, detail: "Stopped by the user" },
];

const requests: ChatRequest[] = [
  { kind: "approval", id: "q1", itemId: "t1", title: "Run a command", detail: "rm -rf build", options: [{ id: "y", label: "Allow", intent: "allow" }, { id: "a", label: "Always", intent: "allowAlways" }, { id: "n", label: "Deny", intent: "deny" }] },
  { kind: "approval", id: "q2", itemId: null, title: "Go on?", detail: null, options: [] },
  {
    kind: "question",
    id: "q3",
    questions: [
      { id: "k1", header: "Color", question: "Which?", options: [{ label: "Red", description: "Warm" }, { label: "Blue", description: null }], multiSelect: true },
      { id: "k2", header: null, question: "Sure?", options: [], multiSelect: false },
    ],
  },
];

const busyState: ChatState = {
  status: "running",
  turnStartedAt: 1765238400000.25,
  requests,
  queued: [{ id: "m1", text: "later", attachments: [attachment] }],
  steering: [{ id: "m2", text: "now", attachments: [] }],
  queueHeld: true,
  elsewhere: true,
  compacting: true,
  usage: { used: 120000.5, max: 200000 },
  cacheExpiresAt: 1765238700000.75,
};
const unmeteredState: ChatState = { ...IDLE_CHAT_STATE, usage: { used: 12, max: null } };

const snapshot: ChatSnapshot = { threadId: "claude:abc", agent: "claude", cwd: "/home/someone/project", revision: 42, items, state: busyState };

const layout: Layout = {
  root: {
    kind: "split",
    id: "s1",
    axis: "row",
    ratio: 0.35,
    first: { kind: "pane", id: "p1", tabs: [{ id: "a", kind: "thread", threadId: "claude:abc" }, { id: "b", kind: "newThread" }], activeTabId: "b" },
    second: {
      kind: "split",
      id: "s2",
      axis: "column",
      ratio: 0.5,
      first: { kind: "pane", id: "p2", tabs: [], activeTabId: null },
      second: { kind: "pane", id: "p3", tabs: [{ id: "c", kind: "newThread" }], activeTabId: "c" },
    },
  },
  activePaneId: "p1",
};

const layoutEdits: LayoutEdit[] = [
  { type: "open", tab: { id: "a", kind: "thread", threadId: "claude:abc" }, paneId: "p1" },
  { type: "open", tab: { id: "b", kind: "newThread" }, paneId: null },
  { type: "activate", tabId: "a" },
  { type: "focusPane", paneId: "p1" },
  { type: "close", tabId: "a" },
  { type: "move", tabId: "a", paneId: "p2", index: 3 },
  { type: "split", tab: { id: "b", kind: "newThread" }, paneId: "p1", edge: "bottom", newPaneId: "p9", splitId: "s9" },
  { type: "resize", splitId: "s1", ratio: 0.625 },
  { type: "resize", splitId: "s1", ratio: -3 },
  { type: "retarget", tabId: "b", threadId: "codex:xyz" },
];

const workspaces: WorkspacesSnapshot = {
  workspaces: [{ path: "/home/someone/project", name: "project", layout }],
  activePath: "/home/someone/project",
};

const workspacesChanges: WorkspacesChange[] = [
  { type: "activate", path: "/a" },
  { type: "move", path: "/a", index: 2 },
  { type: "close", path: "/a" },
  ...layoutEdits.map((edit): WorkspacesChange => ({ type: "edit", path: "/a", edit })),
];

const customSettings: Settings = {
  appearance: {
    scheme: "system",
    light: { background: "#ffffff", accent: "#0055ff", surface: "#f0f0f0", text: "#111111", border: "#cccccc" },
    dark: { background: "#000000", accent: "#88aaff", surface: null, text: null, border: null },
    font: "geist",
    corners: "round",
    surfaces: "flat",
  },
  usage: { pickedWindows: { claude: 300, codex: 10080 }, spotlight: "codex" },
  chat: { agent: "codex", access: "acceptEdits", models: { claude: "opus", grok: "grok-4" }, efforts: { codex: "high" }, followUp: "queue", idleCompaction: "beforeCacheExpires", autoCompactAt: 150000 },
};

const settingsPatches: SettingsPatch[] = [
  {},
  { appearance: {} },
  { appearance: { scheme: "light" }, usage: { spotlight: null }, chat: { autoCompactAt: null } },
  { usage: { spotlight: "gemini", pickedWindows: { opencode: 43200 } }, chat: { autoCompactAt: 100000, models: {}, efforts: { claude: "max" } } },
  { appearance: customSettings.appearance, usage: customSettings.usage, chat: customSettings.chat },
];

const thread: ThreadSummary = {
  id: "claude:abc",
  agent: "claude",
  nativeId: "abc",
  title: "Fix the build",
  cwd: "/home/someone/project/packages/core",
  branch: "main",
  project: { path: "/home/someone/project", name: "project" },
  createdAt: 1765238400000.5,
  updatedAt: 1765238500000,
  settled: false,
  running: "here",
};
const looseThread: ThreadSummary = { ...thread, id: "codex:1", agent: "codex", branch: null, project: null, settled: true, running: null };

const usage: ProviderUsage = {
  provider: "claude",
  status: "ok",
  windows: [
    { usedPercent: 12.5, windowMinutes: 300, resetsAt: 1765238400000.5, forecast: { projectedPercent: 80.25, exhaustsAt: null } },
    { usedPercent: 100, windowMinutes: 10080, resetsAt: null, forecast: { projectedPercent: 100, exhaustsAt: 1765238400001.5 } },
    { usedPercent: 0, windowMinutes: 43200, resetsAt: null, forecast: null },
  ],
  plan: "max_20x",
  error: null,
  failureKind: null,
  updatedAt: 1765238400000.5,
};
const failedUsage: ProviderUsage = { provider: "opencode", status: "error", windows: [], plan: null, error: "Sign in again", failureKind: "stale-token", updatedAt: null };

/** By the schema's exported name, without `Schema`. Enums need none: every literal of theirs is taken from the schema. */
export const schemaSamples: Readonly<Record<string, readonly unknown[]>> = {
  AgentAuth: [readyAgent.auth, missingAgent.auth],
  AgentUpdate: [readyAgent.update, { latestVersion: "1", command: null, automatic: false }],
  AgentJob: [runningJob, failedJob],
  AgentStatus: [readyAgent, missingAgent],
  AgentJobOutput: [{ agentId: "gemini", jobId: "job-1", offset: 4115, data: "done 👍\n" }],
  ChatAttachment: [attachment],
  TurnSelection: [{ model: "opus", effort: "high", access: "auto" }, { model: null, effort: null, access: "supervised" }],
  SlashCommand: [{ name: "compact", description: "Summarize", argumentHint: "" }],
  EffortOption: [{ id: "high", name: "High" }],
  ModelOption: chatOptions.models,
  AgentChatOptions: [chatOptions, { agent: "gemini", models: [], defaultModel: null, accessModes: [], images: false }],
  UserItem: items.filter((item) => item.kind === "user"),
  AssistantItem: items.filter((item) => item.kind === "assistant"),
  ReasoningItem: items.filter((item) => item.kind === "reasoning"),
  FileDiff: items.flatMap((item) => (item.kind === "tool" ? item.diffs : [])),
  ToolItem: items.filter((item) => item.kind === "tool"),
  PlanEntry: [{ text: "one", status: "inProgress" }],
  PlanItem: items.filter((item) => item.kind === "plan"),
  NoticeItem: items.filter((item) => item.kind === "notice"),
  CompactionItem: items.filter((item) => item.kind === "compaction"),
  ChatItem: items,
  ApprovalOption: [{ id: "a", label: "Always", intent: "allowAlways" }],
  ApprovalRequest: requests.filter((request) => request.kind === "approval"),
  Question: requests.flatMap((request) => (request.kind === "question" ? request.questions : [])),
  QuestionRequest: requests.filter((request) => request.kind === "question"),
  ChatRequest: requests,
  ChatResponse: [{ kind: "approval", optionId: "y" }, { kind: "question", answers: { k1: ["Red", "Blue"], k2: [] } }, { kind: "question", answers: {} }],
  ChatUsage: [busyState.usage, unmeteredState.usage],
  QueuedMessage: busyState.queued,
  ChatState: [IDLE_CHAT_STATE, busyState, unmeteredState],
  ChatSnapshot: [snapshot, { ...snapshot, revision: 0, items: [], state: IDLE_CHAT_STATE }],
  ChatChange: [
    ...items.map((item) => ({ type: "item", item })),
    { type: "text", itemId: "a1", text: " more" },
    { type: "output", itemId: "t1", text: "line\n" },
    { type: "state", state: busyState },
    { type: "items", items },
    { type: "items", items: [] },
  ],
  ChatChanged: [{ threadId: "claude:abc", revision: 43, change: { type: "text", itemId: "a1", text: "!" } }],
  FolderListing: [
    { path: "/home/someone", parent: "/home", folders: [{ name: "project", path: "/home/someone/project" }] },
    { path: "/", parent: null, folders: [] },
  ],
  Branches: [{ current: "main", branches: ["main", "feature/x"] }, { current: null, branches: [] }],
  Tab: [{ id: "a", kind: "thread", threadId: "claude:abc" }, { id: "b", kind: "newThread" }],
  Pane: [layout.root.kind === "split" ? layout.root.first : layout.root, { kind: "pane", id: "p", tabs: [], activeTabId: null }],
  PaneNode: [layout.root, { kind: "pane", id: "p", tabs: [], activeTabId: null }],
  Layout: [layout],
  LayoutEdit: layoutEdits,
  OnboardingState: [{ completed: true }, { completed: false }],
  ServerInfo: [{ version: "0.1.0", startedAt: "2026-12-09T10:00:00.000Z" }],
  ServerRuntime: [{ pid: 4242, port: 51234, token: "s3cret", build: "abc123" }],
  HexColor: ["#0a1b2c"],
  ThemeColors: [customSettings.appearance.light, customSettings.appearance.dark],
  Appearance: [customSettings.appearance],
  UsageSettings: [customSettings.usage, DEFAULT_SETTINGS.usage],
  ChatSettings: [customSettings.chat, DEFAULT_SETTINGS.chat],
  Settings: [DEFAULT_SETTINGS, customSettings],
  SettingsPatch: settingsPatches,
  ThreadProject: [thread.project],
  ThreadSummary: [thread, looseThread],
  ThreadsSnapshot: [{ threads: [thread, looseThread], scanning: true }, { threads: [], scanning: false }],
  UsageWindow: [{ usedPercent: 12.5, windowMinutes: 300, resetsAt: 1765238400000.5 }, { usedPercent: 0, windowMinutes: 10080, resetsAt: null }],
  UsageForecast: [{ projectedPercent: 80.25, exhaustsAt: null }, { projectedPercent: 100, exhaustsAt: 1765238400001.5 }],
  ForecastedWindow: usage.windows,
  ProviderUsage: [usage, failedUsage],
  UsageSnapshot: [{ providers: [usage, failedUsage], refreshing: true }, { providers: [], refreshing: false }],
  Workspace: workspaces.workspaces,
  WorkspacesSnapshot: [workspaces, { workspaces: [], activePath: null }],
  WorkspacesChange: workspacesChanges,
};

const message = { text: "/review src", attachments: [attachment], selection: { model: "opus", effort: null, access: "full" } };
const agentParams = [{ agentId: "claude" }, { agentId: "opencode" }];
const nothing = [{}];

/** What a client may send to each method, and what the server may answer. */
export const methodSamples: Readonly<Record<string, { readonly params: readonly unknown[]; readonly results: readonly unknown[] }>> = {
  "server.info": { params: nothing, results: schemaSamples.ServerInfo! },
  "agents.list": { params: nothing, results: [[readyAgent, missingAgent], []] },
  "agents.refresh": { params: nothing, results: nothing },
  "agents.install": { params: agentParams, results: [runningJob] },
  "agents.update": { params: agentParams, results: [failedJob] },
  "agents.signIn": { params: agentParams, results: [runningJob] },
  "agents.cancelJob": { params: agentParams, results: nothing },
  "agents.writeJobInput": { params: [{ agentId: "claude", data: "y\r" }], results: nothing },
  "agents.resizeJob": { params: [{ agentId: "claude", cols: 120, rows: 32 }], results: nothing },
  "onboarding.state": { params: nothing, results: [{ completed: false }] },
  "onboarding.complete": { params: nothing, results: [{ completed: true }] },
  "settings.get": { params: nothing, results: [DEFAULT_SETTINGS] },
  "settings.update": { params: settingsPatches, results: [customSettings] },
  "usage.get": { params: nothing, results: schemaSamples.UsageSnapshot! },
  "usage.refresh": { params: [{ force: true }], results: nothing },
  "usage.watch": { params: [{ watching: false }], results: nothing },
  "threads.get": { params: nothing, results: schemaSamples.ThreadsSnapshot! },
  "threads.refresh": { params: nothing, results: nothing },
  "threads.settle": { params: [{ id: "claude:abc", settled: true }], results: nothing },
  "chat.options": { params: agentParams, results: schemaSamples.AgentChatOptions! },
  "chat.commands": { params: [{ agentId: "claude", cwd: "/home/someone/project" }], results: [{ commands: schemaSamples.SlashCommand }, { commands: [] }] },
  "chat.open": { params: [{ threadId: "claude:abc" }], results: schemaSamples.ChatSnapshot! },
  "chat.start": { params: [{ ...message, agentId: "claude", cwd: "/home/someone/project" }], results: [{ threadId: "claude:abc" }] },
  "chat.send": { params: [{ ...message, threadId: "claude:abc", followUp: "queue", compactFirst: true }], results: nothing },
  "chat.interrupt": { params: [{ threadId: "claude:abc" }], results: nothing },
  "chat.respond": { params: schemaSamples.ChatResponse!.map((response) => ({ threadId: "claude:abc", requestId: "q1", response })), results: nothing },
  "chat.unqueue": { params: [{ threadId: "claude:abc", messageId: "m1" }], results: nothing },
  "chat.sendNow": { params: [{ threadId: "claude:abc", messageId: "m1" }], results: nothing },
  "chat.resume": { params: [{ threadId: "claude:abc" }], results: nothing },
  "attachments.save": { params: [{ name: "paste.png", mediaType: "image/png", data: "aGVsbG8=" }], results: [attachment] },
  "chat.image": { params: [{ threadId: "claude:abc", source: "shots/after.png" }], results: [{ mediaType: "image/png", data: "aGVsbG8=" }] },
  "workspaces.get": { params: nothing, results: schemaSamples.WorkspacesSnapshot! },
  "workspaces.open": { params: [{ path: "/home/someone/project" }], results: workspaces.workspaces },
  "workspaces.change": { params: workspacesChanges.map((change) => ({ change })), results: nothing },
  "folders.list": { params: [{ path: null }, { path: "/home" }], results: schemaSamples.FolderListing! },
  "branches.list": { params: [{ cwd: "/home/someone/project" }], results: schemaSamples.Branches! },
  "branches.switch": { params: [{ cwd: "/home/someone/project", branch: "feature/x" }], results: schemaSamples.Branches! },
};

/** What the server may push with each event. */
export const eventSamples: Readonly<Record<string, readonly unknown[]>> = {
  "agent.updated": schemaSamples.AgentStatus!,
  "agent.jobOutput": schemaSamples.AgentJobOutput!,
  "settings.changed": schemaSamples.Settings!,
  "usage.changed": schemaSamples.UsageSnapshot!,
  "threads.changed": schemaSamples.ThreadsSnapshot!,
  "chat.changed": schemaSamples.ChatChange!.map((change, index) => ({ threadId: "claude:abc", revision: index + 1, change })),
  "chat.commandsChanged": [{ agentId: "claude", cwd: "/home/someone/project", commands: schemaSamples.SlashCommand }],
  "workspaces.changed": schemaSamples.WorkspacesSnapshot!,
};
