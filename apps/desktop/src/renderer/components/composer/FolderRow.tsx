import { BranchMenu } from "./BranchMenu.tsx";

/** The row under the composer's input: the folder a thread works in, and its branch. */
export function FolderRow({ path, name, disabled }: { readonly path: string; readonly name: string; readonly disabled: boolean }) {
  return (
    <>
      <span title={path} className="truncate px-2 text-label text-muted-foreground select-none">
        {name}
      </span>
      <BranchMenu cwd={path} disabled={disabled} />
    </>
  );
}
