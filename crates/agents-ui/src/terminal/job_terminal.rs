//! The terminal of the job on screen, kept between frames: its emulator and how far into the
//! job's output it has drawn. Everything here runs in handlers; the view only reads it.

use std::time::Duration;

use alacritty_terminal::index::Side;
use alacritty_terminal::selection::SelectionType;
use kosmos_app::stores::agents::AgentsStore;
use kosmos_app::stores::shell::ShellStore;
use kosmos_app::{Kosmos, Timer};
use kosmos_contracts::{AgentId, AgentJob, AgentJobPhase, AgentsResizeJobMethod, AgentsResizeJobParams, AgentsWriteJobInputMethod, AgentsWriteJobInputParams};
use rune::Tx;

use super::emulator::{Emulator, GridSize, ScreenCell};
use super::key_bytes::paste_bytes;
use super::output_cursor::{Fresh, OutputCursor};
use super::screen_rows::RowCache;

/// The element that takes the terminal's keys.
pub const SCREEN_KEY: &str = "job-terminal-screen";

/// A resize drags through many sizes; the job's own terminal is told the one it settles on.
const RESIZE_SETTLE: Duration = Duration::from_millis(100);

pub struct JobTerminal {
    pub agent_id: AgentId,
    pub job_id: String,
    pub emulator: Emulator,
    pub rows: RowCache,
    drawn: OutputCursor,
    /// The size the job's own terminal on the server was last told.
    told_size: Option<GridSize>,
    /// Wheel travel not yet amounting to a line, in points.
    wheel: f32,
}

impl JobTerminal {
    /// A terminal showing everything the job has printed so far. What the emulator answers to
    /// questions in that output is dropped: the job asked them when it first ran, and answering
    /// again would land in whatever prompt it is showing now.
    fn seeded(agent_id: AgentId, job: &AgentJob, size: GridSize) -> JobTerminal {
        let mut emulator = Emulator::new(size);
        emulator.write(&job.output);
        let drawn = OutputCursor::after(job.output_start, &job.output);
        JobTerminal { agent_id, job_id: job.id.clone(), emulator, rows: RowCache::default(), drawn, told_size: None, wheel: 0.0 }
    }

    /// Draws what the job printed since the last look, and returns the emulator's answers to it.
    fn draw_fresh(&mut self, job: &AgentJob) -> String {
        match self.drawn.advance(job.output_start, &job.output) {
            Fresh::Nothing => String::new(),
            Fresh::Append(output) => self.emulator.write(output),
            Fresh::Replay(snapshot) => {
                self.emulator.clear();
                self.emulator.write(snapshot);
                String::new()
            }
        }
    }
}

/// This feature's state: the one terminal on screen, and what outlives it.
#[derive(Default)]
pub struct JobTerminals {
    terminal: Option<JobTerminal>,
    /// The size the terminal's box last measured to, which the next job's terminal starts at.
    size: Option<GridSize>,
    pub focused: bool,
}

impl JobTerminals {
    /// The terminal on screen, whichever job it is.
    pub fn shown(&self) -> Option<&JobTerminal> {
        self.terminal.as_ref()
    }

    /// The terminal of job `job_id`, once a handler has drawn it.
    pub fn of_job(&self, job_id: &str) -> Option<&JobTerminal> {
        self.terminal.as_ref().filter(|terminal| terminal.job_id == job_id)
    }

    /// Brings the terminal up to date with `job`, starting a new one for a job it wasn't showing.
    /// Returns what the emulator answered to the output that just arrived.
    fn follow(&mut self, agent_id: AgentId, job: &AgentJob) -> String {
        match &mut self.terminal {
            Some(terminal) if terminal.job_id == job.id => terminal.draw_fresh(job),
            _ => {
                self.terminal = Some(JobTerminal::seeded(agent_id, job, self.size.unwrap_or(GridSize::STANDARD)));
                String::new()
            }
        }
    }

    fn fit(&mut self, size: GridSize) {
        self.size = Some(size);
        if let Some(terminal) = self.terminal.as_mut().filter(|terminal| terminal.emulator.size() != size) {
            terminal.emulator.resize(size);
        }
    }

    /// The measured size, while the job's terminal on the server hasn't been told it.
    fn untold_size(&self) -> Option<GridSize> {
        let terminal = self.terminal.as_ref()?;
        self.size.filter(|size| terminal.told_size != Some(*size))
    }

    /// Takes the size to tell the job's terminal on the server, when it doesn't have it yet.
    fn take_untold_size(&mut self) -> Option<(AgentId, GridSize)> {
        let size = self.untold_size()?;
        let terminal = self.terminal.as_mut()?;
        terminal.told_size = Some(size);
        Some((terminal.agent_id, size))
    }
}

/// The job on screen, unless its request is still in flight.
fn shown_job<'a>(shell: &ShellStore, agents: &'a AgentsStore) -> Option<(AgentId, &'a AgentJob)> {
    let agent_id = shell.job.filter(|agent_id| !agents.starting.contains(agent_id))?;
    Some((agent_id, agents.agent(agent_id)?.job.as_ref()?))
}

/// Whether the job on screen is still running, and so takes input.
pub fn running(state: &Kosmos) -> bool {
    shown_job(&state.shell, &state.agents).is_some_and(|(_, job)| job.phase == AgentJobPhase::Running)
}

/// Draws whatever the job on screen printed since the terminal last looked. The emulator's
/// answers to a running job's questions go back to it as input, and a terminal that just opened
/// on a running job takes the keyboard.
pub fn follow_output(state: &mut Kosmos, tx: &mut Tx) {
    let Kosmos { shell, agents, features, server, timers, .. } = state;
    let Some((agent_id, job)) = shown_job(shell, agents) else { return };
    let terminals = features.get_mut::<JobTerminals>();
    let opened = terminals.of_job(&job.id).is_none();
    let answers = terminals.follow(agent_id, job);
    if job.phase != AgentJobPhase::Running {
        return;
    }
    if opened {
        tx.focus_when_shown(SCREEN_KEY, false);
    }
    if !answers.is_empty() {
        server.tell::<AgentsWriteJobInputMethod>(AgentsWriteJobInputParams { agent_id, data: answers });
    }
    if terminals.untold_size().is_some() {
        timers.arm(Timer::ResizeJob, RESIZE_SETTLE, tell_size, tx);
    }
}

/// The terminal's box measured to `size` cells: the screen takes it now, the job's terminal once it settles.
pub fn fit(state: &mut Kosmos, size: GridSize, tx: &mut Tx) {
    state.features.get_mut::<JobTerminals>().fit(size);
    if running(state) {
        state.timers.arm(Timer::ResizeJob, RESIZE_SETTLE, tell_size, tx);
    }
}

fn tell_size(state: &mut Kosmos, _tx: &mut Tx) {
    if !running(state) {
        return;
    }
    if let Some((agent_id, size)) = state.features.get_mut::<JobTerminals>().take_untold_size() {
        state.server.tell::<AgentsResizeJobMethod>(AgentsResizeJobParams { agent_id, cols: u32::from(size.cols), rows: u32::from(size.rows) });
    }
}

fn terminal(state: &mut Kosmos) -> Option<&mut JobTerminal> {
    state.features.get_mut::<JobTerminals>().terminal.as_mut()
}

/// Sends `data` to the running job as typed, and brings the view back to the live screen.
pub fn write_input(state: &mut Kosmos, data: String) {
    if data.is_empty() || !running(state) {
        return;
    }
    let Some(terminal) = terminal(state) else { return };
    terminal.emulator.scroll_to_bottom();
    terminal.emulator.clear_selection();
    let agent_id = terminal.agent_id;
    state.server.tell::<AgentsWriteJobInputMethod>(AgentsWriteJobInputParams { agent_id, data });
}

pub fn paste(state: &mut Kosmos, text: &str) {
    let bracketed = terminal(state).is_some_and(|terminal| terminal.emulator.bracketed_paste());
    write_input(state, paste_bytes(text, bracketed));
}

/// Scrolls by wheel travel of `points`, a line for each `line_height` of it; positive goes back in the output.
pub fn scroll_by(state: &mut Kosmos, points: f32, line_height: f32) {
    let Some(terminal) = terminal(state) else { return };
    let travelled = terminal.wheel + points;
    let lines = (travelled / line_height).trunc();
    terminal.wheel = travelled - lines * line_height;
    terminal.emulator.scroll(lines as i32);
}

pub fn scroll_pages(state: &mut Kosmos, pages: i32) {
    if let Some(terminal) = terminal(state) {
        let page = i32::from(terminal.emulator.size().rows.saturating_sub(1).max(1));
        terminal.emulator.scroll(pages * page);
    }
}

/// A press starts a selection: by character, by word on a double click, by line on a triple.
pub fn start_selection(state: &mut Kosmos, clicks: u32, cell: ScreenCell, side: Side) {
    let unit = match clicks {
        0 | 1 => SelectionType::Simple,
        2 => SelectionType::Semantic,
        _ => SelectionType::Lines,
    };
    if let Some(terminal) = terminal(state) {
        terminal.emulator.start_selection(unit, cell, side);
    }
}

pub fn extend_selection(state: &mut Kosmos, cell: ScreenCell, side: Side) {
    if let Some(terminal) = terminal(state) {
        terminal.emulator.extend_selection(cell, side);
    }
}

/// The selected text, taken: copying it lets go of the selection, as the old terminal's copy did.
pub fn take_selection(state: &mut Kosmos) -> Option<String> {
    let terminal = terminal(state)?;
    let text = terminal.emulator.selected_text()?;
    terminal.emulator.clear_selection();
    Some(text)
}

pub fn set_focused(state: &mut Kosmos, focused: bool) {
    state.features.get_mut::<JobTerminals>().focused = focused;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::job;
    use kosmos_contracts::{AgentJobKind, AgentJobOutput, apply_job_output};

    const AGENT: AgentId = AgentId::Claude;

    fn running_job(output: &str) -> AgentJob {
        job("job-1", AgentJobKind::SignIn, AgentJobPhase::Running, output)
    }

    fn screen(terminals: &JobTerminals, job_id: &str) -> Vec<String> {
        let emulator = &terminals.of_job(job_id).expect("the job's terminal").emulator;
        let rows = (0..emulator.size().rows).map(|row| emulator.row(row).map(|cell| cell.c).collect::<String>().trim_end().to_owned());
        rows.filter(|row| !row.is_empty()).collect()
    }

    fn chunk(job: &AgentJob, offset: u64, data: &str) -> AgentJob {
        apply_job_output(job, &AgentJobOutput { agent_id: AGENT, job_id: job.id.clone(), offset, data: data.to_owned() })
    }

    #[test]
    fn a_terminal_opened_mid_job_shows_what_was_printed_and_answers_none_of_it() {
        let mut terminals = JobTerminals::default();
        assert!(terminals.of_job("job-1").is_none());
        let answers = terminals.follow(AGENT, &running_job("Sign in\r\n\x1b[6n"));
        assert_eq!(answers, "", "the job asked that when it first ran");
        assert_eq!(screen(&terminals, "job-1"), ["Sign in"]);
    }

    #[test]
    fn streamed_chunks_are_drawn_once_each_and_their_questions_answered() {
        let mut terminals = JobTerminals::default();
        let started = running_job("");
        terminals.follow(AGENT, &started);
        let first = chunk(&started, 0, "Paste code: ");
        assert_eq!(terminals.follow(AGENT, &first), "");
        assert_eq!(terminals.follow(AGENT, &first), "", "the same copy again draws nothing");
        let second = chunk(&first, 12, "\x1b[6n");
        assert_eq!(terminals.follow(AGENT, &second), "\x1b[1;13R");
        // A chunk the job already holds is skipped by the store, and by the terminal.
        assert_eq!(terminals.follow(AGENT, &chunk(&second, 0, "Paste code: ")), "");
        assert_eq!(screen(&terminals, "job-1"), ["Paste code:"]);
    }

    #[test]
    fn a_trimmed_snapshot_continues_where_the_terminal_stopped() {
        let mut terminals = JobTerminals::default();
        terminals.follow(AGENT, &running_job("one\r\ntwo\r\n"));
        let trimmed = AgentJob { output: "two\r\nthree".to_owned(), output_start: 5, ..running_job("") };
        terminals.follow(AGENT, &trimmed);
        assert_eq!(screen(&terminals, "job-1"), ["one", "two", "three"]);
    }

    #[test]
    fn a_snapshot_past_what_was_drawn_starts_the_screen_over() {
        let mut terminals = JobTerminals::default();
        terminals.follow(AGENT, &running_job("one\r\n"));
        let later = AgentJob { output: "nine\r\nten\x1b[6n".to_owned(), output_start: 400, ..running_job("") };
        assert_eq!(terminals.follow(AGENT, &later), "", "a replay answers nothing");
        assert_eq!(screen(&terminals, "job-1"), ["nine", "ten"]);
    }

    #[test]
    fn another_job_gets_a_terminal_of_its_own_at_the_measured_size() {
        let mut terminals = JobTerminals::default();
        terminals.follow(AGENT, &running_job("installing"));
        terminals.fit(GridSize { cols: 100, rows: 30 });
        let sign_in = AgentJob { id: "job-2".to_owned(), ..running_job("Signing in") };
        terminals.follow(AGENT, &sign_in);
        assert!(terminals.of_job("job-1").is_none());
        assert_eq!(screen(&terminals, "job-2"), ["Signing in"]);
        assert_eq!(terminals.of_job("job-2").map(|terminal| terminal.emulator.size()), Some(GridSize { cols: 100, rows: 30 }));
    }

    #[test]
    fn a_size_is_told_once_and_again_only_when_it_changes() {
        let mut terminals = JobTerminals::default();
        assert_eq!(terminals.take_untold_size(), None, "no terminal yet");
        terminals.follow(AGENT, &running_job(""));
        assert_eq!(terminals.take_untold_size(), None, "not measured yet");
        terminals.fit(GridSize { cols: 120, rows: 33 });
        assert_eq!(terminals.take_untold_size(), Some((AGENT, GridSize { cols: 120, rows: 33 })));
        assert_eq!(terminals.take_untold_size(), None);
        terminals.fit(GridSize { cols: 90, rows: 33 });
        assert_eq!(terminals.of_job("job-1").map(|terminal| terminal.emulator.size().cols), Some(90));
        assert_eq!(terminals.take_untold_size(), Some((AGENT, GridSize { cols: 90, rows: 33 })));
        // The next job's terminal on the server has never heard a size.
        terminals.follow(AGENT, &AgentJob { id: "job-2".to_owned(), ..running_job("") });
        assert_eq!(terminals.take_untold_size(), Some((AGENT, GridSize { cols: 90, rows: 33 })));
    }
}
