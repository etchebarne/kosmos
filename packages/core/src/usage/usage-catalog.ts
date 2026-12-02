import { claudeUsage } from "./claude-usage.ts";
import { codexUsage } from "./codex-usage.ts";
import { grokUsage } from "./grok-usage.ts";
import { opencodeUsage } from "./opencode-usage.ts";
import type { UsageProvider } from "./usage-reading.ts";

/** Every agent whose plan limits Kosmos can read. Gemini CLI publishes none. */
export const usageProviders: readonly UsageProvider[] = [claudeUsage, codexUsage, grokUsage, opencodeUsage];
