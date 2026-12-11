//! Tabs: rune-kit's headless tabs (tablist roles, roving arrow keys) with quiet labels, the
//! selected one raised as a neutral key.

use rune::{El, Icon, Orientation, Tx, col, icon, row, text};
use rune_kit::headless::{self, TabItem, TabState};

use crate::depth;
use crate::design::Design;
use crate::motion::eased_hover;
use crate::spacing::space;
use crate::theme::Theme;
use crate::typography::medium;

struct Tab {
    id: String,
    label: String,
    glyph: Option<&'static Icon>,
    panel: Option<El>,
    disabled: bool,
}

pub struct Tabs {
    inner: headless::Tabs,
    tabs: Vec<Tab>,
    orientation: Orientation,
    large: bool,
}

impl Tabs {
    /// `label` names the set for screen readers.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Tabs {
        Tabs { inner: headless::Tabs::new(key).label(label), tabs: Vec::new(), orientation: Orientation::Horizontal, large: false }
    }

    pub fn tab(mut self, id: impl Into<String>, label: impl Into<String>) -> Self {
        self.tabs.push(Tab { id: id.into(), label: label.into(), glyph: None, panel: None, disabled: false });
        self
    }

    /// An icon before the last tab's label.
    pub fn glyph(self, glyph: &'static Icon) -> Self {
        self.last(|tab| tab.glyph = Some(glyph))
    }

    /// What the last tab shows while it's selected.
    pub fn panel(self, panel: El) -> Self {
        self.last(|tab| tab.panel = Some(panel))
    }

    pub fn disabled(self, disabled: bool) -> Self {
        self.last(|tab| tab.disabled = disabled)
    }

    fn last(mut self, change: impl FnOnce(&mut Tab)) -> Self {
        if let Some(tab) = self.tabs.last_mut() {
            change(tab);
        }
        self
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.inner = self.inner.selected(index);
        self
    }

    pub fn vertical(mut self) -> Self {
        self.orientation = Orientation::Vertical;
        self
    }

    /// Taller tabs in the title size, for the sections of a dialog.
    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    /// Called with the chosen tab's index and id.
    pub fn on_select<S: 'static>(mut self, chosen: impl Fn(&mut S, usize, &str) + 'static) -> Self {
        self.inner = self.inner.on_select(chosen);
        self
    }

    pub fn on_select_tx<S: 'static>(mut self, chosen: impl Fn(&mut S, usize, &str, &mut Tx) + 'static) -> Self {
        self.inner = self.inner.on_select_tx(chosen);
        self
    }

    /// The tab list over the selected tab's panel (beside it, when vertical).
    pub fn build(self, design: &Design) -> El {
        let stack = if self.orientation == Orientation::Vertical { row() } else { col() };
        let (list, panel) = self.build_parts(design);
        stack.gap(space(2.0)).child(list).children(panel)
    }

    /// The tab list alone, and the selected panel if it has one, for a layout of the caller's own.
    pub fn build_parts(self, design: &Design) -> (El, Option<El>) {
        let theme = design.theme.clone();
        let glyphs: Vec<Option<&'static Icon>> = self.tabs.iter().map(|tab| tab.glyph).collect();
        let list = if self.orientation == Orientation::Vertical { col() } else { row() };
        let large = self.large;
        self.inner
            .orientation(self.orientation)
            .tablist(list.gap(space(1.0)))
            .tabs(self.tabs.into_iter().map(tab_item))
            .render_tab(move |state| trigger(state, glyphs[state.index], large, &theme))
            .build_parts()
    }
}

fn tab_item(tab: Tab) -> TabItem {
    let item = TabItem::new(tab.id, tab.label).disabled(tab.disabled);
    match tab.panel {
        Some(panel) => item.panel(panel.grow(1.0)),
        None => item,
    }
}

fn trigger(state: TabState<'_>, glyph: Option<&'static Icon>, large: bool, theme: &Theme) -> El {
    let sized = if large { row().h(space(10.0)).gap(space(2.5)).px(space(3.0)) } else { row().gap(space(1.5)).px(space(1.5)).py(space(0.5)) };
    let font = medium(if large { theme.text.title } else { theme.text.sm });
    let boxed = sized.center_y().radius(theme.radius.md).focus_ring(3.0, 0.0, theme.focus_halo());
    let faced = if state.selected { depth::control(boxed, theme) } else { eased_hover(boxed.hover_group()) };
    let inked = faced.children(glyph.map(|glyph| ink(icon(glyph, space(4.0)), state, theme))).child(ink(text(state.label).font(font), state, theme));
    if state.disabled { inked.layer_opacity(0.5) } else { inked }
}

/// Quiet until selected, brightening while the pointer is on its tab.
fn ink(e: El, state: TabState<'_>, theme: &Theme) -> El {
    if state.selected { e.color(theme.foreground) } else { e.color(theme.muted_foreground).group_color(theme.foreground) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use kosmos_contracts::default_settings;
    use rune::{Cx, Env, Runtime};

    fn view(selected: &usize, _: &mut Cx<usize>) -> El {
        let design = Design::new(Theme::resolve(&default_settings().appearance, true));
        Tabs::new("settings", "Settings")
            .tab("appearance", "Appearance")
            .tab("agents", "Agents")
            .tab("server", "Server")
            .disabled(true)
            .selected(*selected)
            .on_select(|selected: &mut usize, index, _| *selected = index)
            .build(&design)
    }

    fn after_pressing(tab: usize) -> usize {
        let mut runtime = Runtime::new(0, view, (400.0, 100.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        let (x, y) = runtime.find(&format!("settings-tab-{tab}")).expect("the tab is on screen");
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        runtime.frame(1.0 / 60.0);
        runtime.state
    }

    #[test]
    fn pressing_a_tab_selects_it() {
        assert_eq!(after_pressing(1), 1);
    }

    #[test]
    fn a_disabled_tab_stays_unselected() {
        assert_eq!(after_pressing(2), 0);
    }
}
