import { useEffect, useState } from "react";
import { nextTickDelay } from "./usage-presentation.ts";

/**
 * The current time, re-read only when a countdown label would change: one timeout per boundary
 * instead of a ticking interval, so an idle status bar costs nothing.
 */
export function useResetCountdown(resetTimes: readonly (number | null)[]): number {
  const [now, setNow] = useState(Date.now);
  const times = resetTimes.filter((time): time is number => time !== null);
  const key = times.join(",");
  useEffect(() => {
    const delay = nextTickDelay(Date.now(), times);
    if (delay === null) return;
    const timer = setTimeout(() => setNow(Date.now()), delay);
    return () => clearTimeout(timer);
    // `key` stands for `times`, which is a new array every render.
  }, [key, now]);
  return now;
}
