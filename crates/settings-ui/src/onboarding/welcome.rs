//! The first thing a new user sees: the mark alone, before the agents' setup. A click skips it.

use std::time::Duration;

use kosmos_app::{Kosmos, Timer};
use kosmos_design::spacing::space;
use kosmos_design::{Design, brand};
use rune::{El, Spring, SpringPair, Transition, Tx, col, el};

/// How long the mark stays up once it is on screen, its entrance included.
const HOLD: Duration = Duration::from_millis(1_600);
/// How long the mark takes to leave; the setup screen comes after it has.
const LEAVE: Duration = Duration::from_millis(300);
const MARK_SIZE: f32 = space(44.0);
const ENTRANCE: Spring = Spring::new(0.7, 0.0);
const DEPARTURE: Spring = Spring::new(0.3, 0.0);

#[derive(Default)]
struct Welcome {
    /// The mark is on its way out.
    leaving: bool,
}

fn hold(state: &mut Kosmos, tx: &mut Tx) {
    state.timers.arm(Timer::Welcome, HOLD, leave, tx);
}

fn leave(state: &mut Kosmos, tx: &mut Tx) {
    let welcome = state.features.get_mut::<Welcome>();
    if welcome.leaving {
        return;
    }
    welcome.leaving = true;
    state.timers.arm(Timer::Welcome, LEAVE, proceed, tx);
}

fn proceed(state: &mut Kosmos, tx: &mut Tx) {
    state.onboarding.welcomed = true;
    // A timer, not input, makes this change, and Rune lands those at once: the setup's entrance
    // would never play.
    tx.animated();
}

pub fn welcome_screen(state: &Kosmos, design: &Design) -> El {
    let theme = &design.theme;
    let leaving = state.features.get::<Welcome>().is_some_and(|welcome| welcome.leaving);
    // Clipped, or the scale-up on leaving would paint past the window.
    col()
        .key("welcome")
        .w_full()
        .h_full()
        .center()
        .pb(space(10.0))
        .fill(theme.background)
        .clip_soft(0.0)
        .on_mount(hold)
        .on_press(leave)
        .children((!leaving).then(|| mark(design)))
}

fn mark(design: &Design) -> El {
    let arrive = Transition::scale(0.9).combined(Transition::opacity());
    let depart = Transition::scale(1.03).combined(Transition::opacity());
    el().key("welcome-mark")
        .transition(Transition::asymmetric(arrive, depart).springs(SpringPair::new(ENTRANCE, DEPARTURE)))
        .child(brand::kosmos_mark(MARK_SIZE).color(design.theme.foreground))
}
