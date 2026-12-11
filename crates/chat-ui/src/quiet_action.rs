//! The small text buttons under a message: quiet until pointed at.

use kosmos_design::Design;
use kosmos_design::spacing::{ICON_SM, space};
use rune::{El, Icon, IntoPressHandler, icon, row, text};
use rune_kit::headless;

fn shell(key: String, design: &Design) -> El {
    row().key(key).center().px(space(1.0)).radius(design.theme.radius.sm).hover_group().focus_ring(2.0, 0.0, design.theme.ring)
}

/// A word that does something: `Show full message`, `Send now`.
pub fn quiet_action<M>(key: String, label: &str, on_press: impl IntoPressHandler<M>, design: &Design) -> El {
    let theme = &design.theme;
    let word = text(label).font(theme.text.xs).color(theme.faint_foreground).group_color(theme.foreground);
    headless::Button::new(shell(key, design).child(word)).on_press(on_press).build()
}

/// The same, as an icon; `name` is what screen readers call it.
pub fn quiet_icon_action<M>(key: String, glyph: &'static Icon, name: &str, disabled: bool, on_press: impl IntoPressHandler<M>, design: &Design) -> El {
    let theme = &design.theme;
    let mark = icon(glyph, ICON_SM).color(theme.faint_foreground).group_color(theme.foreground);
    headless::Button::new(shell(key, design).child(mark)).label(name).disabled(disabled).on_press(on_press).build()
}
