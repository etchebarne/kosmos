import { useEffect, useState } from "react";

/** Whether Ctrl or ⌘ is down right now, the key that flips what a follow-up message does. */
export function useAlternateModifier(): boolean {
  const [held, setHeld] = useState(false);
  useEffect(() => {
    const read = (event: KeyboardEvent | MouseEvent) => setHeld(event.ctrlKey || event.metaKey);
    const release = () => setHeld(false);
    window.addEventListener("keydown", read);
    window.addEventListener("keyup", read);
    // A click can arrive with the key already down, pressed while another window had the keys.
    window.addEventListener("pointerdown", read, true);
    window.addEventListener("blur", release);
    return () => {
      window.removeEventListener("keydown", read);
      window.removeEventListener("keyup", read);
      window.removeEventListener("pointerdown", read, true);
      window.removeEventListener("blur", release);
    };
  }, []);
  return held;
}
