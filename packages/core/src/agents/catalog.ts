import type { AgentId } from "@kosmos/contracts";
import { claude } from "./claude.ts";
import { codex } from "./codex.ts";
import { cursor } from "./cursor.ts";
import type { AgentDefinition } from "./definition.ts";
import { gemini } from "./gemini.ts";
import { grok } from "./grok.ts";
import { opencode } from "./opencode.ts";

/** Insertion order is the order onboarding lists them in. */
export const agentCatalog: Readonly<Record<AgentId, AgentDefinition>> = { claude, codex, gemini, opencode, cursor, grok };

export const agentDefinitions: readonly AgentDefinition[] = Object.values(agentCatalog);
