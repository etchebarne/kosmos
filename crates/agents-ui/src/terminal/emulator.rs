//! The terminal a job's output is drawn into: Alacritty's emulator, fed the job's byte stream.
//! It owns the screen, its scrollback, the modes the program asked for and the selection.

use std::cell::RefCell;
use std::rc::Rc;

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::Cell;
use alacritty_terminal::term::{Config, TermMode, viewport_to_point};
use alacritty_terminal::vte::ansi::{CursorShape, Processor};

/// As many lines as the old terminal kept above the screen.
const SCROLLBACK: usize = 5_000;

/// A screen's size in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSize {
    pub cols: u16,
    pub rows: u16,
}

impl GridSize {
    /// What a terminal is until it has been measured.
    pub const STANDARD: GridSize = GridSize { cols: 80, rows: 24 };
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        usize::from(self.rows)
    }

    fn screen_lines(&self) -> usize {
        usize::from(self.rows)
    }

    fn columns(&self) -> usize {
        usize::from(self.cols)
    }
}

/// A cell of the screen as shown, scrollback included: column, then row from the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenCell {
    pub col: u16,
    pub row: u16,
}

/// What the emulator answers to the program's questions (cursor position, device attributes).
#[derive(Clone, Default)]
struct Replies(Rc<RefCell<String>>);

impl EventListener for Replies {
    fn send_event(&self, event: Event) {
        if let Event::PtyWrite(reply) = event {
            self.0.borrow_mut().push_str(&reply);
        }
    }
}

pub struct Emulator {
    term: Term<Replies>,
    parser: Processor,
    replies: Replies,
    size: GridSize,
}

impl Emulator {
    pub fn new(size: GridSize) -> Emulator {
        let replies = Replies::default();
        let config = Config { scrolling_history: SCROLLBACK, ..Config::default() };
        Emulator { term: Term::new(config, &size, replies.clone()), parser: Processor::new(), replies, size }
    }

    /// Draws `output`, and returns what the emulator answered to the questions in it.
    pub fn write(&mut self, output: &str) -> String {
        self.parser.advance(&mut self.term, output.as_bytes());
        std::mem::take(&mut self.replies.0.borrow_mut())
    }

    /// A blank screen of the same size, with nothing above it.
    pub fn clear(&mut self) {
        *self = Emulator::new(self.size);
    }

    pub fn size(&self) -> GridSize {
        self.size
    }

    pub fn resize(&mut self, size: GridSize) {
        self.size = size;
        self.term.resize(size);
    }

    /// Moves the view `lines` up into the scrollback, or back down for a negative count.
    pub fn scroll(&mut self, lines: i32) {
        self.term.scroll_display(Scroll::Delta(lines));
    }

    pub fn scroll_to_bottom(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    /// How many lines above the live screen the view is.
    pub fn scrolled_back(&self) -> usize {
        self.term.grid().display_offset()
    }

    /// The cells of row `row` of the view, left to right.
    pub fn row(&self, row: u16) -> impl Iterator<Item = &Cell> {
        let line = self.line(row);
        (0..usize::from(self.size.cols)).map(move |col| &self.term.grid()[line][Column(col)])
    }

    /// Whether the terminal wrapped row `row` on into the next.
    pub fn row_wraps(&self, row: u16) -> bool {
        use alacritty_terminal::term::cell::Flags;
        self.row(row).last().is_some_and(|cell| cell.flags.contains(Flags::WRAPLINE))
    }

    fn line(&self, row: u16) -> Line {
        Line(i32::from(row) - self.scrolled_back() as i32)
    }

    /// Where the cursor is in the view; none while the program hides it or it is scrolled away.
    pub fn cursor(&self) -> Option<ScreenCell> {
        let cursor = self.term.renderable_content().cursor;
        if cursor.shape == CursorShape::Hidden {
            return None;
        }
        let row = usize::try_from(cursor.point.line.0).ok()? + self.scrolled_back();
        (row < usize::from(self.size.rows)).then_some(ScreenCell { col: cursor.point.column.0 as u16, row: row as u16 })
    }

    /// Whether the program asked for pastes to be marked as such.
    pub fn bracketed_paste(&self) -> bool {
        self.term.mode().contains(TermMode::BRACKETED_PASTE)
    }

    /// Whether the program asked for arrow keys in their application form.
    pub fn application_cursor(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }

    pub fn start_selection(&mut self, unit: SelectionType, cell: ScreenCell, side: Side) {
        self.term.selection = Some(Selection::new(unit, self.point(cell), side));
    }

    pub fn extend_selection(&mut self, cell: ScreenCell, side: Side) {
        let point = self.point(cell);
        if let Some(selection) = &mut self.term.selection {
            selection.update(point, side);
        }
    }

    pub fn clear_selection(&mut self) {
        self.term.selection = None;
    }

    pub fn selected_text(&self) -> Option<String> {
        self.term.selection_to_string().filter(|text| !text.is_empty())
    }

    /// The columns of row `row` the selection covers, end exclusive.
    pub fn selected_columns(&self, row: u16) -> Option<(u16, u16)> {
        let range = self.term.renderable_content().selection?;
        let line = self.line(row);
        let selected = |col: &u16| range.contains(Point::new(line, Column(usize::from(*col))));
        let start = (0..self.size.cols).find(selected)?;
        let end = (start..self.size.cols).rev().find(selected)?;
        Some((start, end + 1))
    }

    fn point(&self, cell: ScreenCell) -> Point {
        let last = ScreenCell { col: self.size.cols.saturating_sub(1), row: self.size.rows.saturating_sub(1) };
        let within = Point::new(usize::from(cell.row.min(last.row)), Column(usize::from(cell.col.min(last.col))));
        viewport_to_point(self.scrolled_back(), within)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: GridSize = GridSize { cols: 20, rows: 4 };

    fn text(emulator: &Emulator, row: u16) -> String {
        emulator.row(row).map(|cell| cell.c).collect::<String>().trim_end().to_owned()
    }

    #[test]
    fn output_fed_in_pieces_draws_as_it_would_whole() {
        let output = "\x1b[1;32mdone\x1b[0m \u{2588}\u{2588} 50%\r\n\x1b[2Knext é";
        let mut whole = Emulator::new(SMALL);
        whole.write(output);
        let mut pieces = Emulator::new(SMALL);
        // Every split, including inside an escape sequence; chunks are strings, so only at characters.
        for split in (1..output.len()).filter(|index| output.is_char_boundary(*index)) {
            pieces.clear();
            pieces.write(&output[..split]);
            pieces.write(&output[split..]);
            assert_eq!((text(&pieces, 0), text(&pieces, 1)), (text(&whole, 0), text(&whole, 1)), "split at {split}");
            assert_eq!(pieces.cursor(), whole.cursor());
        }
        assert_eq!(text(&whole, 0), "done \u{2588}\u{2588} 50%");
    }

    #[test]
    fn a_carriage_return_redraws_the_line_in_place() {
        let mut emulator = Emulator::new(SMALL);
        emulator.write("progress 10%\rprogress 90%");
        assert_eq!(text(&emulator, 0), "progress 90%");
        assert_eq!(emulator.cursor(), Some(ScreenCell { col: 12, row: 0 }));
    }

    #[test]
    fn questions_in_the_output_are_answered() {
        let mut emulator = Emulator::new(SMALL);
        assert_eq!(emulator.write("ab\x1b[6n"), "\x1b[1;3R");
        assert_eq!(emulator.write("plain"), "");
    }

    #[test]
    fn lines_pushed_off_the_top_are_kept_above_the_screen() {
        let mut emulator = Emulator::new(SMALL);
        emulator.write("one\r\ntwo\r\nthree\r\nfour\r\nfive\r\nsix");
        assert_eq!(text(&emulator, 0), "three");
        emulator.scroll(2);
        assert_eq!((emulator.scrolled_back(), text(&emulator, 0)), (2, "one".to_owned()));
        assert_eq!(emulator.cursor(), None, "the cursor's row is scrolled out of view");
        emulator.scroll_to_bottom();
        assert_eq!((text(&emulator, 3), emulator.cursor()), ("six".to_owned(), Some(ScreenCell { col: 3, row: 3 })));
    }

    #[test]
    fn resizing_keeps_what_was_drawn_and_reports_the_new_size() {
        let mut emulator = Emulator::new(SMALL);
        emulator.write("0123456789abcdefghij");
        emulator.resize(GridSize { cols: 10, rows: 4 });
        // The line now takes two rows; the cursor's stays put, so the first went up into the scrollback.
        emulator.scroll(1);
        assert_eq!((text(&emulator, 0), text(&emulator, 1)), ("0123456789".to_owned(), "abcdefghij".to_owned()));
        assert!(emulator.row_wraps(0));
        emulator.resize(GridSize { cols: 30, rows: 6 });
        emulator.scroll(1);
        assert_eq!(text(&emulator, 0), "0123456789abcdefghij");
        assert_eq!(emulator.write("\x1b[18t"), "\x1b[8;6;30t");
    }

    #[test]
    fn clearing_forgets_the_screen_and_its_modes() {
        let mut emulator = Emulator::new(SMALL);
        emulator.write("old\x1b[?2004h\x1b[?1h");
        assert!(emulator.bracketed_paste() && emulator.application_cursor());
        emulator.clear();
        assert!(!emulator.bracketed_paste() && !emulator.application_cursor());
        assert_eq!((text(&emulator, 0), emulator.size()), (String::new(), SMALL));
    }

    #[test]
    fn a_hidden_cursor_is_nowhere() {
        let mut emulator = Emulator::new(SMALL);
        emulator.write("\x1b[?25l");
        assert_eq!(emulator.cursor(), None);
        emulator.write("\x1b[?25h");
        assert_eq!(emulator.cursor(), Some(ScreenCell { col: 0, row: 0 }));
    }

    #[test]
    fn a_selection_reads_back_as_text_across_rows() {
        let mut emulator = Emulator::new(SMALL);
        emulator.write("first line\r\nsecond");
        emulator.start_selection(SelectionType::Simple, ScreenCell { col: 6, row: 0 }, Side::Left);
        assert_eq!(emulator.selected_text(), None);
        emulator.extend_selection(ScreenCell { col: 2, row: 1 }, Side::Right);
        assert_eq!(emulator.selected_text().as_deref(), Some("line\nsec"));
        assert_eq!((emulator.selected_columns(0), emulator.selected_columns(1)), (Some((6, 20)), Some((0, 3))));
        assert_eq!(emulator.selected_columns(2), None);
        emulator.clear_selection();
        assert_eq!(emulator.selected_text(), None);
    }

    #[test]
    fn a_double_click_selects_the_word_and_a_triple_the_line() {
        let mut emulator = Emulator::new(SMALL);
        emulator.write("code ABCD-1234 ok");
        emulator.start_selection(SelectionType::Semantic, ScreenCell { col: 7, row: 0 }, Side::Left);
        assert_eq!(emulator.selected_text().as_deref(), Some("ABCD-1234"));
        emulator.start_selection(SelectionType::Lines, ScreenCell { col: 7, row: 0 }, Side::Left);
        assert_eq!(emulator.selected_text().as_deref(), Some("code ABCD-1234 ok\n"));
    }
}
