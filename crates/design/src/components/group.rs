//! A grouped list: related rows on one card, a hairline between each, as settings are laid out.

use rune::{El, col, row, text};

use crate::depth;
use crate::spacing::space;
use crate::theme::Theme;
use crate::typography::medium;

/// The rows on one surface card, divided by hairlines.
pub fn group(rows: impl IntoIterator<Item = El>, theme: &Theme) -> El {
    let rows = rows.into_iter().enumerate().map(|(index, row)| divided(row, index > 0, theme));
    depth::surface(col().w_full().px(space(4.0)).radius(theme.radius.xl), theme).children(rows)
}

/// A hairline above every row but the first.
fn divided(e: El, below_another: bool, theme: &Theme) -> El {
    if below_another { e.border_sides([1.0, 0.0, 0.0, 0.0], theme.border) } else { e }
}

/// One row of a group: what it is on the left, the control that changes it on the right.
pub fn group_row(label: &str, description: Option<&str>, control: El, theme: &Theme) -> El {
    row().w_full().min_h(space(14.0)).center_y().justify_between().gap(space(6.0)).py(space(3.0)).child(row_names(label, description, theme)).child(control)
}

/// A row's name, and the line saying what it does when the name alone doesn't.
pub fn row_names(label: &str, description: Option<&str>, theme: &Theme) -> El {
    let label = text(label).font(medium(theme.text.sm)).color(theme.foreground);
    let description = description.map(|description| text(description).font(theme.text.sm).color(theme.muted_foreground).wrap().w_full());
    col().min_w(0.0).shrink().grow(1.0).gap(space(0.5)).child(label).children(description)
}
