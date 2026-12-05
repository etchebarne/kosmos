import type { Project, ThreadProject } from "@kosmos/contracts";

const SUGGESTED_PROJECTS = 6;

/** Folders the user's threads ran in that they haven't added, in the order given (most recent first). */
export function suggestedProjects(fromThreads: readonly (ThreadProject | null)[], added: readonly Project[]): ThreadProject[] {
  const known = new Set(added.map((project) => project.path));
  const suggestions = new Map<string, ThreadProject>();
  for (const project of fromThreads) if (project && !known.has(project.path) && !suggestions.has(project.path)) suggestions.set(project.path, project);
  return [...suggestions.values()].slice(0, SUGGESTED_PROJECTS);
}
