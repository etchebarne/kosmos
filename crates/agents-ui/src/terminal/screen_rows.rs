//! The emulator's screen as the rows `rune::grid` paints: each row's text in styled runs, the
//! cells that must sit exactly on their column, the fills behind them and the block glyphs over them.

use std::cell::RefCell;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use alacritty_terminal::term::cell::{Cell, Flags};
use rune::{Color, GridRow, LineCap, Shape, Span, TextStyle};
use rune_kit::AnsiPalette;

use super::block_glyph::{BlockGlyph, block_glyph};
use super::cell_ink::{Ink, cell_ink, color_code};
use super::emulator::Emulator;

const BOLD: f32 = 700.0;

/// How the screen is set: the face, the cell it makes, and the theme's colours.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub style: TextStyle,
    /// One cell's width and height, in points.
    pub cell: [f32; 2],
    pub palette: AnsiPalette,
    pub selection: Color,
}

impl Look {
    fn signature(&self) -> u64 {
        let mut hasher = std::hash::DefaultHasher::new();
        (self.style, self.cell.map(f32::to_bits), &self.palette, self.selection).hash(&mut hasher);
        hasher.finish()
    }
}

/// A row as built, with the signature of what it was built from.
type BuiltRow = (u64, Rc<GridRow>);

/// The rows last built. Rune keeps a row's shaped text for as long as it is handed the same row
/// back, so a screen where one line changed shapes one line. It is a memo of what the view
/// derives, which is why a view may fill it.
#[derive(Default)]
pub struct RowCache {
    rows: RefCell<Vec<Option<BuiltRow>>>,
}

impl RowCache {
    fn row(&self, index: usize, signature: u64, build: impl FnOnce() -> GridRow) -> Rc<GridRow> {
        let mut rows = self.rows.borrow_mut();
        if rows.len() <= index {
            rows.resize(index + 1, None);
        }
        match &rows[index] {
            Some((built_from, row)) if *built_from == signature => Rc::clone(row),
            _ => {
                let row = Rc::new(build());
                rows[index] = Some((signature, Rc::clone(&row)));
                row
            }
        }
    }
}

/// Every row of the view, top to bottom.
pub fn screen_rows(emulator: &Emulator, look: &Look, cache: &RowCache) -> Vec<Rc<GridRow>> {
    let look_signature = look.signature();
    (0..emulator.size().rows).map(|row| cache.row(usize::from(row), row_signature(emulator, row, look_signature), || grid_row(emulator, row, look))).collect()
}

fn row_signature(emulator: &Emulator, row: u16, look_signature: u64) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    (look_signature, emulator.selected_columns(row)).hash(&mut hasher);
    for cell in emulator.row(row) {
        (cell.c, color_code(cell.fg), color_code(cell.bg), cell.flags.bits(), cell.zerowidth()).hash(&mut hasher);
    }
    hasher.finish()
}

/// How a cell's character gets onto the screen.
#[derive(Debug, Clone, PartialEq)]
enum Glyph {
    /// Nothing to draw: a space, hidden text, or the second half of a wide character.
    Blank,
    /// Set in the row's line of text, where the mono face keeps it on its column.
    Inline(char),
    /// Drawn as rectangles.
    Block(BlockGlyph),
    /// Set on its own at its column, `width` cells wide: its glyph may come from another face.
    Pinned(String, u16),
}

struct Drawn {
    glyph: Glyph,
    ink: Ink,
    fill: Option<Color>,
}

fn drawn(cell: &Cell, palette: &AnsiPalette) -> Drawn {
    let (ink, fill) = cell_ink(cell, palette);
    Drawn { glyph: glyph(cell), ink, fill }
}

fn glyph(cell: &Cell) -> Glyph {
    let covered = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER | Flags::HIDDEN;
    if cell.flags.intersects(covered) || cell.c == ' ' || cell.c.is_control() {
        return Glyph::Blank;
    }
    if let Some(block) = block_glyph(cell.c) {
        return Glyph::Block(block);
    }
    if in_mono_face(cell.c) && cell.zerowidth().is_none() {
        return Glyph::Inline(cell.c);
    }
    let text = std::iter::once(cell.c).chain(cell.zerowidth().into_iter().flatten().copied()).collect();
    Glyph::Pinned(text, if cell.flags.contains(Flags::WIDE_CHAR) { 2 } else { 1 })
}

/// Characters the bundled mono face is sure to have at its one width: ASCII and the Latin letters.
fn in_mono_face(char: char) -> bool {
    matches!(char, '!'..='~' | '\u{A1}'..='\u{17F}')
}

fn grid_row(emulator: &Emulator, row: u16, look: &Look) -> GridRow {
    let cells: Vec<Drawn> = emulator.row(row).map(|cell| drawn(cell, &look.palette)).collect();
    let (text, spans) = line(&cells);
    let lined = GridRow::new(text, spans, look.style).wraps(emulator.row_wraps(row));
    let pinned = pinned_cells(&cells).fold(lined, |row, (col, width, text, color)| row.cell(col, width, text, look.style, color));
    let filled = fills(&cells).into_iter().fold(pinned, |row, (start, end, color)| row.fill(start, end, color));
    let selected = match emulator.selected_columns(row) {
        Some((start, end)) => filled.fill(start, end, look.selection),
        None => filled,
    };
    selected.shape(overlay(&cells, look.cell))
}

/// The ink a cell gives the row's line of text; none where the line holds only a space for it.
fn line_ink(cell: &Drawn) -> Option<Ink> {
    match cell.glyph {
        Glyph::Inline(_) => Some(cell.ink),
        // An underline runs on under the spaces between words.
        _ if cell.ink.underline => Some(cell.ink),
        _ => None,
    }
}

/// The row's line of text, one character per column up to the last that draws, and its styled runs.
fn line(cells: &[Drawn]) -> (String, Vec<Span>) {
    let end = cells.iter().rposition(|cell| line_ink(cell).is_some()).map_or(0, |last| last + 1);
    let mut text = String::with_capacity(end);
    let mut spans: Vec<(Ink, usize, usize)> = Vec::new();
    for cell in &cells[..end] {
        let start = text.len();
        text.push(if let Glyph::Inline(char) = cell.glyph { char } else { ' ' });
        match (line_ink(cell), spans.last_mut()) {
            (Some(ink), Some((last, _, last_end))) if *last == ink && *last_end == start => *last_end = text.len(),
            (Some(ink), _) => spans.push((ink, start, text.len())),
            (None, _) => {}
        }
    }
    (text, spans.into_iter().map(|(ink, start, end)| span(ink, start, end)).collect())
}

fn span(ink: Ink, start: usize, end: usize) -> Span {
    let colored = Span::new(start, end).color(ink.color);
    let weighted = if ink.bold { colored.weight(BOLD) } else { colored };
    let slanted = if ink.italic { weighted.italic() } else { weighted };
    if ink.underline { slanted.underline(ink.color) } else { slanted }
}

fn pinned_cells(cells: &[Drawn]) -> impl Iterator<Item = (u16, u16, String, Color)> {
    cells.iter().enumerate().filter_map(|(col, cell)| match &cell.glyph {
        Glyph::Pinned(text, width) => Some((col as u16, *width, text.clone(), cell.ink.color)),
        _ => None,
    })
}

/// Runs of neighbouring cells with the same fill, as `(start, end, color)` with the end exclusive.
fn fills(cells: &[Drawn]) -> Vec<(u16, u16, Color)> {
    let mut runs: Vec<(u16, u16, Color)> = Vec::new();
    for (col, cell) in cells.iter().enumerate() {
        let col = col as u16;
        match (cell.fill, runs.last_mut()) {
            (Some(fill), Some((_, end, color))) if *color == fill && *end == col => *end = col + 1,
            (Some(fill), _) => runs.push((col, col + 1, fill)),
            (None, _) => {}
        }
    }
    runs
}

/// What is drawn over the text: block glyphs and struck-through cells.
fn overlay(cells: &[Drawn], [cell_width, cell_height]: [f32; 2]) -> Shape {
    cells.iter().enumerate().fold(Shape::new(), |shape, (col, cell)| {
        let left = col as f32 * cell_width;
        let blocked = match &cell.glyph {
            Glyph::Block(block) => block_shape(shape, block, [left, cell_width, cell_height], cell.ink.color),
            _ => shape,
        };
        if cell.ink.strike && cell.glyph != Glyph::Blank {
            let middle = (cell_height * 0.55).round();
            blocked.line([left, middle], [left + cell_width, middle], 1.0, LineCap::Butt, cell.ink.color)
        } else {
            blocked
        }
    })
}

fn block_shape(shape: Shape, block: &BlockGlyph, [left, cell_width, cell_height]: [f32; 3], ink: Color) -> Shape {
    let color = ink.alpha(ink.a * block.strength);
    block.parts.iter().fold(shape, |shape, [x, y, width, height]| shape.rect([left + x * cell_width, y * cell_height, width * cell_width, height * cell_height], color))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::emulator::GridSize;

    fn look() -> Look {
        Look { style: TextStyle::new(12.0, 400.0).lh(15.0), cell: [7.0, 15.0], palette: AnsiPalette::neutral(true), selection: Color::WHITE.alpha(0.3) }
    }

    fn cells(output: &str) -> Vec<Drawn> {
        let mut emulator = Emulator::new(GridSize { cols: 12, rows: 2 });
        emulator.write(output);
        emulator.row(0).map(|cell| drawn(cell, &look().palette)).collect()
    }

    #[test]
    fn the_line_holds_a_column_per_character_and_stops_at_the_last() {
        let (text, spans) = line(&cells("ab  cd"));
        assert_eq!(text, "ab  cd");
        assert_eq!(spans.iter().map(|span| (span.start, span.end)).collect::<Vec<_>>(), [(0, 2), (4, 6)]);
    }

    #[test]
    fn a_run_ends_where_the_ink_changes() {
        let (text, spans) = line(&cells("\x1b[31mred\x1b[1mbold\x1b[0m é"));
        assert_eq!(text, "redbold é");
        let palette = look().palette;
        let runs: Vec<_> = spans.iter().map(|span| (span.start, span.end, span.color, span.weight)).collect();
        assert_eq!(runs, [(0, 3, Some(palette.colors[1]), None), (3, 7, Some(palette.colors[9]), Some(BOLD)), (8, 10, Some(palette.default_fg), None)]);
    }

    #[test]
    fn an_underline_runs_under_the_spaces_between_words() {
        let (text, spans) = line(&cells("\x1b[4msign in\x1b[0m  "));
        assert_eq!((text.as_str(), spans.len()), ("sign in", 1));
        assert!(spans[0].underline.is_some());
    }

    #[test]
    fn wide_and_fallback_glyphs_are_pinned_to_their_columns() {
        let row = cells("a漢b→");
        assert_eq!(line(&row).0, "a  b");
        let pinned: Vec<_> = pinned_cells(&row).map(|(col, width, text, _)| (col, width, text)).collect();
        assert_eq!(pinned, [(1, 2, "漢".to_owned()), (4, 1, "→".to_owned())]);
    }

    #[test]
    fn block_glyphs_are_shapes_and_leave_the_line_blank() {
        let row = cells("█▀ 50%");
        assert_eq!(line(&row).0, "   50%");
        assert!(matches!((&row[0].glyph, &row[1].glyph), (Glyph::Block(_), Glyph::Block(_))));
        assert!(!overlay(&row, look().cell).is_empty());
        assert!(overlay(&cells("plain"), look().cell).is_empty());
    }

    #[test]
    fn neighbouring_cells_share_a_fill() {
        let palette = look().palette;
        let runs = fills(&cells("\x1b[41mab\x1b[42mc\x1b[0m d\x1b[41me"));
        assert_eq!(runs, [(0, 2, palette.colors[1]), (2, 3, palette.colors[2]), (5, 6, palette.colors[1])]);
    }

    #[test]
    fn hidden_text_draws_nothing() {
        let row = cells("\x1b[8msecret");
        assert!(row.iter().all(|cell| cell.glyph == Glyph::Blank));
    }

    #[test]
    fn an_unchanged_row_is_handed_back_and_a_changed_one_is_rebuilt() {
        let mut emulator = Emulator::new(GridSize { cols: 12, rows: 2 });
        emulator.write("one\r\ntwo");
        let (look, cache) = (look(), RowCache::default());
        let before = screen_rows(&emulator, &look, &cache);
        emulator.write("!");
        let after = screen_rows(&emulator, &look, &cache);
        assert!(Rc::ptr_eq(&before[0], &after[0]));
        assert!(!Rc::ptr_eq(&before[1], &after[1]));
    }

    #[test]
    fn a_new_look_rebuilds_every_row() {
        let mut emulator = Emulator::new(GridSize { cols: 12, rows: 1 });
        emulator.write("one");
        let cache = RowCache::default();
        let dark = screen_rows(&emulator, &look(), &cache);
        let light = screen_rows(&emulator, &Look { palette: AnsiPalette::neutral(false), ..look() }, &cache);
        assert!(!Rc::ptr_eq(&dark[0], &light[0]));
    }
}
