//! One setting: its name, and the control that changes it.

use kosmos_design::Theme;
use kosmos_design::spacing::space;
use kosmos_design::typography::medium;
use rune::{El, col, row, text};

/// As wide as a line of prose reads comfortably.
const PROSE_WIDTH: f32 = 520.0;

pub fn field(label: &str, content: impl IntoIterator<Item = El>, theme: &Theme) -> El {
    field_with_aside(label, None, content, theme)
}

/// `aside` is a control beside the heading, such as which variant the field edits.
pub fn field_with_aside(label: &str, aside: Option<El>, content: impl IntoIterator<Item = El>, theme: &Theme) -> El {
    let heading = row().w_full().items_end().justify_between().gap(space(4.0)).child(field_label(label, theme)).children(aside);
    col().gap(space(3.0)).child(heading).children(content)
}

pub fn field_label(label: &str, theme: &Theme) -> El {
    text(label).font(medium(theme.text.sm)).color(theme.foreground)
}

/// What a setting does, under its control.
pub fn hint(copy: impl Into<String>, theme: &Theme) -> El {
    text(copy.into()).font(theme.text.sm).color(theme.muted_foreground).wrap().w_full().max_w(PROSE_WIDTH)
}
