//! The screens driven as a user drives them, on a headless runtime with no server behind it.

use kosmos_app::Kosmos;
use kosmos_app::stores::shell::SettingsSection;
use kosmos_contracts::{AgentId, AgentJobKind, AgentJobOutput, AgentJobPhase, AgentReadiness, AgentStatus, apply_job_output};
use kosmos_design::Design;
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, WheelEvent, col};

use crate::fixtures::{agent, job};
use crate::terminal::{JobTerminal, JobTerminals};
use crate::{agent_shelf, job_dialog};

const WINDOW: (f32, f32) = (1280.0, 800.0);
const FRAME: f64 = 1.0 / 60.0;

fn view(state: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    let design = Design::current(state.appearance(), cx.system_dark());
    let mut layer = Vec::new();
    let shelf = agent_shelf(state, cx, &design, &mut layer);
    job_dialog(state, cx, &design, &mut layer);
    rune_kit::root(col().w_full().h_full().padding(24.0).child(shelf), layer)
}

fn runtime(agents: Vec<AgentStatus>) -> Runtime<Kosmos> {
    let mut state = Kosmos::default();
    state.agents.agents = agents;
    let mut runtime = Runtime::new(state, view, WINDOW, Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime
}

fn frames(runtime: &mut Runtime<Kosmos>, count: u32) {
    for frame in 1..=count {
        runtime.frame(f64::from(frame) * FRAME);
    }
}

fn press(runtime: &mut Runtime<Kosmos>, key: &str) {
    let (x, y) = runtime.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    frames(runtime, 3);
}

fn claude_with_job(phase: AgentJobPhase, output: &str) -> AgentStatus {
    AgentStatus { job: Some(job("job-1", AgentJobKind::SignIn, phase, output)), ..agent(AgentId::Claude, AgentReadiness::SignIn) }
}

/// A window with the dialog open on Claude's job.
fn with_dialog(phase: AgentJobPhase, output: &str) -> Runtime<Kosmos> {
    let mut runtime = runtime(vec![claude_with_job(phase, output)]);
    runtime.update(|state, _| state.shell.open_job(AgentId::Claude));
    frames(&mut runtime, 3);
    runtime
}

fn terminal(runtime: &Runtime<Kosmos>) -> &JobTerminal {
    runtime.state.features.get::<JobTerminals>().and_then(|terminals| terminals.of_job("job-1")).expect("the job's terminal")
}

fn first_row(runtime: &Runtime<Kosmos>) -> String {
    terminal(runtime).emulator.row(0).map(|cell| cell.c).collect::<String>().trim_end().to_owned()
}

#[test]
fn pressing_install_opens_the_job_before_the_server_answers() {
    let mut runtime = runtime(vec![agent(AgentId::Opencode, AgentReadiness::Install)]);
    press(&mut runtime, "agent-Opencode-install");
    assert_eq!(runtime.state.shell.job, Some(AgentId::Opencode));
    assert!(runtime.state.agents.starting.contains(&AgentId::Opencode));
    assert!(runtime.find("job-starting").is_some(), "the dialog waits where the terminal will be");
}

#[test]
fn the_terminal_draws_the_job_and_fits_its_box() {
    let runtime = with_dialog(AgentJobPhase::Running, "Paste code: ");
    assert_eq!(first_row(&runtime), "Paste code:");
    let size = terminal(&runtime).emulator.size();
    assert!(size.cols > 100 && size.rows > 25, "{size:?} fills the dialog rather than staying 80 by 24");
    assert!(runtime.state.features.get::<JobTerminals>().is_some_and(|terminals| terminals.focused), "a running job's terminal takes the keyboard");
}

#[test]
fn output_that_streams_in_is_drawn_on_the_next_frame() {
    let mut runtime = with_dialog(AgentJobPhase::Running, "one ");
    runtime.update(|state, _| {
        let job = state.agents.agents[0].job.as_mut().expect("the job");
        *job = apply_job_output(job, &AgentJobOutput { agent_id: AgentId::Claude, job_id: "job-1".into(), offset: 4, data: "two".into() });
    });
    frames(&mut runtime, 2);
    assert_eq!(first_row(&runtime), "one two");
}

#[test]
fn escape_belongs_to_a_running_job_and_closes_a_finished_one() {
    let escape = || KeyEvent { key: Key::Escape, mods: Mods::default() };
    let mut running = with_dialog(AgentJobPhase::Running, "");
    running.key(escape());
    frames(&mut running, 2);
    assert_eq!(running.state.shell.job, Some(AgentId::Claude));

    let mut finished = with_dialog(AgentJobPhase::Succeeded, "done");
    finished.key(escape());
    frames(&mut finished, 2);
    assert_eq!(finished.state.shell.job, None);
}

#[test]
fn closing_a_job_opened_from_settings_brings_settings_back() {
    let mut runtime = runtime(vec![claude_with_job(AgentJobPhase::Succeeded, "done")]);
    runtime.update(|state, _| {
        state.shell.open_settings(SettingsSection::Agents);
        state.shell.open_job(AgentId::Claude);
    });
    frames(&mut runtime, 3);
    press(&mut runtime, "job-done");
    assert!(runtime.state.shell.job.is_none() && runtime.state.shell.settings_open);
}

#[test]
fn a_drag_selects_text_and_copying_lets_go_of_it() {
    let mut runtime = with_dialog(AgentJobPhase::Running, "https://example.com/device");
    let ([left, top, _, _], _) = runtime.presented("job-terminal-screen").expect("the screen is drawn");
    let middle = top + 6.0;
    runtime.pointer_down(left + 1.0, middle);
    runtime.pointer_move(left + 60.0, middle);
    runtime.pointer_up(left + 60.0, middle);
    frames(&mut runtime, 2);
    let selected = terminal(&runtime).emulator.selected_text().expect("a selection");
    assert!("https://example.com/device".starts_with(&selected) && selected.len() > 3, "{selected:?}");

    runtime.key(KeyEvent { key: Key::Command('c'), mods: Mods { cmd: true, ctrl: true, ..Mods::default() } });
    frames(&mut runtime, 2);
    assert_eq!(terminal(&runtime).emulator.selected_text(), None);
}

#[test]
fn the_wheel_scrolls_back_through_what_was_printed() {
    let lines: String = (0..200).map(|line| format!("line {line}\r\n")).collect();
    let mut runtime = with_dialog(AgentJobPhase::Running, &lines);
    let (x, y) = runtime.find("job-terminal-screen").expect("the screen");
    runtime.wheel_event(WheelEvent::new(0.0, 150.0).at(x, y));
    frames(&mut runtime, 2);
    assert_eq!(terminal(&runtime).emulator.scrolled_back(), 10);
}
