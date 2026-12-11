//! The current time as the thread picker reads it, re-read on each minute boundary so ages like "5m" stay true.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use kosmos_app::{Kosmos, Timer};
use rune::Tx;

use crate::thread_picker::ThreadPickerView;

const MINUTE_MS: u64 = 60_000;

pub fn unix_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_millis() as f64)
}

fn until_next_minute(now_ms: f64) -> Duration {
    Duration::from_millis(MINUTE_MS - (now_ms as u64 % MINUTE_MS) + 1)
}

/// Reads the time and asks to be woken at the next minute, for as long as the picker is open.
pub fn tick(state: &mut Kosmos, tx: &mut Tx) {
    if !state.thread_picker.open {
        return;
    }
    let now = unix_ms();
    state.features.get_mut::<ThreadPickerView>().now = Some(now);
    state.timers.arm(Timer::Clock, until_next_minute(now), tick, tx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_reading_is_just_past_the_minute() {
        assert_eq!(until_next_minute(60_000.0 * 7.0 + 59_000.0), Duration::from_millis(1_001));
        assert_eq!(until_next_minute(60_000.0 * 7.0), Duration::from_millis(60_001));
    }
}
