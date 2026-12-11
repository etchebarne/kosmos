//! A row that opens to show more: rune-kit's headless disclosure (button role, expanded state,
//! keyboard) under a quiet summary whose chevron shows on hover, on focus and while open.

use std::f32::consts::FRAC_PI_2;

use rune::{El, Tx, icon, row, text};
use rune_kit::headless;

use crate::design::Design;
use crate::icons::CHEVRON_RIGHT;
use crate::motion::{CONTROL, eased_hover};
use crate::spacing::{ICON_SM, space};
use crate::theme::Theme;

type Summary = Box<dyn FnOnce(&Theme) -> El>;

pub struct Disclosure {
    inner: headless::Disclosure,
    key: String,
    open: bool,
    summary: Option<Summary>,
}

impl Disclosure {
    /// `open` is held by the caller, so the row stays as it was left when the view redraws.
    pub fn new(key: impl Into<String>, open: bool) -> Disclosure {
        let key = key.into();
        Disclosure { inner: headless::Disclosure::new(key.clone(), open), key, open, summary: None }
    }

    /// What the row says, in the quiet text that brightens under the pointer.
    pub fn label(self, label: impl Into<String>) -> Self {
        let label = label.into();
        let quiet = move |theme: &Theme| text(label).font(theme.text.sm).color(theme.muted_foreground).group_color(theme.foreground);
        self.summary_with(quiet)
    }

    /// A summary of the caller's own. The row is a hover group, so what's in it can brighten with `group_color`.
    pub fn summary_with(mut self, summary: impl FnOnce(&Theme) -> El + 'static) -> Self {
        self.summary = Some(Box::new(summary));
        self
    }

    /// What shows while the row is open.
    pub fn content(mut self, content: El) -> Self {
        self.inner = self.inner.content(content);
        self
    }

    pub fn on_toggle<S: 'static>(mut self, toggled: impl Fn(&mut S) + 'static) -> Self {
        self.inner = self.inner.on_toggle(toggled);
        self
    }

    pub fn on_toggle_tx<S: 'static>(mut self, toggled: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.inner = self.inner.on_toggle_tx(toggled);
        self
    }

    pub fn build(self, design: &Design) -> El {
        let summary = self.summary.map_or_else(row, |summary| summary(&design.theme));
        let trigger = trigger(summary, &self.key, self.open, &design.theme);
        self.inner.trigger(trigger).build()
    }
}

/// The row alone, for when what it opens lives somewhere else.
pub fn disclosure_button<S: 'static>(key: impl Into<String>, open: bool, label: impl Into<String>, toggled: impl Fn(&mut S) + 'static, design: &Design) -> El {
    Disclosure::new(key, open).label(label).on_toggle(toggled).build(design)
}

fn trigger(summary: El, key: &str, open: bool, theme: &Theme) -> El {
    let chevron = icon(&CHEVRON_RIGHT, ICON_SM)
        .color(theme.muted_foreground)
        .icon_rotation(if open { FRAC_PI_2 } else { 0.0 })
        .motion(CONTROL)
        .group_opacity(if open { 1.0 } else { 0.0 }, 1.0)
        .group_focus_within(format!("{key}-trigger"));
    let line = row().w_full().min_w(0.0).center_y().gap(space(2.0)).py(space(1.0)).radius(theme.radius.md);
    eased_hover(line.hover_group())
        .focus_ring(2.0, 0.0, theme.ring)
        .child(summary)
        .child(chevron)
}
