import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, test } from "vitest";
import { parseClaudeAuthStatus } from "../src/agents/claude.ts";
import { parseCodexAuthStatus, parseCodexReleaseTag } from "../src/agents/codex.ts";
import { parseHomebrewVersion, parseOutdatedVersion } from "../src/agents/latest-version.ts";
import { checkGeminiAuth, parseSelectedAuthType } from "../src/agents/gemini.ts";
import { parseGrokAuthStatus } from "../src/agents/grok.ts";
import { npmPackageFor, parseOpenCodeAuthStatus } from "../src/agents/opencode.ts";
import { deriveReadiness } from "../src/agents/readiness.ts";
import { compareVersions, parseVersion } from "../src/agents/version.ts";
import { childEnvironment } from "../src/host/child-environment.ts";
import { parseSecretServiceSearch } from "../src/host/keychain.ts";
import { mergePaths, parsePathFromEnvOutput } from "../src/host/shell-path.ts";

const output = (stdout: string, exitCode: number | null = 0) => ({ stdout, stderr: "", exitCode, timedOut: false });

describe("versions", () => {
  test("parses what CLIs print", () => {
    expect(parseVersion("2.1.331 (Claude Code)")).toBe("2.1.331");
    expect(parseVersion("codex-cli 0.165.0")).toBe("0.165.0");
    expect(parseVersion("nightly")).toBeNull();
  });

  test("compares numerically, not lexically", () => {
    expect(compareVersions("0.10.0", "0.9.9")).toBe(1);
    expect(compareVersions("2.1.331", "2.1.331")).toBe(0);
  });
});

describe("auth status", () => {
  test("Claude", () => {
    expect(parseClaudeAuthStatus(output('{"loggedIn":true,"email":"a@b.c"}'))).toEqual({ status: "authenticated", account: "a@b.c" });
    expect(parseClaudeAuthStatus(output('{"loggedIn":false}', 1))).toEqual({ status: "unauthenticated", account: null });
    expect(parseClaudeAuthStatus(output("error: unknown command"))).toEqual({ status: "unknown", account: null });
  });

  test("Codex", () => {
    expect(parseCodexAuthStatus(output("Logged in using ChatGPT\n"))).toEqual({ status: "authenticated", account: "ChatGPT" });
    expect(parseCodexAuthStatus(output("Not logged in", 1))).toEqual({ status: "unauthenticated", account: null });
    expect(parseCodexAuthStatus({ ...output(""), timedOut: true, exitCode: null })).toEqual({ status: "unknown", account: null });
  });


  test("Grok reads the first line of `grok models`", () => {
    const signedIn = "You are logged in with grok.com.\n\nDefault model: grok-4.7\n";
    expect(parseGrokAuthStatus(output(signedIn))).toEqual({ status: "authenticated", account: "grok.com" });
    expect(parseGrokAuthStatus(output("You are not authenticated.\n\n  * grok-4.6 (default)\n"))).toEqual({
      status: "unauthenticated",
      account: null,
    });
    expect(parseGrokAuthStatus(output("Usage: grok [OPTIONS]"))).toEqual({ status: "unknown", account: null });
  });

  test("OpenCode is ready whenever it has a model, free ones included", () => {
    expect(parseOpenCodeAuthStatus(output("opencode/big-pickle\nopencode/beam-free\n"))).toEqual({ status: "authenticated", account: null });
    expect(parseOpenCodeAuthStatus(output("\n"))).toEqual({ status: "unauthenticated", account: null });
    expect(parseOpenCodeAuthStatus(output("", 1))).toEqual({ status: "unknown", account: null });
  });

  test("Gemini is signed in once an auth method is chosen", async () => {
    expect(parseSelectedAuthType('{"security":{"auth":{"selectedType":"oauth-personal"}}}')).toBe("oauth-personal");
    expect(parseSelectedAuthType('{"selectedAuthType":"gemini-api-key"}')).toBe("gemini-api-key");
    expect(parseSelectedAuthType('{"ui":{}}')).toBeNull();
    expect(parseSelectedAuthType("not json")).toBeNull();
    await expect(checkGeminiAuth({ GEMINI_API_KEY: "k", GEMINI_CLI_HOME: "/nonexistent" })).resolves.toEqual({
      status: "authenticated",
      account: "API key",
    });
    await expect(checkGeminiAuth({ GEMINI_CLI_HOME: "/nonexistent" })).resolves.toEqual({
      status: "unauthenticated",
      account: null,
    });
  });

  test("Gemini needs the chosen method's credential saved, not just the method", async () => {
    const home = await mkdtemp(join(tmpdir(), "gemini-"));
    const env = { GEMINI_CLI_HOME: home };
    await mkdir(join(home, ".gemini"));
    const choose = (method: string) =>
      writeFile(join(home, ".gemini", "settings.json"), JSON.stringify({ security: { auth: { selectedType: method } } }));
    const signedOut = { status: "unauthenticated", account: null };

    // An API-key prompt abandoned halfway leaves the method chosen and no key.
    await choose("gemini-api-key");
    await expect(checkGeminiAuth(env, keychainAnswering(false))).resolves.toEqual(signedOut);
    await expect(checkGeminiAuth(env, keychainAnswering(true))).resolves.toEqual({ status: "authenticated", account: "API key" });
    await expect(checkGeminiAuth(env, keychainAnswering(null))).resolves.toEqual({ status: "authenticated", account: "API key" });

    await choose("oauth-personal");
    await expect(checkGeminiAuth(env, keychainAnswering(false))).resolves.toEqual(signedOut);
    await writeFile(join(home, ".gemini", "oauth_creds.json"), "{}");
    await expect(checkGeminiAuth(env, keychainAnswering(false))).resolves.toEqual({ status: "authenticated", account: "Google account" });

    // Methods with nothing to save stay trusted.
    await choose("vertex-ai");
    await expect(checkGeminiAuth(env, keychainAnswering(false))).resolves.toEqual({ status: "authenticated", account: "Vertex AI" });
    await rm(home, { recursive: true });
  });

  test("Secret Service search: an item in either list counts", () => {
    expect(parseSecretServiceSearch("(@ao [], @ao [])\n")).toBe(false);
    expect(parseSecretServiceSearch("([objectpath '/org/freedesktop/secrets/collection/login/3'], @ao [])")).toBe(true);
    expect(parseSecretServiceSearch("(@ao [], [objectpath '/org/freedesktop/secrets/collection/login/3'])")).toBe(true);
    expect(parseSecretServiceSearch("")).toBeNull();
  });
});

describe("latest versions", () => {
  test("npm and pnpm outdated: listed means newer, missing means current", () => {
    const pkg = "@openai/codex";
    expect(parseOutdatedVersion('{"@openai/codex":{"current":"0.165.0","latest":"0.172.0"}}', pkg, "0.165.0")).toBe("0.172.0");
    expect(parseOutdatedVersion("{}", pkg, "0.172.0")).toBe("0.172.0");
    expect(parseOutdatedVersion("", pkg, "0.172.0")).toBe("0.172.0");
    expect(parseOutdatedVersion('{"error":{"code":"ENOTFOUND"}}', pkg, "0.165.0")).toBeNull();
    expect(parseOutdatedVersion("npm ERR! oops", pkg, "0.165.0")).toBeNull();
  });

  test("Homebrew formulae and casks", () => {
    expect(parseHomebrewVersion('{"formulae":[{"versions":{"stable":"0.172.0"}}],"casks":[]}', false)).toBe("0.172.0");
    expect(parseHomebrewVersion('{"formulae":[],"casks":[{"version":"2.1.332,abc"}]}', true)).toBe("2.1.332");
    expect(parseHomebrewVersion('{"formulae":[],"casks":[{"version":"latest"}]}', true)).toBeNull();
  });

  test("Codex's native channel", () => {
    expect(parseCodexReleaseTag('{"tag_name":"rust-v0.172.0","assets":[]}')).toBe("0.172.0");
    expect(parseCodexReleaseTag('{"tag_name":"v1"}')).toBeNull();
  });
});

describe("OpenCode release lines", () => {
  test("a 1.x install follows the 1.x package", () => {
    expect(npmPackageFor("1.19.6")).toBe("opencode-ai");
    expect(npmPackageFor("2.4.2")).toBe("@opencode/cli");
    expect(npmPackageFor(null)).toBe("@opencode/cli");
  });
});

describe("agent environment", () => {
  test("keeps Kosmos secrets and the launching script's npm settings away from agents", () => {
    const env = childEnvironment(
      {
        KOSMOS_SERVER_TOKEN: "secret",
        ELECTRON_RUN_AS_NODE: "1",
        npm_config_user_agent: "pnpm/10",
        NPM_CONFIG_PREFIX: "/home/u/.npm-global",
        HOME: "/home/u",
      },
      "/usr/bin",
    );
    expect(env).toEqual({ NPM_CONFIG_PREFIX: "/home/u/.npm-global", HOME: "/home/u", PATH: "/usr/bin" });
  });
});

describe("readiness", () => {
  const base = { checked: true, installed: true, auth: { status: "authenticated", account: null }, problem: null } as const;
  test("walks install, problems, sign-in, ready in that order", () => {
    expect(deriveReadiness({ ...base, checked: false })).toBe("checking");
    expect(deriveReadiness({ ...base, installed: false })).toBe("install");
    expect(deriveReadiness({ ...base, problem: "broken" })).toBe("attention");
    expect(deriveReadiness({ ...base, auth: { status: "unauthenticated", account: null } })).toBe("signIn");
    expect(deriveReadiness(base)).toBe("ready");
  });
});

describe("login shell PATH", () => {
  test("reads PATH after the marker, ignoring profile noise", () => {
    const text = "Welcome!\nPATH=/noise\n__KOSMOS_ENV__\nHOME=/home/u\nPATH=/home/u/.local/bin:/usr/bin\n";
    expect(parsePathFromEnvOutput(text)).toBe("/home/u/.local/bin:/usr/bin");
  });

  test("merges without duplicates, first wins", () => {
    expect(mergePaths(["/a:/b", undefined, "/b:/c"])).toBe("/a:/b:/c");
  });
});

/** A keychain that answers every lookup the same way. */
function keychainAnswering(answer: boolean | null) {
  return async () => answer;
}
