//! Whether the roster is open, and the moment its countdowns are worded for. The clock is re-read
//! only when a countdown's label would change, and only while the roster shows one: one timer per
//! boundary instead of a ticking interval, so an idle status bar costs nothing.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use kosmos_app::{Kosmos, Timer};
use rune::{El, Tx, el};

use crate::presentation::{countdown_times, next_tick_delay};

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct RosterView {
    pub open: bool,
    /// Unix milliseconds, as of the last time a countdown's label changed.
    pub now: f64,
}

pub fn roster_view(state: &Kosmos) -> RosterView {
    state.features.get::<RosterView>().copied().unwrap_or_default()
}

pub fn toggle(state: &mut Kosmos, tx: &mut Tx) {
    if roster_view(state).open { close(state, tx) } else { open(state, tx) }
}

pub fn open(state: &mut Kosmos, tx: &mut Tx) {
    state.features.get_mut::<RosterView>().open = true;
    read_clock(state, tx);
}

pub fn close(state: &mut Kosmos, tx: &mut Tx) {
    state.features.get_mut::<RosterView>().open = false;
    state.timers.cancel(Timer::UsageCountdown, tx);
}

/// Mounted inside the open roster and keyed by its countdowns, so readings that arrive while it
/// is open are counted down from the moment they land rather than from the last tick.
pub fn countdown_watch(state: &Kosmos) -> El {
    let stamp = all_countdown_times(state).iter().fold(0_u64, |stamp, time| stamp.rotate_left(7) ^ time.to_bits());
    el().key(format!("usage-countdowns-{stamp:x}")).size(0.0, 0.0).a11y_hidden().on_mount(read_clock)
}

/// Words the countdowns for this moment, and comes back when the next one changes.
fn read_clock(state: &mut Kosmos, tx: &mut Tx) {
    if !roster_view(state).open {
        return;
    }
    let now = unix_ms();
    state.features.get_mut::<RosterView>().now = now;
    match next_tick_delay(now, &all_countdown_times(state)) {
        Some(delay) => state.timers.arm(Timer::UsageCountdown, Duration::from_secs_f64(delay / 1_000.0), read_clock, tx),
        None => state.timers.cancel(Timer::UsageCountdown, tx),
    }
}

fn all_countdown_times(state: &Kosmos) -> Vec<f64> {
    state.usage.snapshot.providers.iter().flat_map(|usage| countdown_times(&usage.windows)).collect()
}

fn unix_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64() * 1_000.0)
}
