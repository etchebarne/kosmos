//! Status bar entries: a quiet line of icons and words that brightens under the pointer. Each fills
//! the bar's height with square corners, so its hover reads as a cell of the bar.

use rune::{El, IntoPressHandler, row, text};
use rune_kit::{Acts, headless};

use crate::design::Design;
use crate::motion::eased_hover;
use crate::spacing::{ICON_SM, space};
use crate::theme::Theme;

/// How tall the status bar is; its entries fill it.
pub const STATUS_BAR_HEIGHT: f32 = space(7.0);

/// One entry in the status bar; a button, since every entry leads somewhere.
pub struct StatusBarItem {
    key: String,
    name: Option<String>,
    content: Vec<El>,
    gap: f32,
    open: Option<bool>,
    acts: Acts,
}

/// Add `.child(..)`, `.on_press(..)` and, for an entry without words, `.label(..)`, then `.build(&design)`.
pub fn status_bar_item(key: impl Into<String>) -> StatusBarItem {
    StatusBarItem { key: key.into(), name: None, content: Vec::new(), gap: space(1.5), open: None, acts: Acts::default() }
}

impl StatusBarItem {
    pub fn child(mut self, child: El) -> Self {
        self.content.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = El>) -> Self {
        self.content.extend(children);
        self
    }

    /// The space between the entry's parts, 6 unless told otherwise.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// What screen readers call an entry whose content doesn't say.
    pub fn label(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// For an entry that opens something: whether it is showing. The entry stays filled while it is.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn on_press<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.acts.press_handler(handler.into_tx_handler());
        self
    }

    pub fn build(self, design: &Design) -> El {
        let theme = &design.theme;
        let rest = if self.open == Some(true) { theme.muted } else { rune::Color::TRANSPARENT };
        let face = row()
            .key(self.key)
            .h_full()
            .min_w(0.0)
            .center_y()
            .gap(self.gap)
            .px(space(2.0))
            .fill(rest)
            .hover_fill(theme.muted)
            .hover_group()
            .focus_ring(1.0, 0.0, theme.ring)
            .children(self.content);
        let button = headless::Button::new(eased_hover(face)).with_acts(self.acts);
        let opening = match self.open {
            Some(open) => button.expanded(open),
            None => button,
        };
        match self.name {
            Some(name) => opening.label(name).build(),
            None => opening.build(),
        }
    }
}

/// An entry's words: muted, brightening while the pointer is on the entry.
pub fn status_bar_text(label: impl Into<String>, theme: &Theme) -> El {
    text(label).font(theme.text.xs).color(theme.muted_foreground).group_color(theme.foreground).nowrap()
}

/// An entry's icon, sized as the bar sizes them and brightening with its words.
pub fn status_bar_icon(glyph: &'static rune::Icon, theme: &Theme) -> El {
    rune::icon(glyph, ICON_SM).color(theme.muted_foreground).group_color(theme.foreground)
}
