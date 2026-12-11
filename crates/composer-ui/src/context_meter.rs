//! How full the model's context is, as a ring; the numbers are on hover.

use kosmos_app::token_count::format_tokens;
use kosmos_contracts::ChatUsage;
use kosmos_design::Design;
use kosmos_design::components::tooltip;
use kosmos_design::spacing::space;
use rune::{El, Icon, el, icon};

/// Past this share of the context, the ring warns.
const NEARLY_FULL: f32 = 0.85;
const SIZE: f32 = space(4.0);

static TRACK: Icon = Icon { name: "context-track", view: 16.0, body: r#"<circle cx="8" cy="8" r="6" stroke="currentColor" stroke-width="2" fill="none"/>"# };

/// None when the agent doesn't say how large its context is.
pub(crate) fn context_meter(usage: Option<&ChatUsage>, key: String, design: &Design, layer: &mut Vec<El>) -> Option<El> {
    let usage = usage?;
    let max = usage.max.filter(|max| *max > 0.0)?;
    let theme = &design.theme;
    let fraction = context_fraction(usage.used, max);
    let label = context_label(usage.used, max);
    let ink = if fraction > NEARLY_FULL { theme.warning } else { theme.muted_foreground };
    let ring = el()
        .key(format!("{key}-ring"))
        .role("img")
        .label(&label)
        .size(SIZE, SIZE)
        .child(icon(&TRACK, SIZE).absolute(0.0, 0.0).color(theme.border))
        .child(icon(arc(fraction), SIZE).absolute(0.0, 0.0).color(ink));
    Some(tooltip(key, ring, label, design, layer))
}

pub(crate) fn context_fraction(used: f64, max: f64) -> f32 {
    (used / max).min(1.0) as f32
}

pub(crate) fn context_label(used: f64, max: f64) -> String {
    format!("{} of {} tokens of context used", format_tokens(used), format_tokens(max))
}

/// How finely the ring is drawn: one arc per step is kept for as long as the app runs.
const STEPS: usize = 50;

/// The filled part of the ring, clockwise from the top, as an icon in the ring's own box.
fn arc(fraction: f32) -> &'static Icon {
    use std::sync::{Mutex, PoisonError};
    static ARCS: Mutex<[Option<&'static Icon>; STEPS + 1]> = Mutex::new([None; STEPS + 1]);
    let step = (fraction.clamp(0.0, 1.0) * STEPS as f32).round() as usize;
    let mut arcs = ARCS.lock().unwrap_or_else(PoisonError::into_inner);
    arcs[step].get_or_insert_with(|| Box::leak(Box::new(Icon { name: "context-arc", view: 16.0, body: Box::leak(arc_path(step).into_boxed_str()) })))
}

fn arc_path(step: usize) -> String {
    if step == 0 {
        return String::new();
    }
    if step == STEPS {
        return TRACK.body.to_owned();
    }
    let angle = step as f32 / STEPS as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
    let (x, y) = (8.0 + 6.0 * angle.cos(), 8.0 + 6.0 * angle.sin());
    let large = u8::from(step > STEPS / 2);
    format!(r#"<path d="M8 2A6 6 0 {large} 1 {x:.3} {y:.3}" stroke="currentColor" stroke-width="2" stroke-linecap="round" fill="none"/>"#)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_fills_with_the_context_and_never_overflows() {
        assert_eq!(context_fraction(50_000.0, 200_000.0), 0.25);
        assert_eq!(context_fraction(300_000.0, 200_000.0), 1.0);
    }

    #[test]
    fn the_label_says_both_numbers() {
        assert_eq!(context_label(41_200.0, 200_000.0), "41k of 200k tokens of context used");
        assert_eq!(context_label(940.0, 1_000_000.0), "940 of 1.0M tokens of context used");
    }

    #[test]
    fn an_empty_ring_draws_nothing_and_a_full_one_closes() {
        assert_eq!(arc_path(0), "");
        assert_eq!(arc_path(STEPS), TRACK.body);
        assert!(arc_path(STEPS / 2).contains("A6 6 0 0 1 8.000 14.000"));
        assert!(arc_path(STEPS / 2 + 1).contains("A6 6 0 1 1 "));
    }
}
