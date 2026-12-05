import type { ThreadProject, Workspace } from "@kosmos/contracts";

const SUGGESTED_FOLDERS = 6;

/** Folders the user's threads ran in that aren't open as workspaces, in the order given (most recent first). */
export function suggestedFolders(fromThreads: readonly (ThreadProject | null)[], open: readonly Pick<Workspace, "path">[]): ThreadProject[] {
  const known = new Set(open.map((workspace) => workspace.path));
  const suggestions = new Map<string, ThreadProject>();
  for (const project of fromThreads) if (project && !known.has(project.path) && !suggestions.has(project.path)) suggestions.set(project.path, project);
  return [...suggestions.values()].slice(0, SUGGESTED_FOLDERS);
}
