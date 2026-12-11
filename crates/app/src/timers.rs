use std::collections::BTreeMap;
use std::time::Duration;

use rune::{Tx, WakeKey};

use crate::Kosmos;

/// What a timer does once due. A plain function, so arming the same timer twice means one thing.
pub type TimerAction = fn(&mut Kosmos, &mut Tx);

/// One timer per purpose; arming it again moves its deadline, which is what a debounce is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Timer {
    SaveSettings,
    SaveDrafts,
    Heartbeat,
    HeartbeatSilence,
    ServerPatience,
    Clock,
    Welcome,
    /// The usage roster's countdowns, armed only while it is open.
    UsageCountdown,
    /// A thread's cache runs out, which is when compacting it first becomes worth offering.
    IdleCompactionOffer,
    /// The copy button stops saying it copied.
    CopiedMessage,
    /// A single choice answers its question a moment after it's picked.
    QuestionAdvance,
    /// The job terminal's size settling, before the server's terminal is told.
    ResizeJob,
}

impl Timer {
    fn wake_key(self) -> WakeKey {
        WakeKey::new(self as u64)
    }
}

#[derive(Debug, Clone, Copy)]
struct Armed {
    due: f64,
    action: TimerAction,
}

/// Deadlines on the frame clock, run from `poll`. Nothing here ticks while nothing is armed.
#[derive(Debug, Default)]
pub struct Timers {
    armed: BTreeMap<Timer, Armed>,
}

impl Timers {
    pub fn arm(&mut self, timer: Timer, after: Duration, action: TimerAction, tx: &mut Tx) {
        self.armed.insert(timer, Armed { due: tx.clock() + after.as_secs_f64(), action });
        tx.wake_after_key(timer.wake_key(), after);
    }

    pub fn cancel(&mut self, timer: Timer, tx: &mut Tx) {
        self.armed.remove(&timer);
        tx.cancel_wake(timer.wake_key());
    }

    pub fn is_armed(&self, timer: Timer) -> bool {
        self.armed.contains_key(&timer)
    }

    /// Takes what is due by `now`, earliest first; the caller runs them with the state unborrowed.
    fn take_due(&mut self, now: f64) -> Vec<TimerAction> {
        let mut due: Vec<(Timer, Armed)> = self.armed.iter().filter(|(_, armed)| armed.due <= now).map(|(timer, armed)| (*timer, *armed)).collect();
        due.sort_by(|a, b| a.1.due.total_cmp(&b.1.due));
        self.armed.retain(|_, armed| armed.due > now);
        due.into_iter().map(|(_, armed)| armed.action).collect()
    }
}

/// Runs every timer due by `now`. True when any ran, so the frame knows state may have changed.
pub fn run_due_timers(state: &mut Kosmos, now: f64, tx: &mut Tx) -> bool {
    let due = state.timers.take_due(now);
    let ran = !due.is_empty();
    due.into_iter().for_each(|action| action(state, tx));
    ran
}
