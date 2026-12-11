//! How things move: the theme's one easing, and the springs that stand in for its CSS transitions.
//! Rune swaps every one of these for a fade, or nothing, when the OS asks for reduced motion.

use rune::{Beat, Curve, Easing, Edge, El, Sequence, Spring, SpringPair, Transition, row};

/// The curve every CSS transition used: quick off the mark, long settle.
pub const EASE_OUT_STRONG: Easing = Easing::cubic(0.23, 1.0, 0.32, 1.0);

/// Colors changing under the pointer, 150 ms on the web.
pub fn hover_curve() -> Curve {
    Curve::tween(0.15, EASE_OUT_STRONG)
}

/// Controls changing state: a spring that settles like the 150 ms ease-out it replaces.
pub const CONTROL: Spring = Spring::new(0.2, 0.0);

/// Anchored popups, 100 ms on the web.
pub const POPUP: Spring = Spring::new(0.16, 0.0);

/// Rows opening to show more.
pub const DISCLOSURE: Spring = Spring::new(0.25, 0.0);

/// A dialog arrives in 250 ms and leaves in 150.
pub const DIALOG: SpringPair = SpringPair::new(Spring::new(0.3, 0.0), Spring::new(0.2, 0.0));

/// A one-off entrance, 500 ms on the web.
pub const ENTRANCE: Spring = Spring::new(0.55, 0.0);

/// How far a pressed control sinks: felt under the pointer, too little to read as movement.
const PRESSED: f32 = 0.97;

/// "Not yet": a quick shake side to side, 240 ms in all, settling where it started.
const SHAKE: &[Beat] = &[
    Beat::new(0.0),
    Beat::new(0.06).translate(-4.0, 0.0).easing(EASE_OUT_STRONG),
    Beat::new(0.14).translate(4.0, 0.0).easing(EASE_OUT_STRONG),
    Beat::new(0.24).easing(EASE_OUT_STRONG),
];

pub fn dialog() -> Transition {
    Transition::scale(0.96).springs(DIALOG)
}

/// A one-off entrance: fades in while rising `from` points into place, after `delay` seconds.
pub fn rise_in(e: El, from: f32, delay: f32) -> El {
    let rise = Transition::offset(0.0, from).combined(Transition::opacity());
    e.transition(Transition::asymmetric(rise, Transition::none()).springs(SpringPair::new(ENTRANCE, Spring::NONE))).enter_delay(delay)
}

/// Gives `e` a press that answers the pointer: it sinks a little while held.
pub fn pressable(e: El) -> El {
    e.press_scale(PRESSED)
}

/// `e`, shaken once each time `count` goes up: a refusal felt where the user pressed. `key`
/// names the spot, since a new key is what replays the shake.
pub fn shake(e: El, key: &str, count: u32) -> El {
    // Swapped whole, never crossfaded: the new key is only there to start the shake again.
    let host = row().key(format!("{key}/shake-{count}")).transition(Transition::none()).instant_entrances();
    let host = if count == 0 { host } else { host.sequence(Sequence::new(SHAKE)) };
    host.child(e)
}

/// Gives `e` the theme's hover timing both ways.
pub fn eased_hover(e: El) -> El {
    e.hover_motion(hover_curve(), hover_curve())
}

/// A bar filling from its start when it first appears; later changes ride its own spring instead.
pub fn fill_in(e: El) -> El {
    let fill = Transition::asymmetric(Transition::reveal(Edge::Leading), Transition::none());
    e.transition(fill.springs(SpringPair::new(Spring::new(0.6, 0.0), Spring::NONE))).enter_delay(0.08)
}
