//! Work in progress: a turning arc. Rune holds it still under reduced motion.

use rune::{El, LoopSpec, icon};

use crate::design::Design;
use crate::icons::LOADER_CIRCLE;
use crate::spacing::ICON;

/// One turn, in seconds.
const TURN: f64 = 1.0;

/// `label` says what is being waited on, for screen readers.
pub fn spinner(label: impl Into<String>, design: &Design) -> El {
    sized_spinner(label, ICON, design)
}

pub fn sized_spinner(label: impl Into<String>, size: f32, design: &Design) -> El {
    icon(&LOADER_CIRCLE, size).color(design.theme.muted_foreground).looping(LoopSpec::rotation(TURN)).role("status").label(label)
}
