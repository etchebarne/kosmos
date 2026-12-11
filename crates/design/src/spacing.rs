//! The spacing scale: every gap, padding and size is a multiple of one 4 point step.

pub const STEP: f32 = 4.0;

/// `steps` of the scale in points, fractions included: `space(1.5)` is 6, `space(8.0)` is 32.
pub const fn space(steps: f32) -> f32 {
    steps * STEP
}

/// Icons beside text, by the text they sit next to.
pub const ICON_XS: f32 = space(3.0);
pub const ICON_SM: f32 = space(3.5);
pub const ICON: f32 = space(4.0);
