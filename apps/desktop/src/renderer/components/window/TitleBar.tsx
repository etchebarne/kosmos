import type { ReactNode } from "react";

interface TitleBarProps {
  /** Controls shown at the end of the bar, clear of the window buttons. */
  readonly children?: ReactNode;
}

/**
 * The window's title bar, drawn by the page so it matches the app. The OS still owns the window
 * buttons (Window Controls Overlay); `titlebar-area-*` is the part of the bar they leave free.
 */
export function TitleBar({ children }: TitleBarProps) {
  return (
    <header className="relative flex h-10 shrink-0 select-none [-webkit-app-region:drag]">
      <span className="pointer-events-none absolute inset-0 flex items-center justify-center text-xs font-medium text-muted-foreground">
        Kosmos
      </span>
      <div className="relative ml-[env(titlebar-area-x,0px)] flex w-[env(titlebar-area-width,100%)] items-center justify-end gap-1 px-2 *:[-webkit-app-region:no-drag]">
        {children}
      </div>
    </header>
  );
}
