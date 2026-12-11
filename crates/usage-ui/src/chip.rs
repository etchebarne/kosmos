//! One provider in the status bar: the percentage of the window it's shown by.

use kosmos_contracts::{ProviderUsage, UsageReadingStatus};
use kosmos_design::mixing::fade;
use kosmos_design::spacing::space;
use kosmos_design::typography::{tabular, unit};
use kosmos_design::{Theme, agent_logos::agent_logo, icons};
use rune::{El, Span, icon, rich, row, text};

use crate::presentation::{is_notice, is_stale, is_waiting_for_agent, shown_window, whole_percent};

const LOGO: f32 = space(3.0);

pub fn usage_chip(usage: &ProviderUsage, picked: Option<u32>, theme: &Theme) -> El {
    let chip = match shown_window(usage, picked) {
        Some(window) => reading(usage, window.window.used_percent, theme),
        None => placeholder(usage, theme),
    };
    chip.key(format!("usage-chip-{:?}", usage.provider))
}

fn logo(usage: &ProviderUsage, theme: &Theme) -> El {
    agent_logo(usage.provider, LOGO).color(theme.muted_foreground)
}

fn reading(usage: &ProviderUsage, used_percent: f64, theme: &Theme) -> El {
    let stale = is_stale(usage).then(|| icon(&icons::TRIANGLE_ALERT, space(2.75)).color(theme.faint_foreground).a11y_hidden());
    row().center_y().gap(space(1.25)).child(logo(usage, theme)).child(compact_percent(used_percent, theme)).children(stale)
}

/// A regular-weight bright number with a smaller, dimmer unit.
fn compact_percent(used_percent: f64, theme: &Theme) -> El {
    let number = whole_percent(used_percent).to_string();
    let style = tabular(theme.text.caption);
    let percent_sign = Span::new(number.len(), number.len() + 1).size(unit(style).size).color(fade(theme.foreground, 0.7));
    rich(format!("{number}%"), vec![percent_sign]).font(style).color(theme.foreground).nowrap()
}

fn placeholder(usage: &ProviderUsage, theme: &Theme) -> El {
    let words = |words: &str| text(words).font(theme.text.caption).color(theme.muted_foreground);
    let chip = row().center_y().gap(space(1.0));
    if usage.status == UsageReadingStatus::Idle {
        return chip.child(logo(usage, theme)).child(words("···"));
    }
    if is_notice(usage) {
        return chip.layer_opacity(0.6).child(logo(usage, theme)).child(words("--"));
    }
    if is_waiting_for_agent(usage) {
        return chip.child(logo(usage, theme));
    }
    chip.child(icon(&icons::TRIANGLE_ALERT, space(3.0)).color(theme.muted_foreground).a11y_hidden()).child(logo(usage, theme))
}
