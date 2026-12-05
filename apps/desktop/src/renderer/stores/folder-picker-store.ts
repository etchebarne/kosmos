import { create } from "zustand";

interface FolderPickerState {
  readonly open: boolean;
  /** Opens the browser of the server's folders; resolves with the one chosen, or null when dismissed. */
  ask(): Promise<string | null>;
  settle(path: string | null): void;
}

let answer: ((path: string | null) => void) | null = null;

/** Stands in for the OS folder dialog when the server's disk isn't this machine's. */
export const useFolderPicker = create<FolderPickerState>((set) => ({
  open: false,
  ask() {
    answer?.(null);
    set({ open: true });
    return new Promise((resolve) => (answer = resolve));
  },
  settle(path) {
    answer?.(path);
    answer = null;
    set({ open: false });
  },
}));
