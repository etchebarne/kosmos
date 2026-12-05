import type { AccessMode } from "@kosmos/contracts";

export interface TurnPolicies {
  /** When Codex stops to ask: before anything it doesn't know to be safe, when the sandbox refuses, or never. */
  readonly approvalPolicy: "untrusted" | "on-request" | "never";
  /** Who answers: the user, or Codex's own reviewing agent. */
  readonly approvalsReviewer: "user" | "auto_review";
  readonly sandboxPolicy: SandboxPolicy;
}

type SandboxPolicy =
  | { readonly type: "readOnly"; readonly networkAccess: boolean }
  | { readonly type: "workspaceWrite"; readonly writableRoots: readonly string[]; readonly networkAccess: boolean; readonly excludeTmpdirEnvVar: boolean; readonly excludeSlashTmp: boolean }
  | { readonly type: "dangerFullAccess" };

const READ_ONLY: SandboxPolicy = { type: "readOnly", networkAccess: false };
/** The turn's folder is always writable in this sandbox; no other root is added. */
const WORKSPACE_WRITE: SandboxPolicy = { type: "workspaceWrite", writableRoots: [], networkAccess: false, excludeTmpdirEnvVar: false, excludeSlashTmp: false };

const POLICIES: Readonly<Record<AccessMode, TurnPolicies>> = {
  supervised: { approvalPolicy: "untrusted", approvalsReviewer: "user", sandboxPolicy: READ_ONLY },
  acceptEdits: { approvalPolicy: "on-request", approvalsReviewer: "user", sandboxPolicy: WORKSPACE_WRITE },
  auto: { approvalPolicy: "on-request", approvalsReviewer: "auto_review", sandboxPolicy: WORKSPACE_WRITE },
  full: { approvalPolicy: "never", approvalsReviewer: "user", sandboxPolicy: { type: "dangerFullAccess" } },
};

/** What an access mode means to Codex, which takes it as an approval policy and a sandbox on every turn. */
export function turnPolicies(access: AccessMode): TurnPolicies {
  return POLICIES[access];
}
