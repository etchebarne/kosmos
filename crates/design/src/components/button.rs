//! Buttons: rune-kit's headless button (role, focus, keyboard, disabled-safe handlers) with a
//! face from the depth language.

use rune::{Color, El, Icon, IntoPressHandler, TextStyle, icon, row, text};
use rune_kit::{Acts, headless};

use super::spinner::sized_spinner;
use crate::depth;
use crate::design::Design;
use crate::motion::{eased_hover, pressable};
use crate::spacing::space;
use crate::theme::Theme;
use crate::typography::medium;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    /// The colored call to action.
    #[default]
    Default,
    /// A neutral, bevelled key.
    Secondary,
    Outline,
    /// Text only, until the pointer is on it.
    Ghost,
    Destructive,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonSize {
    #[default]
    Default,
    Xs,
    Sm,
    Lg,
    /// Square, for a lone icon.
    Icon,
    IconXs,
    IconSm,
    IconLg,
}

struct Box {
    height: f32,
    /// `None` for the square icon sizes.
    padding_x: Option<f32>,
    gap: f32,
    radius: f32,
    icon: f32,
    text: TextStyle,
}

pub struct Button {
    label: Option<String>,
    name: Option<String>,
    leading: Option<&'static Icon>,
    trailing: Option<&'static Icon>,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: bool,
    open: bool,
    busy: Option<String>,
    key: Option<String>,
    acts: Acts,
}

impl Button {
    pub fn new(label: impl Into<String>) -> Button {
        Button { label: Some(label.into()), ..Button::bare() }
    }

    /// A lone icon; `name` is what screen readers call it. Takes `ButtonSize::Icon` unless told otherwise.
    pub fn icon(glyph: &'static Icon, name: impl Into<String>) -> Button {
        Button { leading: Some(glyph), name: Some(name.into()), size: ButtonSize::Icon, ..Button::bare() }
    }

    fn bare() -> Button {
        Button {
            label: None,
            name: None,
            leading: None,
            trailing: None,
            variant: ButtonVariant::Default,
            size: ButtonSize::Default,
            disabled: false,
            open: false,
            busy: None,
            key: None,
            acts: Acts::default(),
        }
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// An icon before the label.
    pub fn leading(mut self, glyph: &'static Icon) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// An icon after the label, such as a menu's chevron.
    pub fn trailing(mut self, glyph: &'static Icon) -> Self {
        self.trailing = Some(glyph);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether what this button opens is showing; outline and ghost buttons stay filled while it is.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// A turning arc before the label while the button's work is under way; `waiting_on` names it for screen readers.
    pub fn busy(mut self, waiting_on: impl Into<String>) -> Self {
        self.busy = Some(waiting_on.into());
        self
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn on_press<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.acts.press_handler(handler.into_tx_handler());
        self
    }

    pub fn build(self, design: &Design) -> El {
        let theme = &design.theme;
        let metrics = metrics(self.size, theme);
        let ink = ink(self.variant, theme);
        let face = face(self.content(&metrics, ink, design), self.variant, self.open, theme);
        let sized = boxed(face, &metrics).focus_ring(3.0, 0.0, theme.focus_halo());
        let keyed = match self.key {
            Some(key) => sized.key(key),
            None => sized,
        };
        let dimmed = if self.disabled { keyed.layer_opacity(0.5) } else { pressable(eased_hover(keyed)) };
        let behaved = headless::Button::new(dimmed).disabled(self.disabled).with_acts(self.acts);
        match self.name {
            Some(name) => behaved.label(name).build(),
            None => behaved.build(),
        }
    }

    fn content(&self, metrics: &Box, ink: Color, design: &Design) -> El {
        let glyph = |glyph: &'static Icon| icon(glyph, metrics.icon).color(ink);
        let label = self.label.as_deref().map(|label| text(label).font(metrics.text).color(ink));
        let working = self.busy.as_deref().map(|waiting_on| sized_spinner(waiting_on, metrics.icon, design));
        row().center().gap(metrics.gap).children(working).children(self.leading.map(glyph)).children(label).children(self.trailing.map(glyph))
    }
}

fn metrics(size: ButtonSize, theme: &Theme) -> Box {
    let (radius, text) = (&theme.radius, &theme.text);
    let sized = |height, padding_x, gap, radius, icon, text| Box { height, padding_x, gap, radius, icon, text: medium(text) };
    match size {
        ButtonSize::Default => sized(space(8.0), Some(space(2.5)), space(1.5), radius.lg, space(4.0), text.sm),
        ButtonSize::Xs => sized(space(6.0), Some(space(2.0)), space(1.0), radius.md, space(3.0), text.xs),
        ButtonSize::Sm => sized(space(7.0), Some(space(2.5)), space(1.0), radius.md, space(3.5), text.label),
        ButtonSize::Lg => sized(space(9.0), Some(space(2.5)), space(1.5), radius.lg, space(4.0), text.sm),
        ButtonSize::Icon => sized(space(8.0), None, 0.0, radius.lg, space(4.0), text.sm),
        ButtonSize::IconXs => sized(space(6.0), None, 0.0, radius.md, space(3.0), text.sm),
        ButtonSize::IconSm => sized(space(7.0), None, 0.0, radius.md, space(4.0), text.sm),
        ButtonSize::IconLg => sized(space(9.0), None, 0.0, radius.lg, space(4.0), text.sm),
    }
}

fn boxed(e: El, metrics: &Box) -> El {
    let rounded = e.h(metrics.height).radius(metrics.radius);
    match metrics.padding_x {
        Some(padding) => rounded.px(padding),
        None => rounded.w(metrics.height),
    }
}

fn ink(variant: ButtonVariant, theme: &Theme) -> Color {
    match variant {
        ButtonVariant::Default => theme.primary_foreground,
        ButtonVariant::Secondary => theme.secondary_foreground,
        ButtonVariant::Outline | ButtonVariant::Ghost => theme.foreground,
        ButtonVariant::Destructive => theme.destructive_contrast,
        ButtonVariant::Link => theme.primary,
    }
}

fn face(e: El, variant: ButtonVariant, open: bool, theme: &Theme) -> El {
    let rest = if open { theme.accent } else { Color::TRANSPARENT };
    match variant {
        ButtonVariant::Default => depth::tinted(e, theme),
        ButtonVariant::Secondary => depth::control(e, theme),
        ButtonVariant::Outline => e.fill(rest).border(1.0, theme.border).hover_fill(theme.accent),
        ButtonVariant::Ghost => depth::ghost(e.fill(rest), theme),
        ButtonVariant::Destructive => depth::tinted_with(e, theme, theme.destructive),
        ButtonVariant::Link => e,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use kosmos_contracts::default_settings;
    use rune::{Cx, Env, Runtime};

    #[derive(Default)]
    struct Presses {
        count: u32,
        disabled: bool,
    }

    fn view(presses: &Presses, _: &mut Cx<Presses>) -> El {
        let design = Design::new(Theme::resolve(&default_settings().appearance, true));
        Button::new("Save").key("save").disabled(presses.disabled).on_press(|presses: &mut Presses| presses.count += 1).build(&design)
    }

    fn pressed(disabled: bool) -> u32 {
        let mut runtime = Runtime::new(Presses { count: 0, disabled }, view, (200.0, 100.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        let (x, y) = runtime.find("save").expect("the button is on screen");
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        runtime.frame(1.0 / 60.0);
        runtime.state.count
    }

    #[test]
    fn a_press_reaches_the_handler() {
        assert_eq!(pressed(false), 1);
    }

    #[test]
    fn a_disabled_button_drops_its_handler() {
        assert_eq!(pressed(true), 0);
    }

    #[test]
    fn every_size_keeps_the_old_buttons_height() {
        let theme = Theme::resolve(&default_settings().appearance, true);
        let heights = [ButtonSize::Xs, ButtonSize::Sm, ButtonSize::Default, ButtonSize::Lg].map(|size| metrics(size, &theme).height);
        assert_eq!(heights, [24.0, 28.0, 32.0, 36.0]);
        let squares = [ButtonSize::IconXs, ButtonSize::IconSm, ButtonSize::Icon, ButtonSize::IconLg].map(|size| metrics(size, &theme));
        assert!(squares.iter().all(|square| square.padding_x.is_none()));
        assert_eq!(squares.map(|square| square.height), [24.0, 28.0, 32.0, 36.0]);
    }
}
