import type { ChatItem, ChatRequest } from "@kosmos/contracts";
import { describe, expect, test } from "vitest";
import { collectItems } from "../src/chat/collected-items.ts";
import { turnPolicies } from "../src/chat/codex/codex-access.ts";
import { parseAppServerLine } from "../src/chat/codex/codex-app-server.ts";
import { codexAsk } from "../src/chat/codex/codex-asks.ts";
import { turnItems } from "../src/chat/codex/codex-history.ts";
import { codexChatItem, shellCommand } from "../src/chat/codex/codex-items.ts";
import { modelOption } from "../src/chat/codex/codex-options.ts";
import { turnOutcome } from "../src/chat/codex/codex-session.ts";
import { createCodexTranscript } from "../src/chat/codex/codex-transcript.ts";

const CONTEXT = { turnId: "t1", createdAt: 5, open: false };

function replay(notifications: readonly (readonly [string, Record<string, unknown>])[]): ChatItem[] {
  return collectItems((sink) => {
    const transcript = createCodexTranscript(sink, () => 1);
    for (const [method, params] of notifications) transcript.handle(method, { turnId: "t1", ...params });
  });
}

function approvalOf(request: ChatRequest | null) {
  return request?.kind === "approval" ? request : null;
}

describe("app-server lines", () => {
  test("a result and a failure are told apart by the error, not by a missing result", () => {
    expect(parseAppServerLine('{"id":3,"result":null}')).toEqual({ kind: "result", id: 3, result: null });
    expect(parseAppServerLine('{"id":3,"error":{"code":-32600,"message":"Already initialized"}}')).toEqual({ kind: "failure", id: 3, message: "Already initialized" });
  });

  test("a method with an id is Codex asking, even when the id is 0", () => {
    expect(parseAppServerLine('{"id":0,"method":"item/tool/requestUserInput","params":{"a":1}}')).toEqual({ kind: "request", id: 0, method: "item/tool/requestUserInput", params: { a: 1 } });
    expect(parseAppServerLine('{"method":"turn/completed","params":{}}')).toEqual({ kind: "notification", method: "turn/completed", params: {} });
  });

  test("anything else on stdout is ignored", () => {
    for (const line of ["", "starting up…", "[1,2]", '"text"', "{}", '{"id":null,"result":1}']) expect(parseAppServerLine(line)).toBeNull();
  });
});

describe("access modes", () => {
  test("each step loosens the sandbox or who gets asked", () => {
    expect(turnPolicies("supervised")).toEqual({ approvalPolicy: "untrusted", approvalsReviewer: "user", sandboxPolicy: { type: "readOnly", networkAccess: false } });
    expect(turnPolicies("acceptEdits")).toMatchObject({ approvalPolicy: "on-request", approvalsReviewer: "user", sandboxPolicy: { type: "workspaceWrite", writableRoots: [], networkAccess: false } });
    expect(turnPolicies("auto")).toMatchObject({ approvalPolicy: "on-request", approvalsReviewer: "auto_review", sandboxPolicy: { type: "workspaceWrite" } });
    expect(turnPolicies("full")).toEqual({ approvalPolicy: "never", approvalsReviewer: "user", sandboxPolicy: { type: "dangerFullAccess" } });
  });
});

describe("thread items", () => {
  test("a command reads as the line inside its login shell", () => {
    const item = { type: "commandExecution", id: "exec-1", command: "/bin/bash -lc 'echo hi'", status: "completed", aggregatedOutput: "hi\n", exitCode: 0, startedAtMs: 9 };
    expect(codexChatItem(item, CONTEXT)).toEqual({
      kind: "tool",
      id: "t1:exec-1",
      createdAt: 9,
      tool: "command",
      name: "shell",
      title: "echo hi",
      status: "completed",
      input: null,
      output: "hi\n",
      images: [],
      diffs: [],
      exitCode: 0,
      parentId: null,
    });
    expect(shellCommand("zsh -c 'ls'")).toBe("ls");
    expect(shellCommand(`/bin/bash -lc 'echo '\\''quoted'\\'''`)).toBe(`/bin/bash -lc 'echo '\\''quoted'\\'''`);
    expect(shellCommand("git status")).toBe("git status");
  });

  test("a declined command stays declined, and one in progress is running", () => {
    expect(codexChatItem({ type: "commandExecution", id: "a", command: "rm x", status: "declined" }, CONTEXT)).toMatchObject({ status: "declined", createdAt: 5 });
    expect(codexChatItem({ type: "commandExecution", id: "a", command: "rm x", status: "inProgress" }, CONTEXT)).toMatchObject({ status: "running" });
  });

  test("a file change is a patch only for an update", () => {
    const changes = [
      { path: "/w/new.txt", kind: { type: "add" }, diff: "hi\n" },
      { path: "/w/old.txt", kind: { type: "delete" }, diff: "bye\n" },
      { path: "/w/a.txt", kind: { type: "update", move_path: null }, diff: "@@ -1 +1 @@\n-a\n+b\n" },
    ];
    expect(codexChatItem({ type: "fileChange", id: "p", changes, status: "completed" }, CONTEXT)).toMatchObject({
      tool: "edit",
      title: "/w/new.txt, /w/old.txt, /w/a.txt",
      diffs: [
        { path: "/w/new.txt", oldText: null, newText: "hi\n", patch: null },
        { path: "/w/old.txt", oldText: "bye\n", newText: null, patch: null },
        { path: "/w/a.txt", oldText: null, newText: null, patch: "@@ -1 +1 @@\n-a\n+b\n" },
      ],
    });
  });

  test("an MCP call shows its error before its result", () => {
    const call = { type: "mcpToolCall", id: "m", server: "docs", tool: "search", status: "failed", arguments: { q: "x" }, result: null, error: { message: "timed out" } };
    expect(codexChatItem(call, CONTEXT)).toMatchObject({ tool: "mcp", name: "search", title: "docs · search", status: "failed", input: '{\n  "q": "x"\n}', output: "timed out" });
    const done = { ...call, status: "completed", error: null, result: { content: [{ type: "text", text: "one" }, { type: "image" }, { type: "text", text: "two" }] } };
    expect(codexChatItem(done, CONTEXT)).toMatchObject({ status: "completed", output: "one\ntwo" });
  });

  test("reasoning prefers its summary and times itself", () => {
    const item = { type: "reasoning", id: "r", summary: ["One", "Two"], content: ["raw"], startedAtMs: 100, completedAtMs: 350 };
    expect(codexChatItem(item, CONTEXT)).toEqual({ kind: "reasoning", id: "t1:r", createdAt: 100, text: "One\n\nTwo", streaming: false, durationMs: 250 });
    expect(codexChatItem({ type: "reasoning", id: "r", summary: [], content: ["raw"] }, CONTEXT)).toMatchObject({ text: "raw", durationMs: null });
  });

  test("a prompt gets its attachments back, and unknown kinds are left out", () => {
    const content = [{ type: "text", text: 'look\n[Attached image "a.png" is saved at: /tmp/a.png]' }, { type: "image", url: "data:image/png;base64,AAAA" }];
    expect(codexChatItem({ type: "userMessage", id: "u", content }, CONTEXT)).toEqual({
      kind: "user",
      steer: false,
      id: "t1:u",
      createdAt: 5,
      text: "look",
      attachments: [{ name: "a.png", mediaType: "image/*", path: "/tmp/a.png" }],
    });
    expect(codexChatItem({ type: "hookPrompt", id: "h", fragments: [] }, CONTEXT)).toBeNull();
    expect(codexChatItem({ id: "x" }, CONTEXT)).toBeNull();
  });
});

describe("stored turns", () => {
  test("the same item id in two turns is two items, blanks are dropped and a failure is said", () => {
    const turns = [
      { id: "t1", status: "completed", startedAt: 2, items: [{ type: "agentMessage", id: "item-1", text: "first" }, { type: "reasoning", id: "item-2", summary: [], content: [] }] },
      { id: "t2", status: "failed", error: { message: "usage limit reached" }, startedAt: null, items: [{ type: "agentMessage", id: "item-1", text: "second" }] },
    ];
    expect(turns.flatMap(turnItems)).toEqual([
      { kind: "assistant", id: "t1:item-1", createdAt: 2000, text: "first", streaming: false },
      { kind: "assistant", id: "t2:item-1", createdAt: 0, text: "second", streaming: false },
      { kind: "notice", id: "t2:failure", createdAt: 0, level: "error", ends: "failed", text: "usage limit reached" },
    ]);
  });
});

describe("a live turn", () => {
  test("the user's own prompt is not written again", () => {
    const prompt = { type: "userMessage", id: "u", content: [{ type: "text", text: "hi" }] };
    expect(replay([["item/started", { item: prompt }], ["item/completed", { item: prompt }]])).toEqual([]);
  });

  test("the whole message settles what was streamed", () => {
    const items = replay([
      ["item/started", { item: { type: "agentMessage", id: "m", text: "" } }],
      ["item/agentMessage/delta", { itemId: "m", delta: "Hel" }],
      ["item/agentMessage/delta", { itemId: "m", delta: "lo" }],
      ["item/completed", { item: { type: "agentMessage", id: "m", text: "Hello." } }],
    ]);
    expect(items).toEqual([{ kind: "assistant", id: "t1:m", createdAt: 1, text: "Hello.", streaming: false }]);
  });

  test("reasoning appears with its first word, keeps streamed text nobody summarized, and never shows empty", () => {
    const streamed = replay([
      ["item/started", { item: { type: "reasoning", id: "r", summary: [], content: [] } }],
      ["item/reasoning/summaryPartAdded", { itemId: "r", summaryIndex: 0 }],
      ["item/reasoning/summaryTextDelta", { itemId: "r", delta: "First" }],
      ["item/reasoning/summaryPartAdded", { itemId: "r", summaryIndex: 1 }],
      ["item/reasoning/summaryTextDelta", { itemId: "r", delta: "Second" }],
      ["item/completed", { item: { type: "reasoning", id: "r", summary: [], content: [] } }],
    ]);
    expect(streamed).toMatchObject([{ kind: "reasoning", text: "First\n\nSecond", streaming: false }]);
    const silent = { type: "reasoning", id: "r", summary: [], content: [] };
    expect(replay([["item/started", { item: silent }], ["item/completed", { item: silent }]])).toEqual([]);
  });

  test("output streamed for a command survives a completion that carries none", () => {
    const command = { type: "commandExecution", id: "c", command: "seq 2", status: "inProgress", aggregatedOutput: null, exitCode: null };
    const items = replay([
      ["item/started", { item: command }],
      ["item/commandExecution/outputDelta", { itemId: "c", delta: "1\n" }],
      ["item/commandExecution/outputDelta", { itemId: "c", delta: "2\n" }],
      ["item/completed", { item: { ...command, status: "completed", exitCode: 0 } }],
    ]);
    expect(items).toMatchObject([{ status: "completed", output: "1\n2\n", exitCode: 0 }]);
  });

  test("a plan is one item, replaced each time it changes", () => {
    const items = replay([
      ["turn/plan/updated", { plan: [{ step: "Read", status: "inProgress" }, { step: "Write", status: "pending" }] }],
      ["turn/plan/updated", { plan: [{ step: "Read", status: "completed" }, { step: "Write", status: "inProgress" }] }],
    ]);
    expect(items).toEqual([{ kind: "plan", id: "t1:plan", createdAt: 1, entries: [{ text: "Read", status: "completed" }, { text: "Write", status: "inProgress" }] }]);
  });

  test("a compaction is one line, running until Codex says it's done", () => {
    const compaction = { type: "contextCompaction", id: "c" };
    expect(replay([["item/started", { item: compaction }]])).toMatchObject([{ kind: "compaction", trigger: "agent", status: "stopped" }]);
    const items = replay([["item/started", { item: compaction }], ["item/completed", { item: compaction }]]);
    expect(items).toMatchObject([{ kind: "compaction", status: "completed" }]);
  });

  test("context use is the last request's tokens against the model's window", () => {
    const seen: unknown[] = [];
    const sink = { upsert: () => undefined, item: () => undefined, appendText: () => undefined, appendOutput: () => undefined, ask: () => Promise.resolve(null), withdraw: () => undefined, usage: (usage: unknown) => void seen.push(usage), cached: () => undefined, compaction: () => undefined, commands: () => undefined };
    createCodexTranscript(sink, () => 1).handle("thread/tokenUsage/updated", { tokenUsage: { total: { totalTokens: 900 }, last: { totalTokens: 400 }, modelContextWindow: 1000 } });
    expect(seen).toEqual([{ used: 400, max: 1000 }]);
  });
});

describe("what Codex asks", () => {
  test("a command approval offers only the decisions Codex will take", () => {
    const rule = { acceptWithExecpolicyAmendment: { execpolicy_amendment: ["echo", "ok"] } };
    const params = { turnId: "t1", itemId: "exec-1", command: "/bin/bash -lc 'echo ok'", availableDecisions: ["accept", rule, "cancel"] };
    const ask = codexAsk("item/commandExecution/requestApproval", params, 0)!;
    expect(ask.request).toEqual({
      kind: "approval",
      id: "request:0",
      itemId: "t1:exec-1",
      title: "Run this command?",
      detail: "echo ok",
      options: [
        { id: "allow", label: "Allow", intent: "allow" },
        { id: "rule", label: "Always allow commands starting with echo ok", intent: "allowAlways" },
        { id: "deny", label: "Deny", intent: "deny" },
      ],
    });
    expect(ask.answer({ kind: "approval", optionId: "allow" })).toEqual({ decision: "accept" });
    expect(ask.answer({ kind: "approval", optionId: "rule" })).toEqual({ decision: rule });
    expect(ask.answer({ kind: "approval", optionId: "deny" })).toEqual({ decision: "cancel" });
    expect(ask.answer({ kind: "approval", optionId: "session" })).toEqual({ decision: "cancel" });
  });

  test("without a list every decision stands, and silence cancels", () => {
    const ask = codexAsk("item/commandExecution/requestApproval", { turnId: "t1", itemId: "c", command: "ls" }, "abc")!;
    expect(approvalOf(ask.request)?.options.map((option) => option.id)).toEqual(["allow", "session", "deny"]);
    expect(ask.answer({ kind: "approval", optionId: "session" })).toEqual({ decision: "acceptForSession" });
    expect(ask.answer({ kind: "approval", optionId: "deny" })).toEqual({ decision: "decline" });
    expect(ask.answer(null)).toEqual({ decision: "cancel" });
    expect(ask.answer({ kind: "question", answers: {} })).toEqual({ decision: "cancel" });
  });

  test("a file change takes the same four decisions", () => {
    const ask = codexAsk("item/fileChange/requestApproval", { turnId: "t1", itemId: "p", reason: "outside the workspace" }, 4)!;
    expect(approvalOf(ask.request)).toMatchObject({ itemId: "t1:p", detail: "outside the workspace" });
    expect(["allow", "session", "deny", "nope"].map((optionId) => ask.answer({ kind: "approval", optionId }))).toEqual([{ decision: "accept" }, { decision: "acceptForSession" }, { decision: "decline" }, { decision: "cancel" }]);
  });

  test("granting permissions returns what was asked for, and refusing grants nothing", () => {
    const params = { turnId: "t1", itemId: "c", reason: "needs the network", permissions: { network: { enabled: true }, fileSystem: null } };
    const ask = codexAsk("item/permissions/requestApproval", params, 1)!;
    expect(approvalOf(ask.request)?.detail).toBe("needs the network\nNetwork access");
    expect(ask.answer({ kind: "approval", optionId: "allow" })).toEqual({ permissions: { network: { enabled: true } }, scope: "turn" });
    expect(ask.answer({ kind: "approval", optionId: "session" })).toEqual({ permissions: { network: { enabled: true } }, scope: "session" });
    expect(ask.answer({ kind: "approval", optionId: "deny" })).toEqual({ permissions: {}, scope: "turn" });
    expect(ask.answer(null)).toEqual({ permissions: {}, scope: "turn" });
  });

  test("a question goes out by Codex's ids and comes back the same way", () => {
    const questions = [{ id: "color", header: "Color", question: "Which?", isOther: true, isSecret: false, options: [{ label: "Red", description: "Warm" }] }, { id: "free", header: "", question: "Why?", options: null }];
    const ask = codexAsk("item/tool/requestUserInput", { turnId: "t1", itemId: "q", questions }, 2)!;
    expect(ask.request).toEqual({
      kind: "question",
      id: "request:2",
      questions: [
        { id: "color", header: "Color", question: "Which?", options: [{ label: "Red", description: "Warm" }], multiSelect: false },
        { id: "free", header: null, question: "Why?", options: [], multiSelect: false },
      ],
    });
    expect(ask.answer({ kind: "question", answers: { color: ["Red"], free: ["because"] } })).toEqual({ answers: { color: { answers: ["Red"] }, free: { answers: ["because"] } } });
    expect(ask.answer(null)).toEqual({ answers: {} });
  });

  test("an MCP server's own question is declined without the user, and unknown requests have no answer", () => {
    const ask = codexAsk("mcpServer/elicitation/request", { serverName: "docs", mode: "form" }, 3)!;
    expect(ask.request).toBeNull();
    expect(ask.answer(null)).toEqual({ action: "decline", content: null, _meta: null });
    expect(codexAsk("item/tool/call", {}, 5)).toBeNull();
    expect(codexAsk("toString", {}, 6)).toBeNull();
    expect(codexChatItem({ type: "constructor", id: "x" }, CONTEXT)).toBeNull();
  });
});

describe("how a turn ended", () => {
  test("a failure says why, from the turn first and the reported error second", () => {
    expect(turnOutcome({ status: "completed" }, "ignored")).toEqual({ status: "completed" });
    expect(turnOutcome({ status: "interrupted" }, null)).toEqual({ status: "interrupted" });
    expect(turnOutcome({ status: "failed", error: { message: "No credits", additionalDetails: "Top up." } }, "other")).toEqual({ status: "failed", error: "No credits\nTop up." });
    expect(turnOutcome({ status: "failed", error: null }, "stream disconnected")).toEqual({ status: "failed", error: "stream disconnected" });
    expect(turnOutcome({ status: "failed" }, null)).toEqual({ status: "failed", error: "Codex stopped the turn early." });
  });
});

describe("models", () => {
  test("a model offers its own efforts by name", () => {
    const model = { id: "gpt-x", model: "gpt-x", displayName: "GPT-X", description: "", isDefault: true, defaultReasoningEffort: "medium", supportedReasoningEfforts: [{ reasoningEffort: "minimal" }, { reasoningEffort: "xhigh" }, { reasoningEffort: "new" }] };
    expect(modelOption(model)).toEqual({
      id: "gpt-x",
      name: "GPT-X",
      description: null,
      efforts: [{ id: "minimal", name: "Minimal" }, { id: "xhigh", name: "Extra high" }, { id: "new", name: "new" }],
      defaultEffort: "medium",
    });
  });
});
