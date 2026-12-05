import type { FolderListing } from "@kosmos/contracts";
import { Button as UnstyledButton } from "@ui-sdk/react/button";
import { CornerLeftUp, Folder } from "lucide-react";
import { useEffect, useState } from "react";
import { serverClient } from "../../lib/server.ts";
import { useFolderPicker } from "../../stores/folder-picker-store.ts";
import { Button } from "../ui/button.tsx";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogTitle } from "../ui/dialog.tsx";
import { Input } from "../ui/input.tsx";

const ROW = "flex h-8 w-full cursor-pointer items-center gap-2 rounded-md px-2 text-left text-sm outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset [&_svg]:size-4 [&_svg]:shrink-0 [&_svg]:text-muted-foreground";

/** Picks a folder on the server's machine, for when that isn't the one the window is on. */
export function FolderBrowserDialog() {
  const open = useFolderPicker((state) => state.open);
  const settle = useFolderPicker((state) => state.settle);
  const [listing, setListing] = useState<FolderListing | null>(null);
  const [typed, setTyped] = useState("");
  const [error, setError] = useState<string | null>(null);

  const go = async (path: string | null) => {
    try {
      const next = await (await serverClient()).call("folders.list", { path });
      setListing(next);
      setTyped(next.path);
      setError(null);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    }
  };
  // Starts where it was left, or at the home folder the first time.
  useEffect(() => void (open && go(listing?.path ?? null)), [open]);

  return (
    <Dialog open={open} onOpenChange={(next) => !next && settle(null)}>
      <DialogContent className="sm:max-w-lg">
        <DialogTitle>Add a folder</DialogTitle>
        <DialogDescription>Folders on the machine the Kosmos server runs on.</DialogDescription>
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void go(typed);
          }}
        >
          <Input aria-label="Folder path" value={typed} onValueChange={setTyped} spellCheck={false} autoCapitalize="off" />
        </form>
        <ul className="h-72 overflow-y-auto rounded-lg border depth-well p-1">
          {listing?.parent && (
            <li>
              <UnstyledButton className={ROW} onClick={() => void go(listing.parent)}>
                <CornerLeftUp />
                <span className="text-muted-foreground">Up</span>
              </UnstyledButton>
            </li>
          )}
          {listing?.folders.map((folder) => (
            <li key={folder.path}>
              <UnstyledButton className={ROW} onClick={() => void go(folder.path)}>
                <Folder />
                <span className="truncate">{folder.name}</span>
              </UnstyledButton>
            </li>
          ))}
          {listing?.folders.length === 0 && <li className="px-2 py-1.5 text-sm text-muted-foreground">No folders in here.</li>}
        </ul>
        {error && (
          <p role="alert" className="text-sm text-destructive-foreground">
            {error}
          </p>
        )}
        <DialogFooter>
          <Button variant="secondary" onClick={() => settle(null)}>
            Cancel
          </Button>
          <Button disabled={!listing} onClick={() => listing && settle(listing.path)}>
            Add this folder
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
