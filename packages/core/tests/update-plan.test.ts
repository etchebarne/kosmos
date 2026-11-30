import { describe, expect, test } from "vitest";
import { claude } from "../src/agents/claude.ts";
import { codex } from "../src/agents/codex.ts";
import { cursor } from "../src/agents/cursor.ts";
import { gemini } from "../src/agents/gemini.ts";
import { grok } from "../src/agents/grok.ts";
import { opencode } from "../src/agents/opencode.ts";
import { npmGlobalPrefix, pinPnpmUpdate, planUpdate } from "../src/agents/update-plan.ts";

const at = (path: string, realPath = path) => ({ path, realPath });
const MANUAL = { action: null, latest: { kind: "registry" } };

describe("planUpdate", () => {
  test("native Claude updates itself", () => {
    const plan = planUpdate(claude, at("/home/u/.local/bin/claude", "/home/u/.local/share/claude/versions/2.1.331"));
    expect(plan).toEqual({
      channel: "native",
      action: { executable: "/home/u/.local/bin/claude", args: ["update"] },
      latest: { kind: "native" },
    });
  });

  test("standalone Codex updates the CODEX_HOME that owns it", () => {
    const real = "/home/u/.codex-work/packages/standalone/releases/0.165.0-x86_64/bin/codex";
    const plan = planUpdate(codex, at("/home/u/.local/bin/codex", real));
    expect(plan.channel).toBe("native");
    expect(plan.action?.env).toEqual({ CODEX_HOME: "/home/u/.codex-work" });
  });

  test("Cursor updates itself", () => {
    const real = "/home/u/.local/share/cursor-agent/versions/2026.11.22-e9042b2/cursor-agent";
    expect(planUpdate(cursor, at("/home/u/.local/bin/cursor-agent", real)).action).toEqual({
      executable: "/home/u/.local/bin/cursor-agent",
      args: ["update"],
    });
  });

  test("Cursor anywhere else is the user's to update", () => {
    expect(planUpdate(cursor, at("/opt/cursor/cursor-agent"))).toEqual({ channel: "unknown", ...MANUAL });
  });

  test("script-installed Grok updates the GROK_HOME that owns it", () => {
    const real = "/home/u/.grok/downloads/grok-1.0.92-linux-x86_64";
    const plan = planUpdate(grok, at("/home/u/.grok/bin/grok", real));
    expect(plan.channel).toBe("native");
    expect(plan.action?.args).toEqual(["update"]);
    expect(plan.action?.env).toMatchObject({ GROK_HOME: "/home/u/.grok" });
  });

  test("script-installed OpenCode upgrades the curl install in its own home", () => {
    expect(planUpdate(opencode, at("/home/u/.opencode/bin/opencode")).action).toEqual({
      executable: "/home/u/.opencode/bin/opencode",
      args: ["upgrade", "--method", "curl"],
      env: { HOME: "/home/u" },
    });
  });

  test("npm globals reinstall into their own prefix, approving the package's scripts", () => {
    const real = "/home/u/.local/lib/node_modules/@google/gemini-cli/bundle/gemini.js";
    const plan = planUpdate(gemini, at("/home/u/.local/bin/gemini", real));
    expect(plan).toEqual({
      channel: "npm",
      action: {
        executable: "npm",
        args: [
          "install",
          "--global",
          "--prefix",
          "/home/u/.local",
          "--allow-scripts=@google/gemini-cli",
          "@google/gemini-cli@latest",
        ],
      },
      latest: { kind: "npm", prefix: "/home/u/.local" },
    });
  });

  test("npm proof outranks a Homebrew keg that holds it", () => {
    const real = "/home/linuxbrew/.linuxbrew/Cellar/node/24.1.0/lib/node_modules/@openai/codex/bin/codex.js";
    expect(planUpdate(codex, at("/home/linuxbrew/.linuxbrew/bin/codex", real)).channel).toBe("npm");
  });

  test("bun globals", () => {
    const real = "/home/u/.bun/install/global/node_modules/@anthropic-ai/claude-code/cli.js";
    expect(planUpdate(claude, at("/home/u/.bun/bin/claude", real)).channel).toBe("bun");
  });

  test("Homebrew casks and formulae ask brew for their version", () => {
    const cask = planUpdate(claude, at("/opt/homebrew/bin/claude", "/opt/homebrew/Caskroom/claude-code/2.1.0/claude"));
    expect(cask.action).toEqual({ executable: "brew", args: ["upgrade", "--cask", "claude-code"] });
    expect(cask.latest).toEqual({ kind: "homebrew", name: "claude-code", cask: true });
    const formula = planUpdate(codex, at("/usr/local/bin/codex", "/usr/local/Cellar/codex/0.1.0/bin/codex"));
    expect(formula.action).toEqual({ executable: "brew", args: ["upgrade", "codex"] });
  });

  test("Nix, mise and unknown installs stay manual", () => {
    expect(planUpdate(codex, at("/run/current-system/sw/bin/codex", "/nix/store/abc-codex/bin/codex"))).toEqual({ channel: "nix", ...MANUAL });
    expect(planUpdate(codex, at("/home/u/.local/share/mise/shims/codex", "/usr/bin/mise"))).toEqual({ channel: "mise", ...MANUAL });
    expect(planUpdate(codex, at("/usr/bin/codex"))).toEqual({ channel: "unknown", ...MANUAL });
  });

  test("npm globals under mise's node still belong to npm", () => {
    const real = "/home/u/.local/share/mise/installs/node/24.1.0/lib/node_modules/@openai/codex/bin/codex.js";
    expect(planUpdate(codex, at("/home/u/.local/share/mise/installs/node/24.1.0/bin/codex", real)).channel).toBe("npm");
  });
});

describe("pnpm ownership", () => {
  test("PNPM_HOME wrappers on Linux and macOS", () => {
    expect(planUpdate(codex, at("/home/u/.local/share/pnpm/codex")).channel).toBe("pnpm");
    expect(planUpdate(codex, at("/Users/u/Library/pnpm/codex")).channel).toBe("pnpm");
  });

  test("a package merely named pnpm isn't pnpm's global", () => {
    expect(planUpdate(codex, at("/opt/tools/pnpm/codex")).channel).toBe("unknown");
  });
});

describe("pinPnpmUpdate", () => {
  const real = "/home/u/.local/share/pnpm/global/5/node_modules/@openai/codex/bin/codex.js";
  const plan = planUpdate(codex, at("/home/u/.local/share/pnpm/codex", real));

  test("pins the version pnpm reported and approves the package's build", () => {
    expect(plan.latest).toEqual({ kind: "pnpm" });
    expect(pinPnpmUpdate(plan, "0.172.0", "10.28.2").action?.args).toEqual([
      "add",
      "--global",
      "--allow-build=@openai/codex",
      "@openai/codex@0.172.0",
    ]);
  });

  test("pnpm before 10.4 has no --allow-build", () => {
    expect(pinPnpmUpdate(plan, "0.172.0", "9.15.0").action?.args).toEqual(["add", "--global", "@openai/codex@0.172.0"]);
  });

  test("leaves other channels alone", () => {
    const native = planUpdate(claude, at("/home/u/.local/bin/claude", "/home/u/.local/share/claude/versions/2.1.331"));
    expect(pinPnpmUpdate(native, "9.9.9", "10.28.2")).toBe(native);
  });
});

describe("npmGlobalPrefix", () => {
  test("ignores packages nested inside another package", () => {
    expect(npmGlobalPrefix("/p/lib/node_modules/x/node_modules/@openai/codex/lib/node_modules/@openai/codex/a", "@openai/codex")).toBeNull();
  });
});
