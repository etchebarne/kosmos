import { PanelLeft, PanelLeftClose } from "lucide-react";
import { useSidebar } from "../../stores/sidebar-store.ts";
import { Button } from "../ui/button.tsx";

/** Pinned to the window's top-left corner, so it stays put whether the sidebar is open or not. */
export function SidebarToggle() {
  const open = useSidebar((state) => state.open);
  return (
    <div className="pointer-events-none fixed top-0 left-3 z-50 flex h-10 items-center">
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Toggle sidebar"
        aria-pressed={open}
        title="Toggle sidebar (Ctrl+B)"
        onClick={() => useSidebar.getState().toggle()}
        className="pointer-events-auto [-webkit-app-region:no-drag]"
      >
        {open ? <PanelLeftClose className="size-4" /> : <PanelLeft className="size-4" />}
      </Button>
    </div>
  );
}
