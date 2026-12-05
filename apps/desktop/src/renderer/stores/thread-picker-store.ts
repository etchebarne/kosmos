import { create } from "zustand";

interface ThreadPickerState {
  readonly open: boolean;
  /** Where a picked thread opens; null for the active pane. */
  readonly paneId: string | null;
  show(paneId?: string | null): void;
  close(): void;
}

/** The dialog that brings a thread from any agent's history into a tab. */
export const useThreadPicker = create<ThreadPickerState>((set) => ({
  open: false,
  paneId: null,
  show: (paneId = null) => set({ open: true, paneId }),
  close: () => set({ open: false }),
}));
