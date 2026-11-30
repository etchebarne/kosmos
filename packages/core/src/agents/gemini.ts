import { readFile } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import type { AgentAuth } from "@kosmos/contracts";
import { z } from "zod";
import type { Environment } from "../host/child-environment.ts";
import type { AgentDefinition } from "./definition.ts";

const NPM_PACKAGE = "@google/gemini-cli";

const SettingsSchema = z.object({
  security: z.object({ auth: z.object({ selectedType: z.string().optional() }).optional() }).optional(),
  // Before settings were nested.
  selectedAuthType: z.string().optional(),
});

const AUTH_METHODS: Readonly<Record<string, string>> = {
  "oauth-personal": "Google account",
  "gemini-api-key": "API key",
  "vertex-ai": "Vertex AI",
  "cloud-shell": "Cloud Shell",
};

export const gemini: AgentDefinition = {
  id: "gemini",
  name: "Gemini CLI",
  command: "gemini",
  npmPackage: NPM_PACKAGE,
  // Google ships no native installer. A user prefix needs no sudo and lands on Kosmos' PATH.
  installScript: `npm install --global --prefix "$HOME/.local" ${NPM_PACKAGE}`,
  binDirectories: [".local/bin"],
  // Gemini has no login command; its first launch opens the sign-in dialog. Jobs start in the home
  // folder, and without this Gemini first asks to trust all of it.
  signInArgs: ["--skip-trust"],
  checkAuth: (_, env) => checkGeminiAuth(env),
  native: {
    update: () => null,
  },
};

/**
 * Gemini may keep its token in the system keychain, out of reach. What it checks before showing
 * its sign-in dialog is whether an auth method was chosen, so Kosmos checks the same.
 */
export async function checkGeminiAuth(env: Environment): Promise<AgentAuth> {
  if (env["GEMINI_API_KEY"] || env["GOOGLE_API_KEY"]) return { status: "authenticated", account: "API key" };
  const method = await readSelectedAuthType(env);
  if (method === null) return { status: "unauthenticated", account: null };
  return { status: "authenticated", account: AUTH_METHODS[method] ?? null };
}

async function readSelectedAuthType(env: Environment): Promise<string | null> {
  const home = env["GEMINI_CLI_HOME"] || homedir();
  try {
    const text = await readFile(join(home, ".gemini", "settings.json"), "utf8");
    return parseSelectedAuthType(text);
  } catch {
    return null;
  }
}

export function parseSelectedAuthType(settingsText: string): string | null {
  try {
    const settings = SettingsSchema.parse(JSON.parse(settingsText));
    return settings.security?.auth?.selectedType ?? settings.selectedAuthType ?? null;
  } catch {
    return null;
  }
}
