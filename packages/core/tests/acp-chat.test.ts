import type { ApprovalRequest, ChatItem, ChatRequest, ChatResponse, ToolItem } from "@kosmos/contracts";
import { describe, expect, test } from "vitest";
import { modelOptions, readConfig, settingCall, withConfigOptions, withCurrent } from "../src/chat/acp/acp-config.ts";
import { AcpError, lastWords, parseMessage } from "../src/chat/acp/acp-connection.ts";
import { failureMessage } from "../src/chat/acp/acp-failure.ts";
import type { AcpFlavor } from "../src/chat/acp/acp-flavor.ts";
import { acpHistory, replayedItems } from "../src/chat/acp/acp-history.ts";
import { sessionCall } from "../src/chat/acp/acp-link.ts";
import type { Json } from "../src/chat/acp/acp-message.ts";
import { approvalRequest, isDenial, permissionOutcome, settledOption } from "../src/chat/acp/acp-permissions.ts";
import { openAcpSession, turnOutcome } from "../src/chat/acp/acp-session.ts";
import { mergeToolCall, newToolItem } from "../src/chat/acp/acp-tool-call.ts";
import { createAcpTranscript } from "../src/chat/acp/acp-transcript.ts";
import { parseGeminiModels } from "../src/chat/acp/gemini-acp.ts";
import { askingEnvironment } from "../src/chat/acp/opencode-acp.ts";
import type { SessionSink } from "../src/chat/agent-session.ts";

interface RecordingSink extends SessionSink {
  readonly items: Map<string, ChatItem>;
  readonly asked: ChatRequest[];
  readonly withdrawn: string[];
  readonly usages: unknown[];
}

function recordingSink(answer: (request: ChatRequest) => Promise<ChatResponse | null> = () => Promise.resolve(null)): RecordingSink {
  const items = new Map<string, ChatItem>();
  const asked: ChatRequest[] = [];
  const withdrawn: string[] = [];
  const usages: unknown[] = [];
  return {
    items,
    asked,
    withdrawn,
    usages,
    upsert: (item) => void items.set(item.id, item),
    item: (id) => items.get(id),
    appendText(id, text) {
      const item = items.get(id);
      if (item?.kind === "assistant" || item?.kind === "reasoning") items.set(id, { ...item, text: item.text + text });
    },
    appendOutput: () => undefined,
    ask(request) {
      asked.push(request);
      return answer(request);
    },
    withdraw: (id) => void withdrawn.push(id),
    usage: (usage) => void usages.push(usage),
    cached: () => undefined,
    compaction: () => undefined,
    commands: () => undefined,
  };
}

const chunk = (sessionUpdate: string, text: string, messageId?: string): Json => ({ sessionUpdate, content: { type: "text", text }, ...(messageId ? { messageId } : {}) });
const tool = (id = "tool:1") => newToolItem(id, 5);
const output = (text: string) => [{ type: "content", content: { type: "text", text } }];
const live = (sink: SessionSink) => createAcpTranscript(sink, { scope: "live", stored: false, now: () => 100 });
const summary = (sink: RecordingSink) => [...sink.items.values()].map((item) => (item.kind === "tool" ? `${item.title}:${item.status}` : "text" in item ? item.text : item.kind));

describe("ACP tool calls", () => {
  test("a call and its updates merge into one item, keeping what an update leaves out", () => {
    // OpenCode: the first report only names the tool, the command comes with the next.
    const started = mergeToolCall(tool(), { toolCallId: "1", name: "shell", title: "shell", kind: "execute", status: "pending", rawInput: { cwd: "/repo" } });
    expect(started).toMatchObject({ tool: "command", name: "shell", title: "shell", status: "running", input: null });
    const running = mergeToolCall(started, { toolCallId: "1", status: "in_progress", kind: "execute", title: "echo hi", rawInput: { command: "echo hi", cwd: "/repo" } });
    expect(running).toMatchObject({ title: "echo hi", status: "running", output: null, exitCode: null });
    const done = mergeToolCall(running, { toolCallId: "1", status: "completed", content: [{ type: "content", content: { type: "text", text: "hi\n" } }], rawOutput: { metadata: { exit: 0 } } });
    expect(done).toMatchObject({ tool: "command", name: "shell", title: "echo hi", status: "completed", output: "hi\n", exitCode: 0, createdAt: 5 });
  });

  test("Grok's kind and tool name are read from its own metadata, and its command from the raw input", () => {
    const meta = { "x.ai/tool": { name: "run_terminal_command", kind: "execute" } };
    const started = mergeToolCall(tool(), { toolCallId: "1", title: "run_terminal_command", rawInput: { command: "date > a.txt" }, _meta: meta });
    expect(started).toMatchObject({ tool: "command", name: "run_terminal_command", title: "date > a.txt", status: "running" });
    const titled = mergeToolCall(started, { toolCallId: "1", kind: "execute", title: "Execute `date > a.txt`", content: [{ type: "content", content: { type: "text", text: "Write the date" } }] });
    expect(titled).toMatchObject({ title: "date > a.txt", output: "Write the date" });
  });

  test("content replaces the output it reported before, and an exit code only counts once the call ended", () => {
    let item = mergeToolCall(tool(), { toolCallId: "1", kind: "execute", content: output("about to run"), rawInput: { command: "make" } });
    item = mergeToolCall(item, { toolCallId: "1", status: "in_progress", content: output(""), rawOutput: { exit_code: 0 } });
    expect(item).toMatchObject({ output: null, exitCode: null });
    item = mergeToolCall(item, { toolCallId: "1", status: "in_progress", content: output("line 1\n") });
    item = mergeToolCall(item, { toolCallId: "1", status: "failed", content: output("line 1\nline 2\n"), rawOutput: { exit_code: 2 } });
    expect(item).toMatchObject({ status: "failed", output: "line 1\nline 2\n", exitCode: 2 });
  });

  test("diff content becomes file diffs and survives a later report that only carries text", () => {
    const edited = mergeToolCall(tool(), { toolCallId: "1", kind: "edit", title: "Edit a.ts", status: "in_progress", content: [{ type: "diff", path: "/repo/a.ts", oldText: "a", newText: "b" }, { type: "diff", path: "/repo/new.ts", newText: "x" }] });
    expect(edited.tool).toBe("edit");
    expect(edited.diffs).toEqual([
      { path: "/repo/a.ts", oldText: "a", newText: "b", patch: null },
      { path: "/repo/new.ts", oldText: null, newText: "x", patch: null },
    ]);
    const done = mergeToolCall(edited, { toolCallId: "1", status: "completed", content: [{ type: "content", content: { type: "text", text: "Edited" } }] });
    expect(done).toMatchObject({ status: "completed", output: "Edited", title: "Edit a.ts" });
    expect(done.diffs).toHaveLength(2);
  });

  test("an ended call never goes back to running when the agent reports it again", () => {
    const done = mergeToolCall(tool(), { toolCallId: "1", kind: "read", title: "Read a.ts", status: "completed" });
    expect(mergeToolCall(done, { toolCallId: "1", status: "in_progress" }).status).toBe("completed");
    expect(mergeToolCall({ ...done, status: "declined" }, { toolCallId: "1", status: "failed" }).status).toBe("declined");
  });

  test("a title that only repeats the tool's name gives way to what the call works on; unknown tools keep their input", () => {
    expect(mergeToolCall(tool(), { toolCallId: "1", name: "read", title: "read", kind: "read", rawInput: { filePath: "/repo/a.ts" } })).toMatchObject({ tool: "read", title: "/repo/a.ts", input: null });
    const other = mergeToolCall(tool(), { toolCallId: "1", title: "todo", kind: "other", rawInput: { items: 2 } });
    expect(other).toMatchObject({ tool: "other", name: "todo", title: "todo", input: JSON.stringify({ items: 2 }, null, 2) });
    expect(mergeToolCall(tool(), { toolCallId: "1", title: "Delete a.ts", kind: "delete" }).tool).toBe("edit");
  });
});

describe("ACP transcript", () => {
  test("chunks run together into one item until a tool call, after which the reply starts a new one", () => {
    const sink = recordingSink();
    const transcript = live(sink);
    transcript.handle(chunk("agent_thought_chunk", "Thinking"));
    transcript.handle(chunk("agent_message_chunk", "I'll "));
    transcript.handle(chunk("agent_message_chunk", "run it."));
    transcript.handle({ sessionUpdate: "tool_call", toolCallId: "t1", kind: "execute", title: "ls", status: "pending", rawInput: { command: "ls" } });
    transcript.handle({ sessionUpdate: "tool_call_update", toolCallId: "t1", status: "completed" });
    transcript.handle(chunk("agent_message_chunk", "done"));
    expect([...sink.items.values()].map((item) => [item.id, item.kind, "text" in item ? item.text : (item as ToolItem).status, "streaming" in item ? item.streaming : null])).toEqual([
      ["live:reasoning:1", "reasoning", "Thinking", false],
      ["live:assistant:2", "assistant", "I'll run it.", false],
      ["tool:t1", "tool", "completed", null],
      ["live:assistant:3", "assistant", "done", true],
    ]);
    transcript.endTurn();
    expect(sink.items.get("live:assistant:3")).toMatchObject({ streaming: false });
    expect(sink.items.get("live:reasoning:1")).toMatchObject({ durationMs: 0 });
  });

  test("a new message id starts a new item even with nothing in between", () => {
    const sink = recordingSink();
    const transcript = live(sink);
    transcript.handle(chunk("agent_message_chunk", "one", "m1"));
    transcript.handle(chunk("agent_message_chunk", "two", "m2"));
    expect([...sink.items.values()].map((item) => (item.kind === "assistant" ? item.text : ""))).toEqual(["one", "two"]);
  });

  test("a live session ignores the user's own prompt, reports usage, and keeps one plan per turn", () => {
    const sink = recordingSink();
    const transcript = live(sink);
    transcript.handle(chunk("user_message_chunk", "hello"));
    transcript.handle({ sessionUpdate: "usage_update", used: 1200, size: 200000 });
    transcript.handle({ sessionUpdate: "plan", entries: [{ content: "Read", status: "in_progress" }, { content: "Write", status: "pending" }] });
    transcript.handle({ sessionUpdate: "plan", entries: [{ content: "Read", status: "completed" }, { content: "Write", status: "weird" }] });
    transcript.handle({ sessionUpdate: "available_commands_update", availableCommands: [] });
    expect(sink.usages).toEqual([{ used: 1200, max: 200000 }]);
    expect([...sink.items.values()]).toEqual([{ kind: "plan", id: "live:plan:1", createdAt: 100, entries: [{ text: "Read", status: "completed" }, { text: "Write", status: "pending" }] }]);
  });

  test("a call the user declined reads as declined once the agent fails it", () => {
    const sink = recordingSink();
    const transcript = live(sink);
    const itemId = transcript.toolCall({ toolCallId: "t1", kind: "execute", status: "pending", rawInput: { command: "rm -rf /" } });
    transcript.declined("t1");
    transcript.handle({ sessionUpdate: "tool_call_update", toolCallId: "t1", status: "failed" });
    expect(itemId).toBe("tool:t1");
    expect(sink.items.get(itemId)).toMatchObject({ title: "rm -rf /", status: "declined" });
  });

  test("a stored conversation comes back settled, prompts included, with their attachment lines split off", () => {
    const items = replayedItems([
      chunk("user_message_chunk", "Look at this\n"),
      chunk("user_message_chunk", '[Attached file "a.txt" is saved at: /tmp/a.txt]'),
      chunk("agent_thought_chunk", "Hm"),
      { sessionUpdate: "tool_call", toolCallId: "t1", kind: "read", title: "Read a.txt", status: "pending" },
      chunk("agent_message_chunk", "It says hi"),
      { sessionUpdate: "usage_update", used: 5, size: 10 },
      chunk("user_message_chunk", "thanks"),
    ]);
    expect(items).toEqual([
      { kind: "user", id: "history:user:1", createdAt: 0, steer: false, text: "Look at this", attachments: [{ name: "a.txt", mediaType: "application/octet-stream", path: "/tmp/a.txt" }] },
      { kind: "reasoning", id: "history:reasoning:2", createdAt: 0, text: "Hm", streaming: false, durationMs: null },
      expect.objectContaining({ kind: "tool", id: "tool:t1", status: "completed", title: "Read a.txt" }),
      { kind: "assistant", id: "history:assistant:3", createdAt: 0, text: "It says hi", streaming: false },
      { kind: "user", id: "history:user:4", createdAt: 0, steer: false, text: "thanks", attachments: [] },
    ]);
  });
});

describe("ACP permission policy", () => {
  const options = [
    { optionId: "always", kind: "allow_always", name: "Always allow" },
    { optionId: "once", kind: "allow_once", name: "Allow once" },
    { optionId: "no", kind: "reject_once", name: "Reject" },
  ];
  const asks = (kind: string | null, extra: Json = {}): Json => ({ toolCall: { toolCallId: "t1", ...(kind ? { kind } : {}), ...extra }, options });

  test("reads are always allowed, and allowing once is preferred over always", () => {
    for (const access of ["supervised", "acceptEdits", "auto", "full"] as const) {
      expect(settledOption(access, asks("read"))).toBe("once");
      expect(settledOption(access, asks("search"))).toBe("once");
    }
  });

  test("full access allows everything; accepting edits allows only changes to files", () => {
    for (const kind of ["execute", "edit", "delete", "move", "fetch", "other", null]) expect(settledOption("full", asks(kind))).toBe("once");
    for (const kind of ["edit", "delete", "move"]) expect(settledOption("acceptEdits", asks(kind))).toBe("once");
    for (const kind of ["execute", "fetch", "other", null]) expect(settledOption("acceptEdits", asks(kind))).toBeNull();
  });

  test("supervised and auto leave anything that isn't a read to the user", () => {
    for (const access of ["supervised", "auto"] as const) {
      for (const kind of ["execute", "edit", "delete", "fetch", "other", null]) expect(settledOption(access, asks(kind))).toBeNull();
    }
  });

  test("Grok's kind is found in its metadata, and a request with nothing to allow is left to the user", () => {
    expect(settledOption("acceptEdits", asks(null, { _meta: { "x.ai/tool": { kind: "edit" } } }))).toBe("once");
    expect(settledOption("full", { toolCall: { kind: "execute" }, options: [{ optionId: "always", kind: "allow_always" }] })).toBe("always");
    expect(settledOption("full", { toolCall: { kind: "execute" }, options: [{ optionId: "no", kind: "reject_once" }] })).toBeNull();
  });

  test("the agent's own options become the approval's, and the user's choice goes back by id", () => {
    const request: ApprovalRequest = approvalRequest("a1", "tool:t1", "rm x", { ...asks("execute"), options: [...options, { optionId: "never", kind: "reject_always", name: "Never" }, { optionId: "odd", kind: "something_new", name: "?" }] });
    expect(request).toEqual({
      kind: "approval",
      id: "a1",
      itemId: "tool:t1",
      title: "Allow this command?",
      detail: "rm x",
      options: [
        { id: "always", label: "Always allow", intent: "allowAlways" },
        { id: "once", label: "Allow once", intent: "allow" },
        { id: "no", label: "Reject", intent: "deny" },
        { id: "never", label: "Never", intent: "deny" },
      ],
    });
    expect(permissionOutcome(request, { kind: "approval", optionId: "once" })).toEqual({ outcome: { outcome: "selected", optionId: "once" } });
    expect(permissionOutcome(request, null)).toEqual({ outcome: { outcome: "cancelled" } });
    expect(permissionOutcome(request, { kind: "approval", optionId: "made-up" })).toEqual({ outcome: { outcome: "cancelled" } });
    expect(isDenial(request, { kind: "approval", optionId: "never" })).toBe(true);
    expect(isDenial(request, { kind: "approval", optionId: "once" })).toBe(false);
    expect(isDenial(request, null)).toBe(false);
  });
});

describe("ACP session settings", () => {
  const grokSession: Json = {
    models: {
      currentModelId: "grok-a",
      availableModels: [
        { modelId: "grok-a", name: "Grok A", description: "Best", _meta: { reasoningEfforts: [{ id: "high", label: "High", default: true }, { id: "low", label: "Low", default: false }] } },
        { modelId: "grok-b", name: "Grok B", _meta: { supportsReasoningEffort: false } },
      ],
    },
    configOptions: [
      { id: "model", category: "model", type: "select", currentValue: "grok-a", options: [{ value: "grok-a", name: "Grok A" }, { value: "grok-b", name: "Grok B" }] },
      { id: "reasoning_effort", category: "thought_level", type: "select", currentValue: "high", options: [{ value: "high", name: "High" }, { value: "low", name: "Low" }] },
    ],
  };
  const geminiSession: Json = {
    modes: { currentModeId: "default", availableModes: [{ id: "default", name: "Default" }, { id: "yolo", name: "YOLO", description: "Auto-approves all tools" }] },
    models: { currentModelId: "auto", availableModels: [{ modelId: "auto", name: "Auto", description: "Decides" }, { modelId: "flash", name: "flash" }] },
  };

  test("config options are preferred, and are what a setting is changed through", () => {
    const config = readConfig(grokSession);
    expect(config.model).toMatchObject({ optionId: "model", current: "grok-a" });
    expect(config.effort?.choices.map((choice) => choice.id)).toEqual(["high", "low"]);
    expect(config.mode).toBeNull();
    expect(settingCall("s1", "model", config.model, "grok-b")).toEqual({ method: "session/set_config_option", params: { sessionId: "s1", configId: "model", value: "grok-b" } });
    expect(settingCall("s1", "effort", config.effort, "low")).toEqual({ method: "session/set_config_option", params: { sessionId: "s1", configId: "reasoning_effort", value: "low" } });
    expect(settingCall("s1", "model", config.model, "grok-a")).toBeNull();
    expect(settingCall("s1", "model", config.model, null)).toBeNull();
    expect(settingCall("s1", "mode", config.mode, "yolo")).toBeNull();
  });

  test("an agent with only `models` and `modes` is set through the methods made for them", () => {
    const config = readConfig(geminiSession);
    expect(config.model).toMatchObject({ optionId: null, current: "auto" });
    expect(config.mode?.choices).toEqual([
      { id: "default", name: "Default", description: null },
      { id: "yolo", name: "YOLO", description: "Auto-approves all tools" },
    ]);
    expect(config.effort).toBeNull();
    expect(settingCall("s1", "model", config.model, "flash")).toEqual({ method: "session/set_model", params: { sessionId: "s1", modelId: "flash" } });
    expect(settingCall("s1", "mode", config.mode, "yolo")).toEqual({ method: "session/set_mode", params: { sessionId: "s1", modeId: "yolo" } });
    expect(settingCall("s1", "mode", withCurrent(config, "mode", "yolo").mode, "yolo")).toBeNull();
  });

  test("options sent again replace the ones before, while the older settings stay", () => {
    const grok = withConfigOptions(readConfig(grokSession), [{ id: "model", category: "model", currentValue: "grok-b", options: [{ value: "grok-b", name: "Grok B" }] }]);
    expect(grok.model?.current).toBe("grok-b");
    expect(grok.effort).toBeNull();
    const gemini = withConfigOptions(readConfig(geminiSession), []);
    expect(gemini.mode?.current).toBe("default");
    expect(withConfigOptions(readConfig(grokSession), undefined).effort?.current).toBe("high");
  });

  test("grouped select values are flattened", () => {
    const config = readConfig({ configOptions: [{ id: "model", category: "model", currentValue: "a/1", options: [{ group: "a", name: "A", options: [{ value: "a/1", name: "One" }] }, { group: "b", name: "B", options: [{ value: "b/2", name: "Two" }] }] }] });
    expect(config.model?.choices.map((choice) => choice.id)).toEqual(["a/1", "b/2"]);
  });

  test("models carry their own reasoning levels when the agent lists them, else the current model's setting", () => {
    expect(modelOptions(grokSession)).toEqual([
      { id: "grok-a", name: "Grok A", description: null, efforts: [{ id: "high", name: "High" }, { id: "low", name: "Low" }], defaultEffort: "high" },
      { id: "grok-b", name: "Grok B", description: null, efforts: [], defaultEffort: null },
    ]);
    const opencode = modelOptions({
      configOptions: [
        { id: "model", category: "model", currentValue: "b", options: [{ value: "a", name: "A" }, { value: "b", name: "B" }] },
        { id: "effort", category: "thought_level", currentValue: "default", options: [{ value: "low", name: "Low" }, { value: "default", name: "Default" }] },
      ],
    });
    expect(opencode).toEqual([
      { id: "a", name: "A", description: null, efforts: [], defaultEffort: null },
      { id: "b", name: "B", description: null, efforts: [{ id: "low", name: "Low" }, { id: "default", name: "Default" }], defaultEffort: "default" },
    ]);
    expect(modelOptions(geminiSession).map((model) => [model.id, model.description])).toEqual([["auto", "Decides"], ["flash", null]]);
    expect(modelOptions({})).toEqual([]);
  });

  test("Gemini's model listing is read line by line", () => {
    const listing = "Available Gemini Models:\n\nauto (Auto)\n  Description:   Let Gemini CLI decide\n  Context limit: 1,048,576 input tokens\n\ngemini-2.5-pro (gemini-2.5-pro)\n  Context limit: 1,048,576 input tokens\n";
    expect(parseGeminiModels(listing)).toEqual([
      { id: "auto", name: "Auto", description: "Let Gemini CLI decide", efforts: [], defaultEffort: null },
      { id: "gemini-2.5-pro", name: "gemini-2.5-pro", description: null, efforts: [], defaultEffort: null },
    ]);
    expect(parseGeminiModels("Please sign in first.")).toEqual([]);
  });

  test("OpenCode is told to ask on top of the config it was given, even a broken one", () => {
    const merged = JSON.parse(askingEnvironment({ PATH: "/bin", OPENCODE_CONFIG_CONTENT: '{"theme":"x","permission":{"bash":"allow","skill":"deny"}}' })["OPENCODE_CONFIG_CONTENT"]!);
    expect(merged).toEqual({ theme: "x", permission: { bash: "ask", skill: "deny", edit: "ask", webfetch: "ask" } });
    expect(JSON.parse(askingEnvironment({ OPENCODE_CONFIG_CONTENT: "{broken" })["OPENCODE_CONFIG_CONTENT"]!)).toEqual({ permission: { bash: "ask", edit: "ask", webfetch: "ask" } });
  });
});

describe("ACP requests and their failures", () => {
  const flavor: AcpFlavor = { agent: "grok", name: "Grok Build", args: [], sessionMeta: (access) => ({ autoMode: access === "auto" }) };
  const plain: AcpFlavor = { agent: "gemini", name: "Gemini CLI", args: [] };

  test("a session is created, loaded when the agent can, resumed otherwise, and refused clearly when neither", () => {
    expect(sessionCall({ flavor, cwd: "/repo", resume: null, access: "auto" }, {})).toEqual({ method: "session/new", params: { cwd: "/repo", mcpServers: [], _meta: { autoMode: true } } });
    expect(sessionCall({ flavor: plain, cwd: "/repo", resume: "s1", access: "full" }, { loadSession: true, sessionCapabilities: { resume: {} } })).toEqual({ method: "session/load", params: { sessionId: "s1", cwd: "/repo", mcpServers: [] } });
    expect(sessionCall({ flavor: plain, cwd: "/repo", resume: "s1", access: "full" }, { sessionCapabilities: { resume: {} } }).method).toBe("session/resume");
    expect(() => sessionCall({ flavor: plain, cwd: "/repo", resume: "s1", access: "full" }, {})).toThrow("Gemini CLI can't continue an earlier thread.");
    expect(() => sessionCall({ flavor: plain, cwd: "/repo", resume: "s1", access: "full", replay: true }, { sessionCapabilities: { resume: {} } })).toThrow("history");
  });

  test("stop reasons become outcomes", () => {
    expect(turnOutcome("end_turn", false)).toEqual({ status: "completed" });
    expect(turnOutcome("cancelled", false)).toEqual({ status: "interrupted" });
    expect(turnOutcome("end_turn", true)).toEqual({ status: "interrupted" });
    expect(turnOutcome("refusal", false)).toEqual({ status: "failed", error: "The model refused to continue." });
    expect(turnOutcome("", false).error).toContain("no reason given");
  });

  test("failures are worded for the user: sign-in, hidden details, and errors wrapped in JSON", () => {
    expect(failureMessage(new AcpError("Gemini API key is missing.", -32000), "Gemini CLI")).toBe("Sign in to Gemini CLI in Settings → Agents. (Gemini API key is missing.)");
    expect(failureMessage(new AcpError("Internal error", -32603, { details: "Cannot enable privileged approval modes in an untrusted folder." }), "Gemini CLI")).toBe("Cannot enable privileged approval modes in an untrusted folder.");
    const wrapped = JSON.stringify({ error: { message: JSON.stringify({ error: { code: 400, message: "API key not valid." } }) } });
    expect(failureMessage(new AcpError(wrapped, 400), "Gemini CLI")).toBe("API key not valid.");
    expect(failureMessage(new Error("plain"), "Gemini CLI")).toBe("plain");
  });

  test("only whole JSON objects count as messages, and stderr's last words skip the brackets", () => {
    expect(parseMessage('{"jsonrpc":"2.0","id":1,"result":{}}')).toEqual({ jsonrpc: "2.0", id: 1, result: {} });
    expect(parseMessage("Loading extensions...")).toBeNull();
    expect(parseMessage('{"half":')).toBeNull();
    expect(lastWords("Error handling request {\n  code: -32000,\n  message: 'No key',\n}\n")).toBe("message: 'No key',");
    expect(lastWords("")).toBe("");
  });
});

/**
 * A scripted agent on the real transport: it plays a stored conversation back on `session/load`,
 * asks before running its one command, and only stops a `hang` prompt when cancelled.
 */
const FAKE_AGENT = `
const send = (message) => process.stdout.write(JSON.stringify({ jsonrpc: "2.0", ...message }) + "\\n");
const update = (update, meta) => send({ method: "session/update", params: { sessionId: "s1", update, ...(meta ? { _meta: meta } : {}) } });
const says = (sessionUpdate, text) => ({ sessionUpdate, content: { type: "text", text } });
const waiting = new Map();
let hanging = null;
console.log("a banner that is not a message");
const handlers = {
  "initialize": () => ({ protocolVersion: 1, agentCapabilities: { loadSession: true, promptCapabilities: { image: true } } }),
  "session/new": () => ({ sessionId: "s1", modes: { currentModeId: "default", availableModes: [{ id: "default", name: "Default" }, { id: "yolo", name: "YOLO" }] } }),
  "session/load": () => {
    update(says("user_message_chunk", "an old prompt"));
    update(says("agent_message_chunk", "an old reply"));
    setTimeout(() => update(says("agent_message_chunk", "a late replay"), { isReplay: true }), 20);
    return {};
  },
  "session/set_mode": () => ({}),
  "session/prompt": async (params) => {
    if (params.prompt[0].text === "hang") return new Promise((resolve) => (hanging = resolve));
    update(says("agent_message_chunk", "On it."));
    update({ sessionUpdate: "tool_call", toolCallId: "t1", kind: "execute", title: "run", status: "pending", rawInput: { command: "make" } });
    const answer = await new Promise((resolve) => {
      waiting.set(7, resolve);
      send({ id: 7, method: "session/request_permission", params: { sessionId: "s1", toolCall: { toolCallId: "t1", kind: "execute" }, options: [{ optionId: "yes", kind: "allow_once", name: "Yes" }, { optionId: "no", kind: "reject_once", name: "No" }] } });
    });
    const allowed = answer.outcome.outcome === "selected" && answer.outcome.optionId === "yes";
    update({ sessionUpdate: "tool_call_update", toolCallId: "t1", status: allowed ? "completed" : "failed", content: [{ type: "content", content: { type: "text", text: JSON.stringify(answer.outcome) } }] });
    update(says("agent_message_chunk", "Finished."));
    return { stopReason: "end_turn" };
  },
};
let buffered = "";
process.stdin.on("data", async (chunk) => {
  const lines = (buffered + chunk).split("\\n");
  buffered = lines.pop();
  for (const line of lines) {
    const message = JSON.parse(line);
    if (message.method === "session/cancel") hanging?.({ stopReason: "cancelled" });
    else if (message.method) Promise.resolve(handlers[message.method](message.params)).then((result) => send({ id: message.id, result }));
    else waiting.get(message.id)?.(message.result);
  }
});
`;

describe("an ACP session against a scripted agent", () => {
  const fake: AcpFlavor = { agent: "gemini", name: "Fake", args: ["-e", FAKE_AGENT], modes: { full: "yolo" } };
  const runtime = { executable: process.execPath, env: process.env as Record<string, string> };
  const selection = { model: null, effort: null, access: "supervised" as const };
  const turn = (text: string, access: "supervised" | "full" = "supervised") => ({ text, attachments: [], selection: { ...selection, access } });

  test("resuming writes nothing of the stored conversation, then a turn streams, asks and completes", async () => {
    const sink = recordingSink((request) => Promise.resolve(request.kind === "approval" ? { kind: "approval", optionId: "yes" } : null));
    const session = await openAcpSession(fake, { runtime, cwd: process.cwd(), resume: "s1", selection, autoCompactAt: null, sink });
    try {
      expect(session.nativeId).toBe("s1");
      await new Promise((resolve) => setTimeout(resolve, 60));
      expect(sink.items.size).toBe(0);
      expect(await session.run(turn("go"))).toEqual({ status: "completed" });
      expect(summary(sink)).toEqual(["On it.", "make:completed", "Finished."]);
      expect(sink.asked).toMatchObject([{ kind: "approval", itemId: "tool:t1", detail: "make", title: "Allow this command?" }]);
      expect([...sink.items.values()].every((item) => !("streaming" in item) || !item.streaming)).toBe(true);
    } finally {
      session.close();
    }
  });

  test("full access answers the agent without asking; a denial marks the call declined", async () => {
    const sink = recordingSink((request) => Promise.resolve(request.kind === "approval" ? { kind: "approval", optionId: "no" } : null));
    const session = await openAcpSession(fake, { runtime, cwd: process.cwd(), resume: null, selection, autoCompactAt: null, sink });
    try {
      expect(await session.run(turn("go", "full"))).toEqual({ status: "completed" });
      expect(sink.asked).toEqual([]);
      expect(sink.items.get("tool:t1")).toMatchObject({ status: "completed", output: '{"outcome":"selected","optionId":"yes"}' });
      expect(await session.run(turn("go"))).toEqual({ status: "completed" });
      expect(sink.asked).toHaveLength(1);
      expect(sink.items.get("tool:t1")).toMatchObject({ status: "declined" });
    } finally {
      session.close();
    }
  });

  test("an interrupt cancels the turn, and the session takes another; a closed one says it has ended", async () => {
    const sink = recordingSink();
    const session = await openAcpSession(fake, { runtime, cwd: process.cwd(), resume: null, selection, autoCompactAt: null, sink });
    const hanging = session.run(turn("hang"));
    await new Promise((resolve) => setTimeout(resolve, 50));
    await session.interrupt();
    expect(await hanging).toEqual({ status: "interrupted" });
    const cut = session.run(turn("hang"));
    await new Promise((resolve) => setTimeout(resolve, 50));
    session.close();
    expect(await cut).toMatchObject({ status: "failed", ended: true });
    expect(await session.run(turn("go"))).toEqual({ status: "failed", error: "The session has ended.", ended: true });
  });

  test("history is the conversation the agent plays back on load", async () => {
    const { items } = await acpHistory(fake, { runtime, nativeId: "s1", cwd: process.cwd(), live: false });
    expect(items).toEqual([
      { kind: "user", id: "history:user:1", createdAt: 0, steer: false, text: "an old prompt", attachments: [] },
      { kind: "assistant", id: "history:assistant:2", createdAt: 0, text: "an old reply", streaming: false },
    ]);
  });
});
