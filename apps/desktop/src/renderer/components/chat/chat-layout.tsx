import type { ReactNode } from "react";

/** The reading column every conversation and composer sits in. */
export const COLUMN = "mx-auto w-full max-w-3xl px-6";

/**
 * Fills the tab and centers its content, a little above the middle. A pane too short for it scrolls
 * from the content's top instead of pushing it out of either end.
 */
export function Centered({ children }: { readonly children: ReactNode }) {
  return <div className="flex min-h-0 flex-1 flex-col items-center justify-center-safe overflow-y-auto pt-6 pb-16">{children}</div>;
}
