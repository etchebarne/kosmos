import type { Branches } from "@kosmos/contracts";
import { GitBranch } from "lucide-react";
import { useEffect, useState } from "react";
import { serverClient } from "../../lib/server.ts";
import { DropdownMenuRadioGroup, DropdownMenuRadioItem } from "../ui/dropdown-menu.tsx";
import { ComposerMenu } from "./ComposerMenus.tsx";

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
