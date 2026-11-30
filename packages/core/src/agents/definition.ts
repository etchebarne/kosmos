import type { AgentAuth, AgentId } from "@kosmos/contracts";
import type { Environment } from "../host/child-environment.ts";

export interface CommandSpec {
  readonly executable: string;
  readonly args: readonly string[];
  /** Merged over the agent's environment. */
  readonly env?: Readonly<Record<string, string>>;
}

/** Asks an installed agent whether it's signed in. Never throws. */
export type AuthCheck = (executable: string, env: Environment) => Promise<AgentAuth>;

/** Everything Kosmos needs to know to install, check, sign in and update one agent CLI. */
export interface AgentDefinition {
  readonly id: AgentId;
  readonly name: string;
  readonly command: string;
  /** Null when the agent isn't published to npm. */
  readonly npmPackage: string | null;
  /** The vendor's own installer; it installs where the agent's self-updater can reach it. */
  readonly installScript: string;
  /** Keeps the installer from stopping at prompts meant for someone at a shell. */
  readonly installEnv?: Readonly<Record<string, string>>;
  /**
   * Where the installer puts the CLI, relative to home. Searched even when the shell profile
   * doesn't list them yet, so a fresh install is found without restarting Kosmos.
   */
  readonly binDirectories: readonly string[];
  readonly signInArgs: readonly string[];
  readonly checkAuth: AuthCheck;
  readonly native: {
    /** The self-update command when the vendor's installer owns this binary, else null. */
    readonly update: (realPath: string) => CommandSpec | null;
    /** Where the vendor publishes native releases; npm otherwise. */
    readonly latestVersion?: (env: Environment, installedVersion: string | null) => Promise<string | null>;
  };
}
