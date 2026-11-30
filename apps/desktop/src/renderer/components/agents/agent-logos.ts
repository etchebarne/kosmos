import type { AgentId } from "@kosmos/contracts";
import claude from "../../assets/agent-logos/claude.svg?raw";
import codex from "../../assets/agent-logos/codex.svg?raw";
import cursor from "../../assets/agent-logos/cursor.svg?raw";
import gemini from "../../assets/agent-logos/gemini.svg?raw";
import grok from "../../assets/agent-logos/grok.svg?raw";
import opencode from "../../assets/agent-logos/opencode.svg?raw";

/**
 * The one place an agent gets its logo; every screen shows it through `AgentLogo`. Keyed by
 * `AgentId`, so a new agent doesn't typecheck until it has one.
 *
 * Each is the vendor's own mark, from LobeHub's icon set (MIT), with tiles stripped so all of them
 * sit on the surface alike. Monochrome marks use `currentColor` and follow the theme. Gradient ids
 * start with `kosmos-`, which `AgentLogo` makes unique per instance.
 */
export const AGENT_LOGOS: Readonly<Record<AgentId, string>> = { claude, codex, gemini, opencode, cursor, grok };

export const LOGO_ID_PREFIX = "kosmos-";
