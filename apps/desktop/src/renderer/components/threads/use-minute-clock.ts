import { useEffect, useState } from "react";

/** The current time, re-read on each minute boundary so ages like "5m" stay true. */
export function useMinuteClock(): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setTimeout(() => setNow(Date.now()), 60_000 - (Date.now() % 60_000) + 1);
    return () => clearTimeout(timer);
  }, [now]);
  return now;
}
