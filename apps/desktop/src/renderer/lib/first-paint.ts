import { useEffect, useState } from "react";

/**
 * True once the fonts are in and a frame has reached the screen. An entrance started earlier
 * plays its first stretch while the window is still busy launching, so it shows up half done and
 * then swaps fonts mid-motion.
 */
export function useFirstPaint(): boolean {
  const [painted, setPainted] = useState(false);
  useEffect(() => {
    let cancelled = false;
    let frame = 0;
    void document.fonts.ready.then(() => {
      // The first callback runs before its frame paints; the second runs once it has.
      frame = requestAnimationFrame(() => {
        frame = requestAnimationFrame(() => !cancelled && setPainted(true));
      });
    });
    return () => {
      cancelled = true;
      cancelAnimationFrame(frame);
    };
  }, []);
  return painted;
}
