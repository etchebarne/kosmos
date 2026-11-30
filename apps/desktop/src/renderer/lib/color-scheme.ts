const NO_TRANSITIONS = "*,*::before,*::after{transition:none!important}";

/** Radix and shadcn both key dark mode off a `.dark` class, so mirror the OS preference onto it. */
export function followSystemColorScheme(): void {
  const query = window.matchMedia("(prefers-color-scheme: dark)");
  const apply = () => withoutTransitions(() => document.documentElement.classList.toggle("dark", query.matches));
  apply();
  query.addEventListener("change", apply);
}

/**
 * A theme switch would otherwise animate every transitioned color at once, and a window that isn't
 * painting (hidden at startup, occluded) can leave those transitions stuck on the old theme.
 */
function withoutTransitions(change: () => void): void {
  const style = document.createElement("style");
  style.textContent = NO_TRANSITIONS;
  document.head.append(style);
  change();
  // Flush every element's style while transitions are off, so removing the rule has nothing to animate.
  void document.documentElement.offsetHeight;
  style.remove();
}
