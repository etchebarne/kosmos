//! A quiet control in the composer's footer that opens a menu.

use kosmos_app::Kosmos;
use kosmos_design::motion::{eased_hover, pressable};
use kosmos_design::spacing::space;
use kosmos_design::{Design, depth, icons};
use rune::{Color, El, Tx, icon, row};
use rune_kit::headless;

pub(crate) struct FooterTrigger {
    pub key: String,
    /// What screen readers call it: `Model`, `Access`, `Branch`.
    pub name: &'static str,
    pub content: Vec<El>,
    pub open: bool,
    pub disabled: bool,
    /// Too narrow for words: only the first piece of `content`, its icon, with no chevron.
    pub compact: bool,
}

impl FooterTrigger {
    /// In a narrow pane the menus give way, their labels truncating, then down to their icons;
    /// the send button stays.
    pub fn build(self, design: &Design, pressed: impl Fn(&mut Kosmos, &mut Tx) + 'static) -> El {
        let theme = &design.theme;
        let rest = if self.open { theme.accent } else { Color::TRANSPARENT };
        let chevron = (!self.compact).then(|| icon(&icons::CHEVRON_DOWN, space(3.0)).color(theme.muted_foreground).opacity(0.6));
        let face = row().key(self.key).h(space(7.0)).gap(space(1.0)).center_y().shrink().radius(theme.radius.md).fill(rest).focus_ring(3.0, 0.0, theme.focus_halo());
        let face = if self.compact { face.w(space(7.0)).justify_center() } else { face.px(space(2.0)) };
        let shown_content = if self.compact { self.content.into_iter().take(1).collect() } else { self.content };
        let faced = depth::ghost(face, theme).children(shown_content).children(chevron);
        let shown = if self.disabled { faced.layer_opacity(0.5) } else { pressable(eased_hover(faced)) };
        headless::Button::new(shown).label(self.name).expanded(self.open).disabled(self.disabled).on_press(pressed).build()
    }
}
