import type { AgentId } from "@kosmos/contracts";
import { useId } from "react";
import { AGENT_LOGOS, LOGO_ID_PREFIX } from "./agent-logos.ts";

interface AgentLogoProps {
  readonly agentId: AgentId;
  readonly size: number;
  /** Set when the logo stands alone; next to the agent's name it's decorative. */
  readonly label?: string;
}

/** The markup is our own bundled SVG, never user content, so inlining it is safe. */
export function AgentLogo({ agentId, size, label }: AgentLogoProps) {
  // Gradient ids must be unique per copy: a hidden first copy would take the others' colors with it.
  const instance = useId().replace(/[^a-zA-Z0-9]/g, "");
  const markup = AGENT_LOGOS[agentId].replaceAll(LOGO_ID_PREFIX, `${LOGO_ID_PREFIX}${instance}-`);
  return (
    <span
      className="inline-flex shrink-0 [&>svg]:size-full"
      style={{ width: size, height: size }}
      {...(label ? { role: "img", "aria-label": label } : {})}
      dangerouslySetInnerHTML={{ __html: markup }}
    />
  );
}
