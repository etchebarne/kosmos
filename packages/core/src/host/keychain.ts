import type { Environment } from "./child-environment.ts";
import { runCommand } from "./run-command.ts";

const LOOKUP_TIMEOUT_MS = 5_000;

export interface KeychainEntry {
  readonly service: string;
  readonly account: string;
}

/** Whether the system keychain holds an entry, or null when it can't be asked. */
export type KeychainLookup = (entry: KeychainEntry, env: Environment) => Promise<boolean | null>;

/**
 * Asks only whether the entry exists, never for the secret, so no unlock prompt appears and no
 * other tool's secret passes through Kosmos. Entries are addressed the way keytar stores them.
 */
export const hasKeychainEntry: KeychainLookup = async (entry, env) => {
  try {
    switch (process.platform) {
      case "linux":
        return parseSecretServiceSearch((await secretServiceSearch(entry, env)).stdout);
      case "darwin":
        return await macKeychainHas(entry, env);
      case "win32":
        return await windowsCredentialHas(entry, env);
      default:
        return null;
    }
  } catch {
    return null;
  }
};

function secretServiceSearch(entry: KeychainEntry, env: Environment) {
  const attributes = `{'service': ${gvariantString(entry.service)}, 'account': ${gvariantString(entry.account)}}`;
  return runCommand(
    "gdbus",
    [
      "call", "--session",
      "--dest", "org.freedesktop.secrets",
      "--object-path", "/org/freedesktop/secrets",
      "--method", "org.freedesktop.Secret.Service.SearchItems",
      attributes,
    ],
    { env, timeoutMs: LOOKUP_TIMEOUT_MS },
  );
}

function gvariantString(value: string): string {
  return `'${value.replaceAll("\\", "\\\\").replaceAll("'", "\\'")}'`;
}

/** SearchItems answers `(unlocked, locked)`, two lists of item paths; either one counts. */
export function parseSecretServiceSearch(stdout: string): boolean | null {
  const reply = stdout.trim();
  if (!reply.startsWith("(")) return null;
  return reply.includes("'/");
}

async function macKeychainHas(entry: KeychainEntry, env: Environment): Promise<boolean | null> {
  // Without -w, `security` prints the item's attributes, not its password.
  const output = await runCommand("security", ["find-generic-password", "-s", entry.service, "-a", entry.account], {
    env,
    timeoutMs: LOOKUP_TIMEOUT_MS,
  });
  if (output.exitCode === 0) return true;
  // 44 is errSecItemNotFound.
  return output.exitCode === 44 ? false : null;
}

async function windowsCredentialHas(entry: KeychainEntry, env: Environment): Promise<boolean | null> {
  const target = `${entry.service}/${entry.account}`;
  const output = await runCommand("cmdkey", [`/list:${target}`], { env, timeoutMs: LOOKUP_TIMEOUT_MS });
  if (output.exitCode !== 0) return null;
  return output.stdout.includes(target);
}
