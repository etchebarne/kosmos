//! A window as a bar: filled to what's used, striped on to where the forecast lands.

use kosmos_contracts::ForecastedWindow;
use kosmos_design::corners::FULL;
use kosmos_design::spacing::space;
use kosmos_design::tone::{Tone, ToneColors};
use kosmos_design::{Theme, depth, motion};
use rune::{Color, El, el};

use crate::presentation::{usage_tone, whole_percent};

// Calm while there's room; amber and red only once a limit is near, so color always means something.
pub fn tone_ink(tone: Tone, theme: &Theme) -> Color {
    match tone {
        Tone::Healthy => theme.foreground,
        Tone::Warning => theme.warning,
        Tone::Urgent => theme.destructive,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarSize {
    pub width: f32,
    pub height: f32,
    pub stripe: f32,
}

impl BarSize {
    pub const fn large(width: f32) -> BarSize {
        BarSize { width, height: space(3.0), stripe: 3.0 }
    }

    pub const fn small(width: f32) -> BarSize {
        BarSize { width, height: space(1.25), stripe: 2.0 }
    }
}

/// A track filled to what's used, toned by how close the limit is. Past the fill, stripes reach to
/// where the forecast lands at the reset; they start under the fill so the two read as one bar.
/// `label` says what the bar measures, for screen readers.
pub fn usage_bar(window: &ForecastedWindow, label: &str, size: BarSize, theme: &Theme) -> El {
    let used = whole_percent(window.window.used_percent);
    let projected = window.forecast.map_or(used, |forecast| whole_percent(forecast.projected_percent));
    let track = depth::well(el().size(size.width, size.height).radius(FULL).clip_rounded(FULL), theme);
    track
        .role("meter")
        .label(label)
        .range_value(f64::from(used), 0.0, 100.0)
        .children((projected > used).then(|| forecast_stripes(projected, size, theme)))
        .children((used > 0).then(|| fill(window.window.used_percent, used, size, theme)))
}

fn forecast_stripes(projected: u8, size: BarSize, theme: &Theme) -> El {
    let colors: ToneColors = usage_tone(f64::from(projected)).colors(theme);
    colors.stripes(share_width(projected, size), size.height, size.stripe).absolute(0.0, 0.0).clip_rounded(FULL).a11y_hidden()
}

fn fill(used_percent: f64, used: u8, size: BarSize, theme: &Theme) -> El {
    // Never thinner than it is tall, so a small share still reads as a bar rather than a dot.
    let width = share_width(used, size).max(space(2.0));
    let bar = usage_tone(used_percent).colors(theme).fill(el().size(width, size.height).radius(FULL));
    motion::fill_in(bar.key("fill")).a11y_hidden()
}

fn share_width(percent: u8, size: BarSize) -> f32 {
    size.width * f32::from(percent) / 100.0
}
