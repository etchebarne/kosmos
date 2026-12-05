import { create } from "zustand";

interface ScrollPosition {
  readonly top: number;
  readonly atEnd: boolean;
}

interface ThreadView {
  /** Folds and groups the user opened or closed, by row id; anything absent keeps its default. */
  readonly open: Readonly<Record<string, boolean>>;
  /** Raised to ask the conversation to follow its end again. */
  readonly followRequests: number;
}

const DEFAULT_VIEW: ThreadView = { open: {}, followRequests: 0 };

interface TimelineViewState {
  /** How each thread was left, so coming back to it finds it the same. */
  readonly views: Readonly<Record<string, ThreadView>>;
  setOpen(threadId: string, rowId: string, open: boolean): void;
  follow(threadId: string): void;
}

/** Where each thread was scrolled to; read once on return, so nothing needs to render for it. */
const scrollPositions = new Map<string, ScrollPosition>();

export const useTimelineViews = create<TimelineViewState>((set, get) => {
  const update = (threadId: string, change: (view: ThreadView) => ThreadView) => set({ views: { ...get().views, [threadId]: change(get().views[threadId] ?? DEFAULT_VIEW) } });
  return {
    views: {},
    setOpen: (threadId, rowId, open) => update(threadId, (view) => ({ ...view, open: { ...view.open, [rowId]: open } })),
    follow: (threadId) => update(threadId, (view) => ({ ...view, followRequests: view.followRequests + 1 })),
  };
});

/** Whether a row is open, and how to change that; remembered for the thread. */
export function useRowOpen(threadId: string, rowId: string, defaultOpen = false): readonly [boolean, (open: boolean) => void] {
  const open = useTimelineViews((state) => state.views[threadId]?.open[rowId]) ?? defaultOpen;
  return [open, (next) => useTimelineViews.getState().setOpen(threadId, rowId, next)];
}

export function savedScroll(threadId: string): ScrollPosition | undefined {
  return scrollPositions.get(threadId);
}

export function saveScroll(threadId: string, position: ScrollPosition): void {
  scrollPositions.set(threadId, position);
}
