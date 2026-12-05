import { createContext, useContext } from "react";

/** Whether the pane around this content is the one with focus; true outside any pane. */
export const PaneFocus = createContext(true);

export function usePaneFocused(): boolean {
  return useContext(PaneFocus);
}
