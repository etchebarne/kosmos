import type { AccessMode, AgentId } from "@kosmos/contracts";
import type { Environment } from "../../host/child-environment.ts";
import type { Json } from "./acp-message.ts";

/** What sets one ACP agent apart from the next: how it is started, and how it takes an access mode. */
export interface AcpFlavor {
  readonly agent: AgentId;
  readonly name: string;
  /** What to start the agent's executable with so it speaks ACP on its stdio. */
  readonly args: readonly string[];
  /** The agent's environment, where it has to differ from the one it normally runs with. */
  readonly environment?: (env: Environment) => Environment;
  /** The agent's own mode for an access mode; a session is put in it when it offers that mode. */
  readonly modes?: Readonly<Partial<Record<AccessMode, string>>>;
  /**
   * Extra fields to create or load a session with under an access mode. They hold for as long as
   * the session is loaded, so a turn that needs different ones loads it again.
   */
  readonly sessionMeta?: (access: AccessMode) => Json;
}
