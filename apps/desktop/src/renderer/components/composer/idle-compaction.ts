import { type ChatState, IDLE_COMPACTION_MIN_TOKENS, type IdleCompaction } from "@kosmos/contracts";
import { useEffect, useState } from "react";

/**
 * How many tokens of history a message would carry uncached, when that's worth compacting first:
 * a long thread come back to after its cache ran out. Null when there's nothing to offer.
 */
export function idleCompactionOffer(state: ChatState, mode: IdleCompaction, now: number): number | null {
  if (mode !== "onReturn" || state.status !== "idle" || state.queued.length > 0) return null;
  const used = state.usage?.used ?? 0;
  const cold = state.cacheExpiresAt !== null && now >= state.cacheExpiresAt;
  return cold && used >= IDLE_COMPACTION_MIN_TOKENS ? used : null;
}

/** The time, read again once `at` has passed, for whatever changes at that moment. */
export function useNowPast(at: number | null): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    setNow(Date.now());
    if (at === null || at <= Date.now()) return;
    const timer = setTimeout(() => setNow(Date.now()), at - Date.now());
    return () => clearTimeout(timer);
  }, [at]);
  return now;
}
