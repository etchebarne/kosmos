//! One tab in a pane's strip: click to show it, drag it anywhere, middle-click or × to close it.

use kosmos_app::Kosmos;
use kosmos_app::workspace_commands::close_tab;
use kosmos_contracts::{AgentId, Tab};
use kosmos_design::agent_logos::labelled_agent_logo;
use kosmos_design::corners::FULL;
use kosmos_design::mixing::fade;
use kosmos_design::spacing::{ICON_SM, space};
use kosmos_design::{Design, Theme, depth, icons};
use std::rc::Rc;

use rune::{Color, El, Tx, el, icon, row, text};

use crate::element_key::keyed;
use crate::activity_mark::{activity_mark, activity_of, thread_summary};
use crate::tab_drag::{DraggedTab, PaneTarget};
use crate::tab_flight::{draggable, in_flight, tab_key};

const MIN_WIDTH: f32 = 112.0;
const MAX_WIDTH: f32 = 224.0;
const LOGO: f32 = 13.0;

/// Which side of a tab a dragged one would land on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropSide {
    Before,
    After,
}

#[derive(Debug, Clone, Copy)]
pub struct TabLook {
    pub selected: bool,
    /// The pane holding it has focus.
    pub focused: bool,
    pub drop: Option<DropSide>,
}

pub fn pane_tab(state: &Kosmos, design: &Design, tab: &Tab, pane_id: &str, look: TabLook, targets: &Rc<[PaneTarget]>) -> El {
    let theme = &design.theme;
    let closed = tab.clone();
    let face = row()
        .key(tab_key(tab.id()))
        .h_full()
        .min_w(MIN_WIDTH)
        .max_w(MAX_WIDTH)
        .shrink()
        .center_y()
        .gap(space(2.0))
        .pl(space(3.0))
        .pr(space(1.0))
        .fill(if look.selected { theme.background } else { fade(theme.background, 0.0) })
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
        .hover_group()
        .focus_ring(2.0, -2.0, theme.ring)
        .children(label(state, design, tab, look.selected))
        .child(el().grow(1.0))
        .child(close_button(tab, look.selected, theme))
        // The pane with focus marks its tab in view with a line along the top.
        .children((look.selected && look.focused).then(|| focus_line(theme)))
        .children(look.drop.map(|side| drop_line(side, theme)))
        .on_middle_press(move |state: &mut Kosmos, tx: &mut Tx| close_tab(state, tx, &closed));
    // Dimmed where it was while its ghost is carried elsewhere.
    let face = if in_flight(state) == Some(tab.id()) { face.layer_opacity(0.4) } else { face };
    draggable(face, DraggedTab { tab: tab.clone(), pane_id: pane_id.to_owned() }, targets)
}

/// The tab as it looks picked up: what it says, floating on the overlay surface.
pub fn tab_ghost(state: &Kosmos, design: &Design, tab: &Tab) -> El {
    let theme = &design.theme;
    let face = row().center_y().gap(space(2.0)).px(space(3.0)).radius(theme.radius.md);
    depth::overlay(face, theme).children(label(state, design, tab, true))
}

/// Quiet until its tab is in view, brightening while the pointer is on the tab.
fn inked(e: El, selected: bool, theme: &Theme) -> El {
    if selected { e.color(theme.foreground) } else { e.color(theme.muted_foreground).group_color(theme.foreground) }
}

fn label(state: &Kosmos, design: &Design, tab: &Tab, selected: bool) -> Vec<El> {
    let theme = &design.theme;
    let ink = |e: El| inked(e, selected, theme);
    let title = |title: &str| ink(text(title.to_owned()).font(theme.text.label).truncate());
    match tab {
        Tab::Thread { thread_id, .. } => {
            let thread = thread_summary(state, thread_id);
            // A thread opened before the index has it still knows its agent from its own conversation.
            let agent = state.chats.chats.get(thread_id).map(|chat| chat.agent).or(thread.map(|thread| thread.agent));
            let logo = agent.map(|agent| ink(agent_logo(state, agent)));
            let mark = activity_of(state, thread_id).map(|activity| activity_mark(activity, design));
            logo.into_iter().chain([title(thread.map_or("Thread", |thread| thread.title.as_str()))]).chain(mark).collect()
        }
        // Shows the agent the thread will start with, which changes as another is picked in the composer.
        Tab::NewThread { .. } => {
            let agent = state.settings.settings.as_ref().map(|settings| settings.chat.agent);
            let glyph = agent.map_or_else(|| icon(&icons::SQUARE_PEN, ICON_SM), |agent| agent_logo(state, agent));
            vec![ink(glyph), title("New thread")]
        }
    }
}

fn agent_logo(state: &Kosmos, agent: AgentId) -> El {
    labelled_agent_logo(agent, LOGO, &state.agents.name(agent))
}

fn close_button(tab: &Tab, selected: bool, theme: &Theme) -> El {
    let closed = tab.clone();
    el().key(keyed("close-tab", tab.id()))
        .label("Close tab")
        .size(space(5.0), space(5.0))
        .center()
        .radius(theme.radius.sm)
        .fill(Color::TRANSPARENT)
        .hover_fill(theme.accent)
        .group_opacity(if selected { 1.0 } else { 0.0 }, 1.0)
        .focus_ring(2.0, 0.0, theme.ring)
        .child(icon(&icons::X, ICON_SM).color(theme.muted_foreground))
        .on_press(move |state: &mut Kosmos, tx: &mut Tx| close_tab(state, tx, &closed))
}

fn focus_line(theme: &Theme) -> El {
    el().h(space(0.5)).fill(theme.primary).pin(Some(0.0), Some(0.0), Some(0.0), None).a11y_hidden()
}

fn drop_line(side: DropSide, theme: &Theme) -> El {
    let line = el().w(space(0.5)).radius(FULL).fill(theme.primary).a11y_hidden();
    match side {
        DropSide::Before => line.pin(Some(-1.0), Some(space(1.5)), None, Some(space(1.5))),
        DropSide::After => line.pin(None, Some(space(1.5)), Some(-1.0), Some(space(1.5))),
    }
}
