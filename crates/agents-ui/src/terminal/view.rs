//! The terminal on screen: the emulator's rows as one grid, the cursor over it, and the handlers
//! that turn keys, pastes, the wheel and drags into input, scrolling and a selection.

use alacritty_terminal::index::Side;
use alacritty_terminal::term::cell::Flags;
use kosmos_app::Kosmos;
use kosmos_contracts::{AgentJob, AgentJobPhase};
use kosmos_design::Design;
use kosmos_design::mixing::fade;
use kosmos_design::spacing::space;
use kosmos_design::typography::TERMINAL;
use rune::{Drag, El, Key, KeyEvent, LoopSpec, Phase, Tx, WheelEvent, col, el, grid, text};
use rune_kit::AnsiPalette;

use super::emulator::{GridSize, ScreenCell};
use super::job_terminal::{self, JobTerminal, JobTerminals, SCREEN_KEY};
use super::key_bytes::key_bytes;
use super::screen_rows::{Look, screen_rows};

/// The old terminal's selection: the accent at a third of its strength.
const SELECTION_STRENGTH: f32 = 0.33;
/// One blink of the cursor, in seconds.
const BLINK: f64 = 1.2;
/// A notch of a mouse wheel, in lines.
const WHEEL_LINES: f32 = 3.0;

fn look(design: &Design) -> Look {
    let theme = &design.theme;
    let palette = AnsiPalette::from_kit(&design.kit).with_default_fg(theme.foreground).with_default_bg(theme.muted);
    Look { style: TERMINAL, cell: [rune::text::advance("0", TERMINAL), TERMINAL.line_px()], palette, selection: fade(theme.primary, SELECTION_STRENGTH) }
}

/// How many whole cells fit a box of `width` by `height` points.
fn cells_fitting([width, height]: [f32; 2], [cell_width, cell_height]: [f32; 2]) -> GridSize {
    let fitting = |length: f32, cell: f32| (length / cell).floor().clamp(1.0, f32::from(u16::MAX)) as u16;
    GridSize { cols: fitting(width, cell_width).max(2), rows: fitting(height, cell_height) }
}

/// The cell under a point of the screen, and the half of it the point is in.
fn cell_at([x, y]: [f32; 2], [cell_width, cell_height]: [f32; 2]) -> (ScreenCell, Side) {
    let column = (x / cell_width).max(0.0);
    let side = if column.fract() < 0.5 { Side::Left } else { Side::Right };
    (ScreenCell { col: column as u16, row: (y / cell_height).max(0.0) as u16 }, side)
}

/// The terminal of `job`, filling the box it is put in.
pub fn job_terminal_view(state: &Kosmos, design: &Design, job: &AgentJob) -> El {
    let look = look(design);
    let terminals = state.features.get::<JobTerminals>();
    let terminal = terminals.and_then(|terminals| terminals.of_job(&job.id));
    let live = job.phase == AgentJobPhase::Running;
    let focused = terminals.is_some_and(|terminals| terminals.focused);
    let screen = interactive(el().key(SCREEN_KEY).w_full().grow(1.0).min_h(0.0).clip_soft(0.0), look.cell)
        .children(terminal.map(|terminal| cells(terminal, &look)))
        .children(terminal.and_then(|terminal| cursor(terminal, &look, live && focused)))
        .child(output_watch(job));
    // The padding sits outside the screen, whose own box is what gets measured into cells.
    col().key("job-terminal").w_full().h_full().py(space(2.0)).pr(space(4.0)).pl(space(3.0)).child(screen)
}

fn cells(terminal: &JobTerminal, look: &Look) -> El {
    let emulator = &terminal.emulator;
    let size = emulator.size();
    let [cell_width, cell_height] = look.cell;
    let screen = grid(size.cols, cell_width, cell_height, screen_rows(emulator, look, &terminal.rows))
        .key("job-terminal-cells")
        .absolute(0.0, 0.0)
        .size(f32::from(size.cols) * cell_width, f32::from(size.rows) * cell_height)
        .label("Terminal");
    match emulator.cursor() {
        Some(at) => screen.grid_caret(at.col, at.row),
        None => screen,
    }
}

/// The cursor: a block that blinks while the terminal has the keyboard of a running job, an
/// outline otherwise, as the old terminal drew it.
fn cursor(terminal: &JobTerminal, look: &Look, active: bool) -> Option<El> {
    let at = terminal.emulator.cursor()?;
    let under = terminal.emulator.row(at.row).nth(usize::from(at.col))?;
    let [cell_width, cell_height] = look.cell;
    let width = if under.flags.contains(Flags::WIDE_CHAR) { 2.0 * cell_width } else { cell_width };
    let (ink, ground) = (look.palette.default_fg, look.palette.default_bg);
    let block = el().key("job-terminal-cursor").absolute(f32::from(at.col) * cell_width, f32::from(at.row) * cell_height).size(width, cell_height).a11y_hidden();
    Some(if active {
        block.fill(ink).child(text(under.c.to_string()).font(look.style).color(ground)).looping(LoopSpec::opacity(BLINK, 0.0, 1.0, 0.0))
    } else {
        block.border(1.0, ink)
    })
}

/// Nothing to see: remounted each time the job's output changes, which is when the terminal
/// has more to draw.
fn output_watch(job: &AgentJob) -> El {
    el().key(format!("job-terminal-output/{}/{}/{}", job.id, job.output_start, job.output.len()))
        .absolute(0.0, 0.0)
        .a11y_hidden()
        .on_mount(job_terminal::follow_output)
}

fn interactive(screen: El, cell: [f32; 2]) -> El {
    screen
        .focusable(true)
        .on_key(on_key)
        .on_focus_change(|state: &mut Kosmos, focused, _| job_terminal::set_focused(state, focused))
        .on_layout_tx(move |state: &mut Kosmos, [_, _, width, height], tx| job_terminal::fit(state, cells_fitting([width, height], cell), tx))
        .on_wheel(move |state: &mut Kosmos, wheel: WheelEvent, _| on_wheel(state, wheel, cell[1]))
        .on_drag(move |state: &mut Kosmos, drag: &mut Drag, tx| on_drag(state, drag, cell, tx))
}

fn on_wheel(state: &mut Kosmos, wheel: WheelEvent, line_height: f32) -> bool {
    let points = wheel.ticks.map_or(wheel.dy, |notches| notches * WHEEL_LINES * line_height);
    job_terminal::scroll_by(state, points, line_height);
    true
}

fn on_drag(state: &mut Kosmos, drag: &mut Drag, cell: [f32; 2], tx: &mut Tx) {
    let (at, side) = cell_at([drag.x, drag.y], cell);
    match drag.phase {
        Phase::Down => {
            tx.focus(SCREEN_KEY, false);
            job_terminal::start_selection(state, drag.clicks, at, side);
        }
        Phase::Move => job_terminal::extend_selection(state, at, side),
        Phase::Up => {}
    }
}

/// What a key means to the terminal, before it is a key for the job.
#[derive(Debug, PartialEq, Eq)]
enum Chord {
    Copy,
    Paste,
    PageBack,
    PageForward,
    /// The key goes to the job.
    Input,
}

/// Ctrl+C copies while something is selected and interrupts otherwise, as editors' terminals
/// do; Ctrl+Shift+C always copies. Ctrl+V pastes: it is how a sign-in code gets in.
fn chord(event: &KeyEvent, has_selection: bool) -> Chord {
    let mods = event.mods;
    match event.key {
        Key::Command('c') if !mods.alt && (mods.shift || mods.logo || has_selection) => Chord::Copy,
        Key::Command('v') if !mods.alt => Chord::Paste,
        Key::Insert if mods.shift => Chord::Paste,
        Key::PageUp if mods.shift => Chord::PageBack,
        Key::PageDown if mods.shift => Chord::PageForward,
        _ => Chord::Input,
    }
}

fn on_key(state: &mut Kosmos, event: &KeyEvent, tx: &mut Tx) -> bool {
    let shown = state.features.get::<JobTerminals>().and_then(JobTerminals::shown);
    let Some(emulator) = shown.map(|terminal| &terminal.emulator) else { return false };
    let application_cursor = emulator.application_cursor();
    match chord(event, emulator.selected_text().is_some()) {
        Chord::Copy => job_terminal::take_selection(state).is_some_and(|selected| {
            tx.copy(selected);
            true
        }),
        Chord::Paste => {
            tx.read_clipboard(|state: &mut Kosmos, clipboard, _| job_terminal::paste(state, clipboard.text()));
            true
        }
        Chord::PageBack => scrolled(state, 1),
        Chord::PageForward => scrolled(state, -1),
        Chord::Input => typed(state, event, application_cursor),
    }
}

fn scrolled(state: &mut Kosmos, pages: i32) -> bool {
    job_terminal::scroll_pages(state, pages);
    true
}

/// Sends the key to the job. A job that has ended takes no keys, so Escape closes its dialog
/// and Tab moves on to its buttons.
fn typed(state: &mut Kosmos, event: &KeyEvent, application_cursor: bool) -> bool {
    if !job_terminal::running(state) {
        return false;
    }
    key_bytes(event, application_cursor).is_some_and(|bytes| {
        job_terminal::write_input(state, bytes);
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;

    const CELL: [f32; 2] = [7.2, 15.0];
    const NONE: Mods = Mods { shift: false, cmd: false, alt: false, ctrl: false, logo: false };
    const CTRL: Mods = Mods { ctrl: true, cmd: true, ..NONE };

    fn key(key: Key, mods: Mods) -> KeyEvent {
        KeyEvent { key, mods }
    }

    #[test]
    fn a_box_holds_the_whole_cells_that_fit_it() {
        assert_eq!(cells_fitting([868.0, 496.0], CELL), GridSize { cols: 120, rows: 33 });
        assert_eq!(cells_fitting([7.1, 14.0], CELL), GridSize { cols: 2, rows: 1 }, "never less than a program can draw in");
    }

    #[test]
    fn a_point_falls_in_a_cell_and_one_half_of_it() {
        assert_eq!(cell_at([0.0, 0.0], CELL), (ScreenCell { col: 0, row: 0 }, Side::Left));
        assert_eq!(cell_at([20.0, 31.0], CELL), (ScreenCell { col: 2, row: 2 }, Side::Right));
        assert_eq!(cell_at([-4.0, -4.0], CELL), (ScreenCell { col: 0, row: 0 }, Side::Left));
    }

    #[test]
    fn ctrl_c_copies_only_while_something_is_selected() {
        assert_eq!(chord(&key(Key::Command('c'), CTRL), true), Chord::Copy);
        assert_eq!(chord(&key(Key::Command('c'), CTRL), false), Chord::Input);
        assert_eq!(chord(&key(Key::Command('c'), Mods { shift: true, ..CTRL }), false), Chord::Copy);
        assert_eq!(chord(&key(Key::Command('c'), Mods { cmd: true, logo: true, ..NONE }), false), Chord::Copy);
    }

    #[test]
    fn the_paste_keys_paste_and_the_rest_are_the_jobs() {
        assert_eq!(chord(&key(Key::Command('v'), CTRL), false), Chord::Paste);
        assert_eq!(chord(&key(Key::Command('v'), Mods { shift: true, ..CTRL }), false), Chord::Paste);
        assert_eq!(chord(&key(Key::Insert, Mods { shift: true, ..NONE }), false), Chord::Paste);
        assert_eq!(chord(&key(Key::Insert, NONE), false), Chord::Input);
        assert_eq!(chord(&key(Key::Command('d'), CTRL), true), Chord::Input);
    }

    #[test]
    fn shift_and_the_page_keys_scroll_instead_of_typing() {
        assert_eq!(chord(&key(Key::PageUp, Mods { shift: true, ..NONE }), false), Chord::PageBack);
        assert_eq!(chord(&key(Key::PageDown, Mods { shift: true, ..NONE }), false), Chord::PageForward);
        assert_eq!(chord(&key(Key::PageUp, NONE), false), Chord::Input);
    }
}
