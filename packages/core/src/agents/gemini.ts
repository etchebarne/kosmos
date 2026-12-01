import { access, readFile } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import type { AgentAuth } from "@kosmos/contracts";
import { z } from "zod";
import type { Environment } from "../host/child-environment.ts";
import { hasKeychainEntry, type KeychainEntry, type KeychainLookup } from "../host/keychain.ts";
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

/** Where Gemini saves the credential each sign-in method needs, for the methods it saves one. */
const STORED_CREDENTIALS: Readonly<Record<string, StoredCredential>> = {
  "oauth-personal": { file: "oauth_creds.json", keychain: { service: "gemini-cli-oauth", account: "main-account" } },
  "gemini-api-key": { file: null, keychain: { service: "gemini-cli-api-key", account: "default-api-key" } },
};

/** Gemini's own stand-in for the keychain: one encrypted file holding every entry, unreadable from outside. */
const FALLBACK_KEYCHAIN_FILE = "gemini-credentials.json";

interface StoredCredential {
  readonly file: string | null;
  readonly keychain: KeychainEntry;
}

/**
 * Gemini saves the chosen method before the sign-in finishes, so a method alone means nothing: an
 * abandoned API-key prompt leaves `gemini-api-key` behind with no key. Signed in means the method
 * was chosen and its credential was saved.
 */
export async function checkGeminiAuth(env: Environment, lookup: KeychainLookup = hasKeychainEntry): Promise<AgentAuth> {
  if (env["GEMINI_API_KEY"] || env["GOOGLE_API_KEY"]) return { status: "authenticated", account: "API key" };
  const home = join(env["GEMINI_CLI_HOME"] || homedir(), ".gemini");
  const method = await readSelectedAuthType(home);
  if (method === null) return { status: "unauthenticated", account: null };
  const credential = STORED_CREDENTIALS[method];
  if (credential && !(await hasStoredCredential(home, credential, env, lookup))) {
    return { status: "unauthenticated", account: null };
  }
  return { status: "authenticated", account: AUTH_METHODS[method] ?? null };
}

async function hasStoredCredential(
  home: string,
  credential: StoredCredential,
  env: Environment,
  lookup: KeychainLookup,
): Promise<boolean> {
  if (credential.file && (await exists(join(home, credential.file)))) return true;
  // The fallback file can't be looked into, so having one is taken as having the credential.
  if (await exists(join(home, FALLBACK_KEYCHAIN_FILE))) return true;
  // A keychain that can't be asked can't disprove the method either.
  return (await lookup(credential.keychain, env)) ?? true;
}

async function exists(path: string): Promise<boolean> {
  return access(path).then(
    () => true,
    () => false,
  );
}

async function readSelectedAuthType(home: string): Promise<string | null> {
  try {
    return parseSelectedAuthType(await readFile(join(home, "settings.json"), "utf8"));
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
