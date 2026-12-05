import type { Branches, Project } from "@kosmos/contracts";
import { Folder, FolderPlus, GitBranch } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { serverClient } from "../../lib/server.ts";
import { useProjects } from "../../stores/projects-store.ts";
import { useSettings } from "../../stores/settings-store.ts";
import { useThreads } from "../../stores/threads-store.ts";
import { DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator } from "../ui/dropdown-menu.tsx";
import { ComposerMenu } from "./ComposerMenus.tsx";
import { suggestedProjects } from "./project-suggestions.ts";

/** The folder a new thread starts in: one the user added, one from their history, or a new one. */
export function ProjectMenu({ project }: { readonly project: Project | null }) {
  const projects = useProjects((state) => state.projects);
  const threads = useThreads((state) => state.snapshot.threads);
  const update = useSettings((state) => state.update);
  const suggestions = useMemo(() => suggestedProjects(threads.map((thread) => thread.project), projects), [threads, projects]);
  const choose = (path: string) => update({ chat: { project: path } });
  const add = async (path: string | null) => {
    const added = path ? await useProjects.getState().add(path) : await useProjects.getState().pick();
    if (added) choose(added.path);
  };
  return (
    <ComposerMenu
      label="Project"
      trigger={
        <>
          <Folder className="size-3.5" />
          <span className="truncate">{project?.name ?? "Choose a folder"}</span>
        </>
      }
    >
      {projects.length > 0 && (
        <DropdownMenuRadioGroup value={project?.path ?? ""} onValueChange={(value) => choose(value as string)}>
          {projects.map((candidate) => (
            <DropdownMenuRadioItem key={candidate.path} value={candidate.path} title={candidate.path}>
              {candidate.name}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      )}
      {suggestions.length > 0 && (
        <DropdownMenuGroup>
          <DropdownMenuLabel>From your threads</DropdownMenuLabel>
          {suggestions.map((candidate) => (
            <DropdownMenuItem key={candidate.path} title={candidate.path} onClick={() => void add(candidate.path)}>
              {candidate.name}
            </DropdownMenuItem>
          ))}
        </DropdownMenuGroup>
      )}
      {(projects.length > 0 || suggestions.length > 0) && <DropdownMenuSeparator />}
      <DropdownMenuItem onClick={() => void add(null)}>
        <FolderPlus />
        Add folder…
      </DropdownMenuItem>
    </ComposerMenu>
  );
}

/** The folder's branch, and a way to switch it while no turn is running. Absent outside a repository. */
export function BranchMenu({ cwd, disabled }: { readonly cwd: string; readonly disabled: boolean }) {
  const [branches, setBranches] = useState<Branches | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    const read = () => void serverClient().then((client) => client.call("branches.list", { cwd })).then((answer) => current && setBranches(answer), () => undefined);
    setBranches(null);
    setError(null);
    read();
    // Branches change behind the app's back: in a terminal, or by the agent itself.
    window.addEventListener("focus", read);
    return () => {
      current = false;
      window.removeEventListener("focus", read);
    };
  }, [cwd, disabled]);
  if (!branches || (branches.current === null && branches.branches.length === 0)) return null;
  const switchTo = async (branch: string) => {
    try {
      setError(null);
      setBranches(await (await serverClient()).call("branches.switch", { cwd, branch }));
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    }
  };
  return (
    <>
      <ComposerMenu
        label="Branch"
        disabled={disabled}
        trigger={
          <>
            <GitBranch className="size-3.5" />
            <span className="truncate">{branches.current ?? "Detached"}</span>
          </>
        }
      >
        <DropdownMenuRadioGroup value={branches.current ?? ""} onValueChange={(value) => void switchTo(value as string)}>
          {branches.branches.map((branch) => (
            <DropdownMenuRadioItem key={branch} value={branch}>
              <span className="truncate">{branch}</span>
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </ComposerMenu>
      {error && (
        <span role="alert" title={error} className="min-w-0 truncate text-xs text-destructive-foreground">
          {error}
        </span>
      )}
    </>
  );
}
