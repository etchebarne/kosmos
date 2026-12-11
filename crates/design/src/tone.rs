//! Tone: how close something is to a limit, as a color. Fills, washes and glows are all derived
//! from it here, so components never mix colors by hand.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use rune::{Color, El, Shadow, el};

use crate::corners::FULL;
use crate::mixing::{fade, mix};
use crate::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tone {
    Healthy,
    Warning,
    Urgent,
}

/// One tone, resolved against a theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToneColors {
    pub tone: Color,
    pub fill_from: Color,
    pub fill_to: Color,
    /// How strongly the tone glows, 0 to 1.
    pub glow: f32,
}

impl Tone {
    pub fn colors(self, theme: &Theme) -> ToneColors {
        match self {
            Tone::Healthy => ToneColors {
                tone: theme.muted_foreground,
                fill_from: mix(theme.popover, theme.foreground, 0.82),
                fill_to: mix(theme.popover, theme.foreground, 0.62),
                glow: 0.15,
            },
            Tone::Warning => lit(theme.warning),
            Tone::Urgent => lit(theme.destructive),
        }
    }
}

fn lit(tone: Color) -> ToneColors {
    ToneColors { tone, fill_from: mix(tone, Color::WHITE, 0.3), fill_to: tone, glow: 0.45 }
}

impl ToneColors {
    /// A bar's fill, lit toward its start; opaque, so anything drawn under it never shows through.
    pub fn fill(self, e: El) -> El {
        e.fill(self.fill_to).linear_gradient(FRAC_PI_2, [(0.0, self.fill_from), (1.0, self.fill_to)])
    }

    pub fn glow(self, e: El) -> El {
        e.box_shadow(Shadow { blur: 14.0, color: fade(self.tone, self.glow), ..Shadow::default() })
    }

    /// The tone as light falling from the top-left corner of a `width` by `height` surface.
    pub fn halo(self, e: El, width: f32, height: f32) -> El {
        let stops = [(0.0, fade(self.tone, 0.14)), (0.6, self.tone.alpha(0.0)), (1.0, self.tone.alpha(0.0))];
        e.radial_gradient([0.0, 0.0], [width * 1.2, height * 0.9], stops)
    }

    /// Fine stripes over a faint wash of the tone, so a forecast reads as one shape rather than
    /// loose slivers. Rune has no repeating gradient, so the stripes are bars the box clips.
    pub fn stripes(self, width: f32, height: f32, stripe: f32) -> El {
        let pitch = stripe * 2.0 * std::f32::consts::SQRT_2;
        let count = ((width + height) / pitch).ceil() as usize + 1;
        let bars = (0..count).map(|index| self.stripe(index as f32 * pitch - height, height, stripe));
        el().size(width, height).fill(fade(self.tone, 0.14)).clip_rounded(0.0).children(bars)
    }

    fn stripe(self, left: f32, height: f32, stripe: f32) -> El {
        let reach = height * 3.0;
        el().absolute(left + height / 2.0, (height - reach) / 2.0).size(stripe, reach).rotate(FRAC_PI_4).fill(fade(self.tone, 0.45))
    }
}

/// A track for a tone's bar to fill, and the bar at `share` of it.
pub fn meter(track: El, colors: ToneColors, share: f32) -> El {
    let bar = colors.fill(el().h_full().w_frac(share.clamp(0.0, 1.0)).radius(FULL));
    track.radius(FULL).child(bar)
}
