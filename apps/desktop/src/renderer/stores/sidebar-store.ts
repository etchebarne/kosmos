import { create } from "zustand";
import { DEFAULT_SIDEBAR_WIDTH, MIN_SIDEBAR_WIDTH } from "../components/sidebar/sidebar-width.ts";

/** Per window and per device, like a pane's size in any editor; never worth a round trip to the server. */
const WIDTH_KEY = "kosmos.sidebar.width";
const OPEN_KEY = "kosmos.sidebar.open";

interface SidebarState {
  readonly open: boolean;
  /** The width it opens at; a drag only commits here on release. */
  readonly width: number;
  setOpen(open: boolean): void;
  toggle(): void;
  setWidth(width: number): void;
  resetWidth(): void;
}

export const useSidebar = create<SidebarState>((set, get) => ({
  open: remembered(OPEN_KEY) !== "false",
  width: Math.max(MIN_SIDEBAR_WIDTH, Number(remembered(WIDTH_KEY)) || DEFAULT_SIDEBAR_WIDTH),
  setOpen(open) {
    remember(OPEN_KEY, String(open));
    set({ open });
  },
  toggle() {
    get().setOpen(!get().open);
  },
  setWidth(width) {
    remember(WIDTH_KEY, String(Math.round(width)));
    set({ width });
  },
  resetWidth() {
    remember(WIDTH_KEY, null);
    set({ width: DEFAULT_SIDEBAR_WIDTH });
  },
}));

// Storage can be missing or refuse writes (private windows, full quota); the defaults still work.
function remembered(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function remember(key: string, value: string | null): void {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    // Not remembered this time; nothing else depends on it.
  }
}
