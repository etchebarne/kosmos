//! A live view of one job's terminal: the server runs the job in a real terminal and streams its
//! output, an emulator here turns that into a screen, and keystrokes go straight back to the job.

mod block_glyph;
mod cell_ink;
mod emulator;
mod job_terminal;
mod key_bytes;
mod output_cursor;
mod screen_rows;
mod view;

#[cfg(test)]
pub use job_terminal::{JobTerminal, JobTerminals};
pub use view::job_terminal_view;
