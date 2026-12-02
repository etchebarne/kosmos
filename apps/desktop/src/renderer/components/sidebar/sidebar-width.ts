export const DEFAULT_SIDEBAR_WIDTH = 256;
export const MIN_SIDEBAR_WIDTH = 208;
/** The sidebar never grows into the room the main area needs. */
const MAIN_MIN_WIDTH = 640;
/** Dragged below a quarter of the minimum, the sidebar hides on release. */
const COLLAPSE_BELOW = MIN_SIDEBAR_WIDTH * 0.25;
/** Dragged out this far from hidden, it opens on release. */
export const RESTORE_FROM = 48;

export function maxSidebarWidth(viewportWidth: number): number {
  return Math.max(MIN_SIDEBAR_WIDTH, Math.floor(viewportWidth) - MAIN_MIN_WIDTH);
}

export function clampSidebarWidth(width: number, viewportWidth: number): number {
  return Math.min(Math.max(width, MIN_SIDEBAR_WIDTH), maxSidebarWidth(viewportWidth));
}

/** Where a drag that has gone below the minimum means to hide the sidebar. */
export function collapsesAt(rawWidth: number): boolean {
  return rawWidth < COLLAPSE_BELOW;
}
