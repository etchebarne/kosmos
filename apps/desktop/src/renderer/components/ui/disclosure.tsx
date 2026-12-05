import { ChevronRight } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { cn } from "@/lib/class-names";

interface DisclosureProps {
  readonly summary: ReactNode;
  readonly children: ReactNode;
  /** Given together with `onOpenChange` when something outside remembers the state. */
  readonly open?: boolean;
  onOpenChange?(open: boolean): void;
  readonly className?: string;
}

/**
 * A row that opens to show more. Closed content stays in the page as `hidden="until-found"`, so
 * find-in-page still reaches it and opens the row it's in.
 */
export function Disclosure({ summary, children, open: controlled, onOpenChange, className }: DisclosureProps) {
  const [own, setOwn] = useState(false);
  const open = controlled ?? own;
  const setOpen = onOpenChange ?? setOwn;
  const content = useRef<HTMLDivElement>(null);
  const latestSetOpen = useRef(setOpen);
  latestSetOpen.current = setOpen;
  useEffect(() => {
    const element = content.current;
    const reveal = () => latestSetOpen.current(true);
    element?.addEventListener("beforematch", reveal);
    return () => element?.removeEventListener("beforematch", reveal);
  }, []);
  // React's types only know the boolean form of `hidden`.
  const hidden = open ? undefined : ("until-found" as unknown as boolean);
  return (
    <div className={className}>
      <DisclosureButton open={open} onToggle={() => setOpen(!open)}>
        {summary}
      </DisclosureButton>
      <div ref={content} hidden={hidden}>
        {children}
      </div>
    </div>
  );
}

/** The row itself, for when what it opens lives somewhere else. */
export function DisclosureButton({ open, onToggle, children }: { readonly open: boolean; onToggle(): void; readonly children: ReactNode }) {
  return (
    <button
      type="button"
      aria-expanded={open}
      onClick={onToggle}
      className="group/disclosure flex w-full min-w-0 cursor-pointer items-center gap-2 rounded-md py-1 text-left text-sm text-muted-foreground outline-none select-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
    >
      {children}
      <ChevronRight className={cn("size-3.5 shrink-0 opacity-0 group-hover/disclosure:opacity-100 group-focus-visible/disclosure:opacity-100", open && "rotate-90 opacity-100")} />
    </button>
  );
}
