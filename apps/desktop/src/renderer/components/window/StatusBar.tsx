import { Button as UnstyledButton } from "@ui-sdk/react/button";
import type { ReactNode } from "react";
import { cn } from "@/lib/class-names";
import type { StyledPartProps } from "../ui/part-props.ts";

interface StatusBarProps {
  readonly start?: ReactNode;
  readonly end?: ReactNode;
}

/** The strip along the window's bottom edge: ambient state on the left, activity on the right. */
export function StatusBar({ start, end }: StatusBarProps) {
  return (
    <footer className="flex h-7 shrink-0 items-stretch justify-between border-t px-1 text-xs text-muted-foreground select-none">
      <div className="flex min-w-0 items-stretch">{start}</div>
      <div className="flex min-w-0 items-stretch">{end}</div>
    </footer>
  );
}

/** One entry in the status bar; a button, since every entry leads somewhere. */
export function StatusBarItem({ className, ...props }: StyledPartProps<typeof UnstyledButton>) {
  return (
    <UnstyledButton
      className={cn(
        "flex min-w-0 items-center gap-1.5 rounded-sm px-2 whitespace-nowrap outline-none transition-colors hover:bg-muted hover:text-foreground focus-visible:ring-1 focus-visible:ring-ring [&_svg]:size-3.5 [&_svg]:shrink-0",
        className,
      )}
      {...props}
    />
  );
}
