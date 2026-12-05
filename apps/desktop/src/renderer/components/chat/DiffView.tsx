import type { FileDiff } from "@kosmos/contracts";
import { useMemo } from "react";
import { cn } from "@/lib/class-names";
import { countChanges, type DiffLine, diffLines } from "./diff-lines.ts";

const LINE_CLASS: Readonly<Record<DiffLine["sign"], string>> = {
  "+": "diff-added text-foreground",
  "-": "diff-removed text-foreground",
  " ": "text-muted-foreground",
};

/** One file's change, as added and removed lines. */
export function DiffView({ diff }: { readonly diff: FileDiff }) {
  const lines = useMemo(() => diffLines(diff), [diff]);
  return (
    <pre className="max-h-96 overflow-auto rounded-md border depth-well py-1.5 font-mono text-xs leading-5">
      {lines.map((line, index) => (
        <div key={index} className={cn("flex min-w-max px-2.5", LINE_CLASS[line.sign])}>
          <span aria-hidden className="w-4 shrink-0 select-none text-faint-foreground">
            {line.sign}
          </span>
          <span>{line.text || " "}</span>
        </div>
      ))}
    </pre>
  );
}

/** `+12 −3` for a set of changes; nothing when they change no lines. */
export function ChangeCount({ diffs }: { readonly diffs: readonly FileDiff[] }) {
  const { added, removed } = useMemo(() => countChanges(diffs.flatMap(diffLines)), [diffs]);
  if (added === 0 && removed === 0) return null;
  return (
    <span className="flex shrink-0 gap-1.5 font-mono text-xs tabular-nums">
      {added > 0 && <span className="text-success-foreground">+{added}</span>}
      {removed > 0 && <span className="text-destructive-foreground">−{removed}</span>}
    </span>
  );
}
