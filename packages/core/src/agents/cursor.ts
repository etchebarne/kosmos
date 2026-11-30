import type { AgentAuth } from "@kosmos/contracts";
import { z } from "zod";
import { fetchText } from "../host/fetch-text.ts";
import type { CommandOutput } from "../host/run-command.ts";
import { commandAuthCheck, isInconclusive, UNKNOWN_AUTH } from "./auth-check.ts";
import type { AgentDefinition } from "./definition.ts";

const INSTALLER = "https://cursor.com/install";
// The installer pins the release it downloads: `…/cursor-agent/versions/2026.11.22-e9042b2`.
const PINNED_RELEASE = /cursor-agent\/versions\/(\d+\.\d+\.\d+)/;

const StatusSchema = z.object({
  status: z.string(),
  userInfo: z.object({ email: z.string().optional() }).nullish(),
});

export const cursor: AgentDefinition = {
  id: "cursor",
  name: "Cursor CLI",
  // Not `agent`: Grok's installer links a binary of that name too, so it can't identify Cursor.
  command: "cursor-agent",
  npmPackage: null,
  installScript: `curl -fsS ${INSTALLER} | bash`,
  binDirectories: [".local/bin"],
  signInArgs: ["login"],
  checkAuth: commandAuthCheck(["status", "--format", "json"], parseCursorAuthStatus),
  native: {
    update: (realPath) =>
      realPath.includes("/cursor-agent/versions/") ? { executable: "cursor-agent", args: ["update"] } : null,
    latestVersion: latestCursorRelease,
  },
};

/** A partial login (no refresh token) can't run anything, so it counts as signed out. */
export function parseCursorAuthStatus(output: CommandOutput): AgentAuth {
  if (isInconclusive(output) || output.exitCode !== 0) return UNKNOWN_AUTH;
  try {
    const { status, userInfo } = StatusSchema.parse(JSON.parse(output.stdout));
    if (status === "authenticated") return { status: "authenticated", account: userInfo?.email ?? null };
    if (status === "unauthenticated" || status === "partially-authenticated") {
      return { status: "unauthenticated", account: null };
    }
    return UNKNOWN_AUTH;
  } catch {
    return UNKNOWN_AUTH;
  }
}

async function latestCursorRelease(): Promise<string | null> {
  const script = await fetchText(INSTALLER, 4_000);
  return script === null ? null : (PINNED_RELEASE.exec(script)?.[1] ?? null);
}
