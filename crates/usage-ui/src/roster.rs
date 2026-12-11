//! The usage popover: the featured agent's card over one row per agent, most used first.

use kosmos_app::stores::shell::SettingsSection;
use kosmos_app::{Kosmos, stores::usage};
use kosmos_contracts::{AgentId, ForecastedWindow, ProviderUsage};
use kosmos_design::mixing::fade;
use kosmos_design::spacing::space;
use kosmos_design::typography::{MEDIUM, SEMIBOLD, medium, tabular, weighted};
use kosmos_design::{Design, Theme, agent_logos::agent_logo, icons, motion};
use rune::{El, LoopSpec, Tx, col, el, hairline, icon, row, text};
use rune_kit::headless;

use crate::meter::{BarSize, tone_ink, usage_bar};
use crate::picks::{pick_spotlight, usage_picks};
use crate::presentation::{by_most_used, featured_provider, format_reset_duration, shown_window, status_label, usage_tone, whole_percent, window_title};
use crate::roster_view::{self, countdown_watch};
use crate::spotlight::usage_spotlight;

pub const WIDTH: f32 = space(110.0);
const PADDING_X: f32 = space(3.5);
const ROW: f32 = space(9.0);
const RESET_COLUMN: f32 = space(12.0);
const BAR_COLUMN: f32 = space(21.0);
const PERCENT_COLUMN: f32 = space(8.5);

pub fn usage_roster(state: &Kosmos, now: f64, design: &Design) -> El {
    let theme = &design.theme;
    let picks = usage_picks(state);
    let snapshot = &state.usage.snapshot;
    let featured = featured_provider(&snapshot.providers, picks.spotlight);
    let picked = |usage: &ProviderUsage| picks.picked_windows.get(&usage.provider).copied();
    let card = featured.and_then(|usage| usage_spotlight(state, usage, picked(usage), now, WIDTH, design));
    let rows = by_most_used(&snapshot.providers).into_iter().map(|usage| {
        let is_featured = featured.is_some_and(|featured| featured.provider == usage.provider);
        usage_row(state, usage, picked(usage), now, is_featured, theme)
    });
    col()
        .key("usage-roster-body")
        .w(WIDTH)
        .child(countdown_watch(state))
        .child(header(snapshot.refreshing, theme))
        .child(card.unwrap_or_else(|| hairline(theme.border)))
        .child(col().pt(space(0.5)).pb(space(1.5)).children(rows))
        .child(hairline(theme.border))
        .child(manage_agents(theme))
}

fn header(refreshing: bool, theme: &Theme) -> El {
    let title = text("Usage").font(weighted(theme.text.label, SEMIBOLD).lh(space(5.0))).color(theme.foreground);
    // The glyph, not its hover box, lines up with the numbers below.
    row().center_y().justify_between().gap(space(2.0)).pl(PADDING_X).pr(PADDING_X - space(1.0)).py(space(2.5)).child(title).child(refresh_button(refreshing, theme))
}

fn refresh_button(refreshing: bool, theme: &Theme) -> El {
    let glyph = icon(&icons::REFRESH_CW, space(3.0)).color(theme.muted_foreground).group_color(theme.foreground);
    let turning = if refreshing { glyph.looping(LoopSpec::rotation(1.0)) } else { glyph };
    let face = row().key("usage-refresh").size(space(5.0), space(5.0)).center().radius(theme.radius.md).child(turning);
    headless::Button::new(highlighted(face, theme)).label("Refresh usage").on_press(|state: &mut Kosmos| usage::refresh(state, true)).build()
}

/// A row of the popover under the pointer or the keyboard, as a menu highlights its items.
fn highlighted(e: El, theme: &Theme) -> El {
    motion::eased_hover(e.hover_fill(theme.accent).hover_group().focus_ring(1.0, -1.0, theme.ring))
}

fn manage_agents(theme: &Theme) -> El {
    let face = row()
        .key("usage-manage-agents")
        .w_full()
        .center_y()
        .justify_between()
        .px(PADDING_X)
        .py(space(2.5))
        .child(text("Manage Agents…").font(theme.text.label).color(theme.foreground))
        .child(icon(&icons::CHEVRON_RIGHT, space(3.5)).color(theme.muted_foreground));
    headless::Button::new(highlighted(face, theme)).on_press(open_agent_settings).build()
}

fn open_agent_settings(state: &mut Kosmos, tx: &mut Tx) {
    roster_view::close(state, tx);
    state.shell.open_settings(SettingsSection::Agents);
}

fn row_frame(agent: AgentId) -> El {
    row().key(format!("usage-row-{agent:?}")).h(ROW).w_full().center_y().gap(space(2.5)).px(PADDING_X)
}

/// The agent's name with a quieter word after it; the word gives way first when the row is narrow.
fn named(name: &str, detail: String, theme: &Theme) -> El {
    let name = text(name).font(medium(theme.text.label)).color(theme.foreground).nowrap();
    let detail = text(detail).font(theme.text.label).color(theme.muted_foreground).truncate();
    row().grow(1.0).min_w(0.0).center_y().gap(space(1.5)).child(name).child(detail)
}

/// One agent by its shown window; choosing it features it in the card above.
fn usage_row(state: &Kosmos, usage: &ProviderUsage, picked: Option<u32>, now: f64, featured: bool, theme: &Theme) -> El {
    let name = state.agents.name(usage.provider);
    let logo = agent_logo(usage.provider, space(4.0)).color(theme.foreground);
    let Some(window) = shown_window(usage, picked) else {
        return row_frame(usage.provider).child(logo).child(named(&name, status_label(usage, &name), theme));
    };
    let agent = usage.provider;
    let face = row_frame(agent)
        .children(featured.then(|| featured_marker(theme)))
        .child(logo)
        .child(named(&name, window_title(window.window.window_minutes), theme))
        .child(reset_cell(window, now, theme))
        .child(usage_bar(window, &format!("{name} usage"), BarSize::small(BAR_COLUMN), theme))
        .child(percent_cell(window, theme));
    let rest = if featured { face.fill(fade(theme.foreground, 0.05)) } else { face };
    headless::Button::new(highlighted(rest, theme)).pressed(featured).on_press(move |state: &mut Kosmos, tx: &mut Tx| pick_spotlight(state, tx, agent)).build()
}

fn featured_marker(theme: &Theme) -> El {
    let inset = space(2.5);
    el().absolute(0.0, inset).size(space(0.5), ROW - 2.0 * inset).corners([0.0, theme.radius.sm, theme.radius.sm, 0.0]).fill(theme.foreground).a11y_hidden()
}

fn reset_cell(window: &ForecastedWindow, now: f64, theme: &Theme) -> El {
    let countdown = window.window.resets_at.map(|resets_at| {
        text(format_reset_duration(resets_at - now)).font(tabular(theme.text.caption)).color(theme.faint_foreground).nowrap()
    });
    row().w(RESET_COLUMN).justify_end().children(countdown)
}

fn percent_cell(window: &ForecastedWindow, theme: &Theme) -> El {
    let ink = tone_ink(usage_tone(window.window.used_percent), theme);
    let percent = text(format!("{}%", whole_percent(window.window.used_percent))).font(tabular(weighted(theme.text.xs, MEDIUM))).color(ink);
    row().w(PERCENT_COLUMN).justify_end().child(percent)
}
