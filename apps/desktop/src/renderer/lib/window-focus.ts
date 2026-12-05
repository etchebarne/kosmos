/**
 * Reports whether someone can see the window now, and again each time that changes. Used to do
 * background work (polling, rescans) only while it's looked at. Returns the unsubscribe.
 */
export function followWindowFocus(report: (watching: boolean) => void): () => void {
  const update = () => report(isWindowWatched());
  window.addEventListener("focus", update);
  window.addEventListener("blur", update);
  document.addEventListener("visibilitychange", update);
  update();
  return () => {
    window.removeEventListener("focus", update);
    window.removeEventListener("blur", update);
    document.removeEventListener("visibilitychange", update);
  };
}

/** Whether someone can see the window right now. */
export function isWindowWatched(): boolean {
  return document.hasFocus() && document.visibilityState === "visible";
}
