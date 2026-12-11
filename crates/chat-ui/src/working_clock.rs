//! The lines that head and end a running turn, and the clock that keeps the first one counting.

use std::time::Duration;

use kosmos_app::{Kosmos, Timer};
use kosmos_design::conversation::shimmer_text;
use kosmos_design::spacing::{ICON_SM, space};
use kosmos_design::{Theme, icons};
use rune::{El, Tx, icon, row};

use crate::chat_layout::effect;
use crate::chat_presentation::format_elapsed;

const SECOND: f64 = 1000.0;

fn line() -> El {
    row().w_full().center_y().gap(space(2.0)).py(space(1.0))
}

/// The view is drawn again when the wall clock's second turns; nothing else changes.
fn tick(_state: &mut Kosmos, _tx: &mut Tx) {}

fn await_next_second(now: f64) -> impl Fn(&mut Kosmos, &mut Tx) {
    let wait = Duration::from_secs_f64((SECOND - now % SECOND + 1.0) / SECOND);
    move |state, tx| state.timers.arm(Timer::Clock, wait, tick, tx)
}

/// Mounted anew each second it is on screen, which is what keeps the clock going: a turn nobody
/// is looking at mounts nothing, so nothing ticks for it.
fn second_hand(thread_id: &str, now: f64) -> El {
    effect(format!("{thread_id}/clock/{}", (now / SECOND).floor())).on_mount(await_next_second(now))
}

/// Heads the running turn: the agent is at it, and for how long.
pub fn working(thread_id: &str, since: f64, now: f64, theme: &Theme) -> El {
    let label = format!("Working for {}", format_elapsed(now - since));
    line().child(shimmer_text(&label, theme.text.sm, theme)).child(second_hand(thread_id, now))
}

/// Heads a turn another app is running: it can be watched here, and nothing says when it began.
pub fn working_elsewhere(theme: &Theme) -> El {
    line().child(shimmer_text("Working in another app", theme.text.sm, theme))
}

/// Ends the running turn while nothing is being written or run.
pub fn thinking(theme: &Theme) -> El {
    line().child(icon(&icons::BRAIN, ICON_SM).color(theme.muted_foreground)).child(shimmer_text("Thinking", theme.text.sm, theme))
}
