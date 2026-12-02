import { claudeThreads } from "./claude-threads.ts";
import { codexThreads } from "./codex-threads.ts";
import { grokThreads } from "./grok-threads.ts";
import type { ThreadSource } from "./native-thread.ts";
import { opencodeThreads } from "./opencode-threads.ts";

/** Every agent whose history Kosmos reads. Gemini CLI joins once it keeps sessions to read here. */
export const threadSources: readonly ThreadSource[] = [claudeThreads, codexThreads, opencodeThreads, grokThreads];
