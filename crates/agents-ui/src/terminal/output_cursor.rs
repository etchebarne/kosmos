//! How far into a job's output stream the terminal has drawn. The job's copy of the output grows
//! at its end and is trimmed at its start, so each look at it yields what to draw next.

use kosmos_contracts::{byte_at_utf16, utf16_len};

/// What a fresh look at the job's output asks of the terminal.
#[derive(Debug, PartialEq, Eq)]
pub enum Fresh<'a> {
    Nothing,
    /// Output that follows what was drawn.
    Append(&'a str),
    /// The server dropped output that was never drawn: start over from its snapshot.
    Replay(&'a str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputCursor {
    /// The `output_start` of the copy last drawn from, and how many of its bytes were drawn.
    start: u64,
    bytes: usize,
    /// Where drawing stopped in the whole stream, in UTF-16 code units as the server counts.
    end: u64,
}

impl OutputCursor {
    /// A cursor that has drawn all of `output`.
    pub fn after(output_start: u64, output: &str) -> OutputCursor {
        OutputCursor { start: output_start, bytes: output.len(), end: output_start + utf16_len(output) }
    }

    /// What `output` holds past the cursor, moving the cursor over it.
    pub fn advance<'a>(&mut self, output_start: u64, output: &'a str) -> Fresh<'a> {
        if output_start > self.end {
            *self = OutputCursor::after(output_start, output);
            return Fresh::Replay(output);
        }
        match self.drawn_bytes(output_start, output) {
            Some(drawn) if drawn < output.len() => {
                let fresh = &output[drawn..];
                *self = OutputCursor { start: output_start, bytes: output.len(), end: self.end + utf16_len(fresh) };
                Fresh::Append(fresh)
            }
            _ => Fresh::Nothing,
        }
    }

    /// How many bytes of `output` are already drawn; none when it is an older copy than the one drawn.
    fn drawn_bytes(&self, output_start: u64, output: &str) -> Option<usize> {
        if output_start == self.start {
            return output.is_char_boundary(self.bytes).then_some(self.bytes);
        }
        byte_at_utf16(output, self.end.checked_sub(output_start)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_that_grew_yields_only_what_is_new() {
        let mut cursor = OutputCursor::after(0, "one\n");
        assert_eq!(cursor.advance(0, "one\ntwo\n"), Fresh::Append("two\n"));
        assert_eq!(cursor.advance(0, "one\ntwo\n"), Fresh::Nothing);
        assert_eq!(cursor.advance(0, "one\ntwo\nthree"), Fresh::Append("three"));
    }

    #[test]
    fn a_trimmed_copy_continues_where_drawing_stopped() {
        let mut cursor = OutputCursor::after(0, "0123456789");
        assert_eq!(cursor.advance(6, "6789abc"), Fresh::Append("abc"));
        assert_eq!(cursor.advance(6, "6789abcdef"), Fresh::Append("def"));
    }

    #[test]
    fn a_copy_trimmed_exactly_to_the_drawn_end_is_all_new() {
        let mut cursor = OutputCursor::after(0, "0123");
        assert_eq!(cursor.advance(4, "4567"), Fresh::Append("4567"));
    }

    #[test]
    fn output_dropped_before_it_was_drawn_replays_the_snapshot() {
        let mut cursor = OutputCursor::after(0, "0123");
        assert_eq!(cursor.advance(10, "abcdef"), Fresh::Replay("abcdef"));
        assert_eq!(cursor.advance(10, "abcdefgh"), Fresh::Append("gh"));
    }

    #[test]
    fn an_older_copy_than_the_one_drawn_changes_nothing() {
        let mut cursor = OutputCursor::after(6, "6789abc");
        assert_eq!(cursor.advance(0, "0123456789"), Fresh::Nothing);
        assert_eq!(cursor.advance(6, "6789abcd"), Fresh::Append("d"));
    }

    #[test]
    fn offsets_count_utf16_units_not_bytes() {
        // "é" is one unit and two bytes; "🙂" is two units and four bytes.
        let mut cursor = OutputCursor::after(0, "é🙂");
        assert_eq!(cursor.advance(1, "🙂ok"), Fresh::Append("ok"));
        assert_eq!(cursor.advance(3, "ok!"), Fresh::Append("!"));
    }

    #[test]
    fn a_copy_cut_inside_a_character_is_left_alone() {
        // The copy starts one unit in, so the drawn end falls inside its first character's pair.
        let mut split = OutputCursor { start: 0, bytes: 1, end: 2 };
        assert_eq!(split.advance(1, "🙂x"), Fresh::Nothing);
    }
}
