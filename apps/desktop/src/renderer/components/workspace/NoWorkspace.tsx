import { Button as UnstyledButton } from "@ui-sdk/react/button";
import { FolderOpen } from "lucide-react";
import { useMemo } from "react";
import { useThreads } from "../../stores/threads-store.ts";
import { useWorkspaces } from "../../stores/workspaces-store.ts";
import { KosmosMark } from "../brand/KosmosMark.tsx";
import { Button } from "../ui/button.tsx";
import { suggestedFolders } from "./folder-suggestions.ts";

/** With no workspace open: open a folder, or one the agents have worked in lately. */
export function NoWorkspace() {
  const threads = useThreads((state) => state.snapshot.threads);
  const suggestions = useMemo(() => suggestedFolders(threads.map((thread) => thread.project), []), [threads]);
  const { open, pick } = useWorkspaces.getState();
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-8 pb-16">
      <KosmosMark className="w-16 text-faint-foreground" />
      <div className="flex flex-col items-center gap-3">
        <h1 className="text-title font-medium select-none">Open a folder to start working</h1>
        <Button variant="secondary" onClick={() => void pick()} title="Open a folder (Ctrl+O)">
          <FolderOpen />
          Open folder…
        </Button>
      </div>
      {suggestions.length > 0 && (
        <section className="flex w-72 flex-col gap-1">
          <h2 className="px-2.5 text-xs text-muted-foreground select-none">Where your agents worked lately</h2>
          {suggestions.map((folder) => (
            <UnstyledButton
              key={folder.path}
              type="button"
              title={folder.path}
              onClick={() => void open(folder.path)}
              className="flex h-8 cursor-pointer items-center truncate rounded-md px-2.5 text-left text-sm outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
            >
              {folder.name}
            </UnstyledButton>
          ))}
        </section>
      )}
    </div>
  );
}
