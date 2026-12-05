import type { Workspace } from "@kosmos/contracts";
import { cn } from "@/lib/class-names";
import { identityHue, monogram } from "./workspace-identity.ts";

/**
 * A workspace's square mark in the title bar: two letters for its folder on a hue of its own.
 * Custom icons, when they arrive, take its place here.
 */
export function WorkspaceIcon({ workspace, className }: { readonly workspace: Workspace; readonly className?: string }) {
  return (
    <span aria-hidden className={cn("flex size-6 items-center justify-center rounded-md text-caption font-semibold tracking-tight", identityHue(workspace.path), className)}>
      {monogram(workspace.name)}
    </span>
  );
}
