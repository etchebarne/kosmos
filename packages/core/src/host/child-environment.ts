/** Variables that belong to Kosmos' own processes and must never reach an agent. */
const PRIVATE_VARIABLES = ["ELECTRON_RUN_AS_NODE", "KOSMOS_SERVER_TOKEN"];

/**
 * Lowercase `npm_*` is set by whichever package-manager script launched Kosmos (`pnpm dev`); an
 * install inheriting it follows that script's settings. Users export the uppercase spelling.
 */
const SCRIPT_RUNNER_PREFIX = "npm_";

export type Environment = Readonly<Record<string, string>>;

export function childEnvironment(base: NodeJS.ProcessEnv, path: string): Environment {
  const environment: Record<string, string> = {};
  for (const [key, value] of Object.entries(base)) {
    if (value !== undefined && isInheritable(key)) environment[key] = value;
  }
  environment["PATH"] = path;
  return environment;
}

function isInheritable(key: string): boolean {
  return !PRIVATE_VARIABLES.includes(key) && !key.startsWith(SCRIPT_RUNNER_PREFIX);
}
