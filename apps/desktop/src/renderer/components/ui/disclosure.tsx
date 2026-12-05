import { Collapsible, CollapsiblePanel, CollapsibleTrigger } from "@ui-sdk/react/collapsible";
import { ChevronRight } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "@/lib/class-names";

interface DisclosureProps {
  readonly summary: ReactNode;
  readonly children: ReactNode;
  /** Held outside, so the row stays as it was left when the timeline redraws. */
  readonly open: boolean;
  onOpenChange(open: boolean): void;
  readonly className?: string;
}

/** A row that opens to show more. Closed content stays findable in the page, and find-in-page opens it. */
export function Disclosure({ summary, children, open, onOpenChange, className }: DisclosureProps) {
  return (
    <Collapsible open={open} onOpenChange={onOpenChange} className={cn(className)}>
      <DisclosureTrigger>{summary}</DisclosureTrigger>
      <CollapsiblePanel hiddenUntilFound>{children}</CollapsiblePanel>
    </Collapsible>
  );
}

/** The row alone, for when what it opens lives somewhere else. */
export function DisclosureButton({ open, onToggle, children }: { readonly open: boolean; onToggle(): void; readonly children: ReactNode }) {
  return (
    <Collapsible open={open} onOpenChange={onToggle}>
      <DisclosureTrigger>{children}</DisclosureTrigger>
    </Collapsible>
  );
}

function DisclosureTrigger({ children }: { readonly children: ReactNode }) {
  return (
    <CollapsibleTrigger className="group/disclosure flex w-full min-w-0 cursor-pointer items-center gap-2 rounded-md py-1 text-left text-sm text-muted-foreground outline-none select-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
      {children}
      <ChevronRight className="size-3.5 shrink-0 opacity-0 group-hover/disclosure:opacity-100 group-focus-visible/disclosure:opacity-100 group-data-open/disclosure:rotate-90 group-data-open/disclosure:opacity-100" />
    </CollapsibleTrigger>
  );
}
