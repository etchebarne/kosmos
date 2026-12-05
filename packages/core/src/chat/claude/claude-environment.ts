import type { Environment } from "../../host/child-environment.ts";

/**
 * What a running Claude Code session leaves in its children's environment. Kosmos started from one
 * (a terminal inside Claude Code) must not pass them on, or the Claude it starts would act as part
 * of that session.
 */
const SESSION_VARIABLES = [
  "CLAUDECODE",
  "CLAUDE_CODE_SESSION_ID",
  "CLAUDE_CODE_HOST_SESSION_ID",
  "CLAUDE_CODE_CHILD_SESSION",
  "CLAUDE_CODE_SESSION_ATTENDED",
  "CLAUDE_CODE_MESSAGING_SOCKET",
  "CLAUDE_CODE_MESSAGING_TOKEN",
  "CLAUDE_CODE_EXECPATH",
  "CLAUDE_CODE_ENTRYPOINT",
  "CLAUDE_CODE_DESKTOP_APP_VERSION",
  "CLAUDE_EFFORT",
  "CLAUDE_PID",
  "CLAUDE_AGENT_SDK_VERSION",
];

export function claudeEnvironment(env: Environment): Record<string, string> {
  return Object.fromEntries(Object.entries(env).filter(([key]) => !SESSION_VARIABLES.includes(key)));
}
