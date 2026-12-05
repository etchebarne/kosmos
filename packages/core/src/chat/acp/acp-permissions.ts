import type { AccessMode, ApprovalOption, ApprovalRequest, ChatResponse } from "@kosmos/contracts";
import { type Json, list, optional, record, text } from "./acp-message.ts";
import { toolCallKind } from "./acp-tool-call.ts";

/** Kinds of call that only look: never worth asking about. */
const READ_KINDS: ReadonlySet<string> = new Set(["read", "search", "think"]);
/** Kinds that change files in the workspace, which `acceptEdits` lets through. */
const EDIT_KINDS: ReadonlySet<string> = new Set(["edit", "delete", "move"]);

const INTENTS: Readonly<Record<string, ApprovalOption["intent"]>> = {
  allow_once: "allow",
  allow_always: "allowAlways",
  reject_once: "deny",
  reject_always: "deny",
};

const KIND_LABELS: Readonly<Record<string, string>> = { execute: "this command", edit: "this edit", delete: "this deletion", move: "this move", fetch: "this request" };

const CANCELLED: Json = { outcome: { outcome: "cancelled" } };

/**
 * The option to answer a permission request with under an access mode, without asking anyone; null
 * when the user has to decide. Allowing once is preferred: an agent may remember "always" for good.
 */
export function settledOption(access: AccessMode, params: Json): string | null {
  const kind = toolCallKind(record(params["toolCall"])) ?? "other";
  const allowed = READ_KINDS.has(kind) || access === "full" || (access === "acceptEdits" && EDIT_KINDS.has(kind));
  if (!allowed) return null;
  const options = list(params["options"]);
  const allow = options.find((option) => option["kind"] === "allow_once") ?? options.find((option) => option["kind"] === "allow_always");
  return optional(allow?.["optionId"]);
}

/** The agent's permission request as one the user can answer, its own options kept. */
export function approvalRequest(id: string, itemId: string | null, detail: string | null, params: Json): ApprovalRequest {
  const call = record(params["toolCall"]);
  const kind = toolCallKind(call) ?? "other";
  return {
    kind: "approval",
    id,
    itemId,
    title: `Allow ${KIND_LABELS[kind] ?? (text(call["name"]) || "this action")}?`,
    detail,
    options: list(params["options"]).flatMap(approvalOption),
  };
}

function approvalOption(option: Json): ApprovalOption[] {
  const intent = INTENTS[text(option["kind"])];
  const id = text(option["optionId"]);
  return intent && id ? [{ id, label: text(option["name"]) || id, intent }] : [];
}

export function selectedOutcome(optionId: string): Json {
  return { outcome: { outcome: "selected", optionId } };
}

/** What to tell the agent the user chose. No answer, or one that isn't among the options, cancels. */
export function permissionOutcome(request: ApprovalRequest, response: ChatResponse | null): Json {
  const chosen = response?.kind === "approval" ? request.options.find((option) => option.id === response.optionId) : undefined;
  return chosen ? selectedOutcome(chosen.id) : CANCELLED;
}

export function isDenial(request: ApprovalRequest, response: ChatResponse | null): boolean {
  return response?.kind === "approval" && request.options.some((option) => option.id === response.optionId && option.intent === "deny");
}
