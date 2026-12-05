import { AcpError } from "./acp-connection.ts";
import { record } from "./acp-message.ts";

/** ACP's code for a request that needs the user signed in first. */
const AUTH_REQUIRED = -32000;

/** Why a request to an agent failed, in words for the user. */
export function failureMessage(error: unknown, agentName: string): string {
  if (!(error instanceof AcpError)) return error instanceof Error ? error.message : String(error);
  const said = innermostMessage(detailedMessage(error));
  return error.code === AUTH_REQUIRED ? `Sign in to ${agentName} in Settings → Agents. (${said})` : said;
}

/** Agents answer "Internal error" and keep what actually went wrong in the error's data. */
function detailedMessage(error: AcpError): string {
  const details = record(error.data)["details"];
  return typeof details === "string" && details ? details : error.message;
}

/** Agents pass a provider's error on as JSON, sometimes JSON inside JSON; the message is at the bottom. */
export function innermostMessage(message: string): string {
  let current = message;
  for (let depth = 0; depth < 5; depth++) {
    const inner = embeddedMessage(current);
    if (inner === null) break;
    current = inner;
  }
  return current.trim();
}

function embeddedMessage(message: string): string | null {
  if (!message.trimStart().startsWith("{")) return null;
  try {
    const parsed = record(JSON.parse(message));
    const inner = record(parsed["error"])["message"] ?? parsed["message"];
    return typeof inner === "string" && inner ? inner : null;
  } catch {
    return null;
  }
}
