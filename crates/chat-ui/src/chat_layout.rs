//! The reading column every conversation and composer sits in, and the type it is set in.

use kosmos_design::Theme;
use kosmos_design::spacing::space;
use rune::{Cx, El, ScrollSpec, TextStyle, col, el};

/// The widest a conversation reads, gutters included.
pub const COLUMN_WIDTH: f32 = 768.0;
pub const GUTTER: f32 = space(6.0);

/// The reading column, centered in whatever holds it.
pub fn column() -> El {
    col().w_full().max_w(COLUMN_WIDTH).px(GUTTER).self_center()
}

/// How wide the column's content is in a pane `pane_width` wide.
pub fn column_content_width(pane_width: f32) -> f32 {
    pane_width.min(COLUMN_WIDTH) - GUTTER * 2.0
}

/// Body text with room between its lines, as a conversation is read.
pub fn relaxed(style: TextStyle) -> TextStyle {
    style.lh(style.size * 1.625)
}

/// Monospace a size down, for output and diffs.
pub fn code_text(theme: &Theme) -> TextStyle {
    TextStyle { size: 12.0, ..theme.text.mono }.lh(20.0)
}

/// Fills the tab and centers its content. A pane too short for it scrolls from the content's top
/// instead of pushing it out of either end.
pub fn centered<S: 'static>(cx: &Cx<S>, key: &str, child: El) -> El {
    let height = cx.layout_size(key).map_or(0.0, |[_, height]| height);
    let stage = col().w_full().min_h(height).center().pt(space(6.0)).pb(space(16.0)).child(child);
    col().key(key).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(stage)
}

/// Something that happens when it mounts and takes no room: what an effect keyed by `key` was.
pub fn effect(key: impl Into<String>) -> El {
    el().key(key.into()).absolute(0.0, 0.0).size(0.0, 0.0).a11y_hidden()
}
