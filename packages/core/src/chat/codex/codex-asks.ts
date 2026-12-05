import type { ApprovalOption, ApprovalRequest, ChatRequest, ChatResponse, Question, QuestionRequest } from "@kosmos/contracts";
import type { RequestId } from "./codex-app-server.ts";
import { itemId, shellCommand } from "./codex-items.ts";
import { lookup, optional, record, records, strings, text, type Wire } from "./codex-wire.ts";

/** Something Codex asks its client, as a request for the user and the way to send their answer back. */
export interface CodexAsk {
  /** Null when Kosmos answers by itself. */
  readonly request: ChatRequest | null;
  /** What to reply to Codex. A null response is a request nobody answered. */
  answer(response: ChatResponse | null): unknown;
}

const ALLOW: ApprovalOption = { id: "allow", label: "Allow", intent: "allow" };
const ALLOW_SESSION: ApprovalOption = { id: "session", label: "Always allow this session", intent: "allowAlways" };
const DENY: ApprovalOption = { id: "deny", label: "Deny", intent: "deny" };
const ALLOW_RULE_ID = "rule";

/** The answer that approves once, for a session whose access mode has already said yes. */
export const APPROVED: ChatResponse = { kind: "approval", optionId: ALLOW.id };

const DEFAULT_DECISIONS: readonly unknown[] = ["accept", "acceptForSession", "decline", "cancel"];

/** The id a server request goes by among the conversation's pending requests. */
export function requestKey(id: RequestId): string {
  return `request:${id}`;
}

/** How to put one of Codex's requests to the user; null for a request this client doesn't know. */
export function codexAsk(method: string, params: Wire, id: RequestId): CodexAsk | null {
  return lookup(ASKS, method)?.(params, requestKey(id)) ?? null;
}

const ASKS: Readonly<Record<string, (params: Wire, key: string) => CodexAsk>> = {
  "item/commandExecution/requestApproval": commandApproval,
  "item/fileChange/requestApproval": fileChangeApproval,
  "item/permissions/requestApproval": permissionsApproval,
  "item/tool/requestUserInput": userInput,
  // Kosmos has no form for an MCP server's own questions yet.
  "mcpServer/elicitation/request": () => ({ request: null, answer: () => ({ action: "decline", content: null, _meta: null }) }),
};

function approval(params: Wire, key: string, title: string, detail: string | null, options: ApprovalOption[]): ApprovalRequest {
  return { kind: "approval", id: key, itemId: itemId(text(params["turnId"]), text(params["itemId"])), title, detail, options };
}

function chosen(response: ChatResponse | null): string | null {
  return response?.kind === "approval" ? response.optionId : null;
}

function commandApproval(params: Wire, key: string): CodexAsk {
  const decisions = Array.isArray(params["availableDecisions"]) ? (params["availableDecisions"] as unknown[]) : DEFAULT_DECISIONS;
  const rule = decisions.find((decision) => "acceptWithExecpolicyAmendment" in record(decision));
  const byOption: Readonly<Record<string, unknown>> = {
    [ALLOW.id]: "accept",
    ...(decisions.includes("acceptForSession") ? { [ALLOW_SESSION.id]: "acceptForSession" } : {}),
    ...(rule ? { [ALLOW_RULE_ID]: rule } : {}),
    // Without a way to refuse one command, refusing ends the turn.
    [DENY.id]: decisions.includes("decline") ? "decline" : "cancel",
  };
  const options = [ALLOW, ALLOW_SESSION, ruleOption(rule), DENY].filter((option): option is ApprovalOption => option !== null && Object.hasOwn(byOption, option.id));
  const title = params["networkApprovalContext"] ? "Allow network access?" : "Run this command?";
  const detail = shellCommand(text(params["command"])) || optional(params["reason"]);
  return {
    request: approval(params, key, title, detail, options),
    answer: (response) => ({ decision: lookup(byOption, chosen(response) ?? "") ?? "cancel" }),
  };
}

/** Unlike the session's allowance, this one is written to Codex's rules and outlives the thread. */
function ruleOption(rule: unknown): ApprovalOption | null {
  const prefix = strings(record(record(rule)["acceptWithExecpolicyAmendment"])["execpolicy_amendment"]).join(" ");
  return prefix ? { id: ALLOW_RULE_ID, label: `Always allow commands starting with ${prefix}`, intent: "allowAlways" } : null;
}

const FILE_CHANGE_DECISIONS: Readonly<Record<string, string>> = { [ALLOW.id]: "accept", [ALLOW_SESSION.id]: "acceptForSession", [DENY.id]: "decline" };

function fileChangeApproval(params: Wire, key: string): CodexAsk {
  const detail = optional(params["reason"]) ?? optional(params["grantRoot"]);
  return {
    request: approval(params, key, "Apply these changes?", detail, [ALLOW, ALLOW_SESSION, DENY]),
    answer: (response) => ({ decision: lookup(FILE_CHANGE_DECISIONS, chosen(response) ?? "") ?? "cancel" }),
  };
}

function permissionsApproval(params: Wire, key: string): CodexAsk {
  const asked = record(params["permissions"]);
  const granted = Object.fromEntries(Object.entries(asked).filter(([, value]) => value !== null));
  const grants: Readonly<Record<string, unknown>> = {
    [ALLOW.id]: { permissions: granted, scope: "turn" },
    [ALLOW_SESSION.id]: { permissions: granted, scope: "session" },
  };
  return {
    request: approval(params, key, "Grant more access?", permissionsDetail(params, asked), [ALLOW, ALLOW_SESSION, DENY]),
    answer: (response) => lookup(grants, chosen(response) ?? "") ?? { permissions: {}, scope: "turn" },
  };
}

function permissionsDetail(params: Wire, asked: Wire): string | null {
  const files = record(asked["fileSystem"]);
  const lines = [
    optional(params["reason"]),
    record(asked["network"])["enabled"] === true ? "Network access" : null,
    ...strings(files["read"]).map((path) => `Read ${path}`),
    ...strings(files["write"]).map((path) => `Write ${path}`),
  ].filter((line): line is string => Boolean(line));
  return lines.length === 0 ? null : lines.join("\n");
}

function userInput(params: Wire, key: string): CodexAsk {
  const request: QuestionRequest = { kind: "question", id: key, questions: records(params["questions"]).map(question) };
  return { request, answer: (response) => ({ answers: response?.kind === "question" ? questionAnswers(response.answers) : {} }) };
}

function question(asked: Wire): Question {
  return {
    id: text(asked["id"]),
    header: optional(asked["header"]) || null,
    question: text(asked["question"]),
    options: records(asked["options"]).map((option) => ({ label: text(option["label"]), description: optional(option["description"]) || null })),
    multiSelect: false,
  };
}

function questionAnswers(answers: Readonly<Record<string, string[]>>): Record<string, { answers: string[] }> {
  return Object.fromEntries(Object.entries(answers).map(([id, chosenLabels]) => [id, { answers: chosenLabels }]));
}
