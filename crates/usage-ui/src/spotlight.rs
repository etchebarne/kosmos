//! The featured agent: one window at a time, big. Every part has a fixed height, so switching
//! agents or windows never moves anything.

use kosmos_app::Kosmos;
use kosmos_contracts::{AgentId, ForecastedWindow, ProviderUsage};
use kosmos_design::mixing::fade;
use kosmos_design::spacing::space;
use kosmos_design::typography::{MEDIUM, SEMIBOLD, medium, tabular, weighted};
use kosmos_design::{Design, Theme, agent_logos::agent_logo, depth, motion};
use rune::{El, Orientation, TextStyle, Tx, col, el, row, text};
use rune_kit::headless::{RadioGroup, RadioItem, RadioItemState};

use crate::meter::{BarSize, usage_bar};
use crate::pace_pill::pace_pill;
use crate::picks::pick_window;
use crate::presentation::{format_plan, format_reset_duration, shown_window, usage_tone, whole_percent, window_title};

const MARGIN_X: f32 = space(2.5);
const PADDING_X: f32 = space(3.5);
const PADDING_Y: f32 = space(3.0);
const HEADER: f32 = space(5.0);
const FIGURES: f32 = space(14.0);
const PICKER: f32 = space(5.5);

/// The card, `width` wide including its margins; None when the agent has no window to show.
pub fn usage_spotlight(state: &Kosmos, usage: &ProviderUsage, picked: Option<u32>, now: f64, width: f32, design: &Design) -> Option<El> {
    let theme = &design.theme;
    let window = shown_window(usage, picked)?;
    let name = state.agents.name(usage.provider);
    let inner = width - 2.0 * (MARGIN_X + PADDING_X);
    let bar_label = format!("{name} {} usage", window_title(window.window.window_minutes));
    let card = depth::surface(col().key("usage-spotlight").radius(theme.radius.lg).px(PADDING_X).py(PADDING_Y).clip_rounded(theme.radius.lg), theme)
        .child(halo(window, width - 2.0 * MARGIN_X, theme))
        .child(header(usage, &name, window, now, theme))
        .child(figures(usage, window, now, theme))
        .child(usage_bar(window, &bar_label, BarSize::large(inner), theme));
    Some(el().px(MARGIN_X).pb(space(1.5)).child(card.w(width - 2.0 * MARGIN_X)))
}

fn card_height() -> f32 {
    2.0 * PADDING_Y + HEADER + space(2.0) + FIGURES + space(2.5) + space(3.0)
}

fn halo(window: &ForecastedWindow, width: f32, theme: &Theme) -> El {
    let colors = usage_tone(window.window.used_percent).colors(theme);
    colors.halo(el().absolute(0.0, 0.0).size(width, card_height()), width, card_height()).a11y_hidden()
}

fn header(usage: &ProviderUsage, name: &str, window: &ForecastedWindow, now: f64, theme: &Theme) -> El {
    let plan = format_plan(usage.plan.as_deref(), usage.provider).map(|plan| text(plan).font(theme.text.label).color(theme.muted_foreground).nowrap());
    let agent = row()
        .min_w(0.0)
        .center_y()
        .gap(space(1.5))
        .child(agent_logo(usage.provider, space(4.0)).color(theme.foreground))
        .child(text(name).font(medium(theme.text.label)).color(theme.foreground).nowrap())
        .children(plan);
    row().h(HEADER).center_y().justify_between().gap(space(2.0)).child(agent).children(pace_pill(window, now, theme))
}

fn figures(usage: &ProviderUsage, window: &ForecastedWindow, now: f64, theme: &Theme) -> El {
    let resets = window.window.resets_at.map(|resets_at| resets_in(resets_at - now, theme));
    let side = col().items_end().gap(space(2.0)).child(window_picker(usage, window, theme)).children(resets);
    row().h(FIGURES).mt(space(2.0)).mb(space(2.5)).items_end().justify_between().child(used_figure(window, theme)).child(side)
}

fn display_number(theme: &Theme) -> TextStyle {
    let display = tabular(weighted(theme.text.display, SEMIBOLD));
    display.tracking(-0.03 * display.size).lh(0.86 * display.size)
}

fn used_figure(window: &ForecastedWindow, theme: &Theme) -> El {
    let number = text(whole_percent(window.window.used_percent).to_string()).font(display_number(theme)).color(theme.foreground);
    let percent_sign = text("%").font(weighted(theme.text.xl, MEDIUM)).color(fade(theme.foreground, 0.55)).ml(space(0.5));
    let used = text("used").font(theme.text.xs).color(theme.muted_foreground).ml(space(2.0));
    row().key("used").items_baseline().child(number).child(percent_sign).child(used)
}

fn resets_in(remaining_ms: f64, theme: &Theme) -> El {
    let countdown = text(format_reset_duration(remaining_ms)).font(tabular(medium(theme.text.title))).color(theme.foreground).nowrap();
    let words = text("resets in").font(theme.text.caption).color(theme.muted_foreground).nowrap();
    row().key("resets").items_baseline().gap(space(1.0)).child(words).child(countdown)
}

/// With several windows, a switch that sets the one this agent is shown by everywhere; with one, its name.
fn window_picker(usage: &ProviderUsage, shown: &ForecastedWindow, theme: &Theme) -> El {
    if usage.windows.len() < 2 {
        let name = format!("{} limit", window_title(shown.window.window_minutes));
        return row().h(PICKER).center_y().child(text(name).font(theme.text.caption).color(theme.muted_foreground));
    }
    let agent: AgentId = usage.provider;
    let segment_theme = theme.clone();
    let segments = usage.windows.iter().map(|window| RadioItem::new(window.window.window_minutes.to_string(), window_title(window.window.window_minutes)));
    RadioGroup::new("usage-window")
        .label("Limit shown")
        .orientation(Orientation::Horizontal)
        .container(depth::well(row().h(PICKER).center_y().padding(space(0.5)).radius(theme.radius.md), theme))
        .items(segments)
        .selected_id(Some(&shown.window.window_minutes.to_string()))
        .render_item(move |segment| window_segment(segment, &segment_theme))
        .on_select_tx(move |state: &mut Kosmos, _, minutes, tx: &mut Tx| {
            if let Ok(minutes) = minutes.parse() {
                pick_window(state, tx, agent, minutes);
            }
        })
        .build()
}

fn window_segment(segment: RadioItemState<'_>, theme: &Theme) -> El {
    let face = row().h(space(4.5)).center().px(space(2.0)).radius(theme.radius.sm).focus_ring(1.0, 0.0, theme.ring);
    let label = text(segment.label).font(theme.text.caption).nowrap();
    if segment.checked {
        depth::control(face, theme).child(label.color(theme.foreground))
    } else {
        motion::eased_hover(face.hover_group()).child(label.color(theme.muted_foreground).group_color(theme.foreground))
    }
}
