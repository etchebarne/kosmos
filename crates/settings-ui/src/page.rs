//! How a settings page is laid out: titled groups of rows, each a setting and its control.

use kosmos_design::Theme;
use kosmos_design::spacing::space;
use kosmos_design::typography::medium;
use rune::{El, col, row, text};

/// As wide as a line of prose reads comfortably.
const PROSE_WIDTH: f32 = 520.0;

/// The groups of a page, far enough apart to read as separate.
pub fn page(groups: impl IntoIterator<Item = El>) -> El {
    col().w_full().gap(space(8.0)).children(groups)
}

/// `content` under a quiet title; `aside` is a control beside the title, such as which variant the group edits.
pub fn titled(title: &str, aside: Option<El>, content: impl IntoIterator<Item = El>, theme: &Theme) -> El {
    let title = text(title).font(medium(theme.text.sm)).color(theme.muted_foreground);
    let heading = row().w_full().min_h(space(8.0)).items_end().justify_between().gap(space(4.0)).child(title).children(aside);
    col().w_full().gap(space(2.5)).child(heading).children(content)
}

/// What a group is for, when its rows don't say it themselves.
pub fn hint(copy: impl Into<String>, theme: &Theme) -> El {
    text(copy.into()).font(theme.text.sm).color(theme.muted_foreground).wrap().w_full().max_w(PROSE_WIDTH)
}
