//! Where a window is heading at this pace.

use kosmos_contracts::ForecastedWindow;
use kosmos_design::corners::FULL;
use kosmos_design::mixing::fade;
use kosmos_design::spacing::space;
use kosmos_design::tone::Tone;
use kosmos_design::typography::medium;
use kosmos_design::Theme;
use rune::{Color, El, el, row, text};

use crate::presentation::{pace_of, pace_text, pace_tone};

/// Nothing while it's too early in the window to tell.
pub fn pace_pill(window: &ForecastedWindow, now: f64, theme: &Theme) -> Option<El> {
    let pace = pace_of(window, now)?;
    let (wash, ink) = pill_colors(pace_tone(pace), theme);
    let dot = el().size(space(1.25), space(1.25)).radius(FULL).fill(ink).a11y_hidden();
    let words = text(pace_text(pace)).font(medium(theme.text.caption)).color(ink).nowrap();
    Some(row().key("pace").h(space(4.5)).center_y().gap(space(1.5)).px(space(2.0)).radius(FULL).fill(wash).child(dot).child(words))
}

fn pill_colors(tone: Tone, theme: &Theme) -> (Color, Color) {
    let (status, ink) = match tone {
        Tone::Healthy => (theme.success, theme.success_foreground),
        Tone::Warning => (theme.warning, theme.warning_foreground),
        Tone::Urgent => (theme.destructive, theme.destructive_foreground),
    };
    (fade(status, 0.15), ink)
}
