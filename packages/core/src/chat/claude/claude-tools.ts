import type { FileDiff, PlanEntry, ToolKind } from "@kosmos/contracts";

export interface ToolPresentation {
  readonly tool: ToolKind;
  readonly title: string;
  readonly input: string | null;
  readonly diffs: FileDiff[];
}

type Input = Readonly<Record<string, unknown>>;

/** How one of Claude Code's tool calls reads in a conversation: what kind of work, and its one line. */
export function describeClaudeTool(name: string, input: Input): ToolPresentation {
  const describe = BUILT_IN[name];
  if (describe) return describe(input);
  const mcp = /^mcp__(.+?)__(.+)$/.exec(name);
  if (mcp) return { tool: "mcp", title: `${mcp[1]} · ${mcp[2]}`, input: prettyInput(input), diffs: [] };
  return { tool: "other", title: name, input: prettyInput(input), diffs: [] };
}

const BUILT_IN: Readonly<Record<string, (input: Input) => ToolPresentation>> = {
  Bash: (input) => ({ tool: "command", title: text(input["command"]), input: null, diffs: [] }),
  PowerShell: (input) => ({ tool: "command", title: text(input["command"]), input: null, diffs: [] }),
  Read: (input) => ({ tool: "read", title: text(input["file_path"]), input: null, diffs: [] }),
  Edit: (input) => edit(text(input["file_path"]), [{ old: input["old_string"], new: input["new_string"] }]),
  MultiEdit: (input) =>
    edit(
      text(input["file_path"]),
      list(input["edits"]).map((change) => ({ old: change["old_string"], new: change["new_string"] })),
    ),
  Write: (input) => edit(text(input["file_path"]), [{ old: null, new: input["content"] }]),
  NotebookEdit: (input) => edit(text(input["notebook_path"]), [{ old: null, new: input["new_source"] }]),
  Glob: (input) => search(text(input["pattern"]), input["path"]),
  Grep: (input) => search(text(input["pattern"]), input["path"]),
  WebSearch: (input) => ({ tool: "search", title: text(input["query"]), input: null, diffs: [] }),
  WebFetch: (input) => ({ tool: "fetch", title: text(input["url"]), input: optional(input["prompt"]), diffs: [] }),
  Agent: (input) => subagent(input),
  Task: (input) => subagent(input),
};

function edit(path: string, changes: readonly { old: unknown; new: unknown }[]): ToolPresentation {
  const diffs = changes.map((change) => ({ path, oldText: optional(change.old), newText: optional(change.new), patch: null }));
  return { tool: "edit", title: path, input: null, diffs };
}

function search(pattern: string, path: unknown): ToolPresentation {
  return { tool: "search", title: typeof path === "string" && path ? `${pattern} in ${path}` : pattern, input: null, diffs: [] };
}

function subagent(input: Input): ToolPresentation {
  return { tool: "agent", title: text(input["description"]) || "Subagent", input: optional(input["prompt"]), diffs: [] };
}

/** `TodoWrite`'s list as plan entries; null when the call isn't a to-do list. */
export function todoEntries(name: string, input: Input): PlanEntry[] | null {
  if (name !== "TodoWrite") return null;
  return list(input["todos"]).map((todo) => ({ text: text(todo["content"]), status: TODO_STATUS[text(todo["status"])] ?? "pending" }));
}

const TODO_STATUS: Readonly<Record<string, PlanEntry["status"]>> = { pending: "pending", in_progress: "inProgress", completed: "completed" };

function prettyInput(input: Input): string | null {
  return Object.keys(input).length === 0 ? null : JSON.stringify(input, null, 2);
}

function text(value: unknown): string {
  return typeof value === "string" ? value : "";
}

function optional(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

function list(value: unknown): Input[] {
  return Array.isArray(value) ? value.filter((entry): entry is Input => typeof entry === "object" && entry !== null) : [];
}
