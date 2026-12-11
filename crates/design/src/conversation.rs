//! Conversation: what only a chat needs. Text that shimmers while the agent is busy, and content
//! cut short that fades out at its foot. A diff's line colors are `Theme::diff_added` and `diff_removed`.

use std::f32::consts::PI;

use rune::{El, LoopSpec, TextStyle, el, row, text};

use crate::theme::Theme;

/// One sweep of the highlight, in seconds.
const SWEEP: f64 = 1.6;

/// The highlight is this share of the label wide.
const BAND: f32 = 0.6;

/// A highlight sweeping across muted text: the agent is working on this. Under reduced motion
/// Rune holds the loop still, which leaves the muted text.
pub fn shimmer_text(label: &str, style: TextStyle, theme: &Theme) -> El {
    let (width, _) = rune::text::measure(label, &[], style, None);
    let muted = text(label).font(style).color(theme.muted_foreground);
    row().child(muted).child(sheen(label, style, width, theme)).label(label)
}

/// A soft-edged window sliding across the label; the bright copy inside slides back by as much,
/// so it stays on the letters under it.
fn sheen(label: &str, style: TextStyle, width: f32, theme: &Theme) -> El {
    let band = width * BAND;
    let sweep = |from: f32, to: f32| LoopSpec::slide(SWEEP, [from, 0.0], [to, 0.0]).easing(rune::Easing::LINEAR);
    let lit = text(label).font(style).color(theme.foreground).absolute(0.0, 0.0);
    let copy = el().absolute(0.0, 0.0).w(band).h_full().looping(sweep(1.0, -width / band)).child(lit);
    el().absolute(0.0, 0.0).w(band).h_full().clip_fade(band / 2.0, 0.0, band / 2.0, 0.0).looping(sweep(-1.0, width / band)).child(copy).a11y_hidden()
}

/// Content cut short fades out over its last 28 points instead of ending on a hard edge.
pub fn fade_out_bottom(e: El, height: f32) -> El {
    let solid = (1.0 - 28.0 / height.max(28.0)).clamp(0.0, 1.0);
    e.mask_linear(PI, [(0.0, 1.0), (solid, 1.0), (1.0, 0.0)])
}
