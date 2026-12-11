//! Compacting a long thread before the message that would pay for its whole context again.

use kosmos_contracts::{ChatState, ChatStatus, IDLE_COMPACTION_MIN_TOKENS, IdleCompaction};

/// How many tokens of history a message would carry uncached, when that's worth compacting first:
/// a long thread come back to after its cache ran out. None when there's nothing to offer.
pub fn idle_compaction_offer(state: &ChatState, mode: IdleCompaction, now: f64) -> Option<u64> {
    if mode != IdleCompaction::OnReturn || state.status != ChatStatus::Idle || !state.queued.is_empty() {
        return None;
    }
    let used = state.usage.map_or(0.0, |usage| usage.used);
    let cold = state.cache_expires_at.is_some_and(|expires| now >= expires);
    (cold && used >= IDLE_COMPACTION_MIN_TOKENS as f64).then_some(used as u64)
}
