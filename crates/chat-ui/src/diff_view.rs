//! One file's change, as added and removed lines.

use kosmos_contracts::FileDiff;
use kosmos_design::spacing::space;
use kosmos_design::{Design, Theme, depth};
use rune::{Color, El, ScrollSpec, col, row, text};

use crate::chat_layout::code_text;
use crate::diff_lines::{DiffLine, Sign, count_changes, diff_lines};

/// A change taller than this scrolls inside its own box.
const MAX_HEIGHT: f32 = 384.0;

fn line_colors(sign: Sign, theme: &Theme) -> (Color, Color) {
    match sign {
        Sign::Added => (theme.diff_added, theme.foreground),
        Sign::Removed => (theme.diff_removed, theme.foreground),
        Sign::Context => (Color::TRANSPARENT, theme.muted_foreground),
    }
}

fn diff_line(line: &DiffLine, theme: &Theme) -> El {
    let (wash, ink) = line_colors(line.sign, theme);
    let sign = text(line.sign.glyph()).font(code_text(theme)).color(theme.faint_foreground).w(space(4.0)).a11y_hidden();
    let words = text(if line.text.is_empty() { " " } else { line.text.as_str() }).font(code_text(theme)).color(ink).nowrap().selectable(true);
    row().w_full().px(space(2.5)).fill(wash).child(sign).child(words)
}

pub fn diff_view(key: String, diff: &FileDiff, design: &Design) -> El {
    let theme = &design.theme;
    let lines = diff_lines(diff);
    let listing = col().py(space(1.5)).children(lines.iter().map(|line| diff_line(line, theme)));
    depth::well(col().key(key).w_full().max_h(MAX_HEIGHT).radius(theme.radius.md), theme).scroll(ScrollSpec::default()).scroll_xy().child(listing)
}

/// `+12 −3` for a set of changes; nothing when they change no lines.
pub fn change_count(diffs: &[FileDiff], theme: &Theme) -> Option<El> {
    let lines: Vec<DiffLine> = diffs.iter().flat_map(diff_lines).collect();
    let (added, removed) = count_changes(&lines);
    let count = |sign: &str, lines: usize, ink: Color| (lines > 0).then(|| text(format!("{sign}{lines}")).font(code_text(theme)).color(ink));
    let counts = [count("+", added, theme.success_foreground), count("−", removed, theme.destructive_foreground)];
    (added + removed > 0).then(|| row().gap(space(1.5)).children(counts.into_iter().flatten()))
}
