//! One job at a time, in front of everything else. Closing it never stops an install or update.

use kosmos_app::Kosmos;
use kosmos_app::stores::agents::{self, JobAction};
use kosmos_contracts::{AgentId, AgentJob, AgentJobKind, AgentJobPhase, AgentReadiness, AgentStatus};
use kosmos_design::components::{Button, ButtonSize, ButtonVariant, dialog_backdrop, spinner};
use kosmos_design::mixing::fade;
use kosmos_design::spacing::{ICON_SM, space};
use kosmos_design::typography::{medium, mono};
use kosmos_design::{Design, Theme, agent_logos, depth, icons, motion};
use rune::{El, Transition, col, el, icon, row, text};
use rune_kit::headless;

use crate::agent_presentation::{agent_action, job_title};
use crate::terminal::job_terminal_view;

/// The widest the dialog gets, and the room it always leaves around itself.
const MAX_WIDTH: f32 = 896.0;
const MARGIN: f32 = 16.0;
/// Tall enough for a sign-in QR code (about 34 rows), but never taller than the window allows
/// once the dialog's header, footer and margins have their room.
const TERMINAL_HEIGHT: f32 = 512.0;
const AROUND_TERMINAL: f32 = 208.0;
const LOGO: f32 = 28.0;

/// Which setup job this dialog already followed with a sign-in, so it does so once.
#[derive(Default)]
struct SetupFlow {
    continued_from: Option<String>,
}

pub fn job_dialog(state: &Kosmos, window: (f32, f32), design: &Design, layer: &mut Vec<El>) {
    let Some(agent) = state.shell.job.and_then(|agent_id| state.agents.agent(agent_id)) else { return };
    let theme = &design.theme;
    // Before the server answers there's no job yet, so the requested action says what's coming.
    let job = agent.job.as_ref().filter(|_| !state.agents.starting.contains(&agent.id));
    let kind = job.map(|job| job.kind).or_else(|| agent_action(agent).and_then(|action| action.job_kind()));
    let title = kind.map_or_else(|| agent.name.clone(), |kind| job_title(kind, &agent.name));
    let panel = depth::overlay(col().w_full().max_w(MAX_WIDTH).shrink().min_h(0.0).radius(theme.radius.xl), theme)
        // The terminal's fill runs edge to edge, inside the panel's border rather than over it.
        .border_layout()
        .transition(motion::dialog())
        .child(header(agent, &title, job, theme))
        .child(terminal_area(state, job, window.1, design))
        .child(footer(agent.id, job, kind, design))
        .child(close_button(design))
        .children(sign_in_due(state, agent).then(|| continue_to_sign_in(agent)));
    layer.push(dialog_backdrop("job"));
    headless::Dialog::new("job")
        .open(true)
        .label(title)
        .scrim(el().fill(theme.backdrop).transition(Transition::opacity()))
        .layer_box(col().padding(MARGIN).center())
        .content(panel)
        .on_close(|state: &mut Kosmos| state.shell.close_job())
        .build(layer);
}

fn header(agent: &AgentStatus, title: &str, job: Option<&AgentJob>, theme: &Theme) -> El {
    let command = job.map_or_else(|| "Starting…".to_owned(), |job| format!("$ {}", job.command));
    let words = col()
        .min_w(0.0)
        .grow(1.0)
        .shrink()
        .gap(space(1.0))
        .child(text(title).font(medium(theme.text.base).lh(16.0)).color(theme.popover_foreground))
        .child(text(command).font(mono(theme.text.xs)).color(theme.muted_foreground).truncate());
    row().key("job-header").w_full().center_y().gap(space(3.0)).padding(space(4.0)).pr(space(12.0)).child(agent_logos::agent_logo(agent.id, LOGO).color(theme.popover_foreground)).child(words)
}

fn close_button(design: &Design) -> El {
    Button::icon(&icons::X, "Close")
        .key("job-close")
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::IconSm)
        .on_press(|state: &mut Kosmos| state.shell.close_job())
        .build(design)
        .pin(None, Some(space(2.0)), Some(space(2.0)), None)
}

fn terminal_area(state: &Kosmos, job: Option<&AgentJob>, window_height: f32, design: &Design) -> El {
    let theme = &design.theme;
    let content = match job {
        Some(job) => job_terminal_view(state, design, job),
        None => row().key("job-starting").w_full().h_full().center().child(spinner("Starting", design)),
    };
    let height = TERMINAL_HEIGHT.min(window_height - AROUND_TERMINAL).max(0.0);
    col().key("job-terminal-area").w_full().h(height).fill(theme.muted).border_sides([1.0, 0.0, 1.0, 0.0], theme.border).child(content)
}

fn footer(agent_id: AgentId, job: Option<&AgentJob>, kind: Option<AgentJobKind>, design: &Design) -> El {
    let theme = &design.theme;
    let running = job.is_none_or(|job| job.phase == AgentJobPhase::Running);
    let cancellable = kind == Some(AgentJobKind::SignIn);
    let cancel = (running && cancellable).then(|| cancel_button(agent_id, job.is_none(), design));
    let actions = row().gap(space(2.0)).children(cancel).child(done_button(running, design));
    row()
        .key("job-footer")
        .w_full()
        .center_y()
        .justify_between()
        .padding(space(4.0))
        .fill(fade(theme.muted, 0.5))
        .corners([0.0, 0.0, theme.radius.xl, theme.radius.xl])
        .child(job_status(job, cancellable, theme))
        .child(actions)
}

/// Stops a sign-in. There is nothing to stop until the server has started it.
fn cancel_button(agent_id: AgentId, starting: bool, design: &Design) -> El {
    let cancel = move |state: &mut Kosmos| {
        agents::cancel_job(state, agent_id);
        state.shell.close_job();
    };
    Button::new("Cancel").key("job-cancel").variant(ButtonVariant::Ghost).disabled(starting).on_press(cancel).build(design)
}

fn done_button(running: bool, design: &Design) -> El {
    let (label, variant) = if running { ("Close", ButtonVariant::Secondary) } else { ("Done", ButtonVariant::Default) };
    let button = Button::new(label).key("job-done").variant(variant).on_press(|state: &mut Kosmos| state.shell.close_job()).build(design);
    // A running job's terminal takes the keyboard; once it ends, Enter is "Done".
    if running { button } else { button.autofocus() }
}

/// What the footer says of the job, beside its buttons.
#[derive(Debug, PartialEq, Eq)]
enum JobStatus {
    /// A sign-in under way, which the Cancel button already speaks for.
    Quiet,
    KeepsRunning,
    Done,
    Cancelled,
    Failed(Option<i64>),
}

fn status_of(job: Option<&AgentJob>, cancellable: bool) -> JobStatus {
    match job.map(|job| (job.phase, job.exit_code)) {
        // Installs and updates are never interrupted: a half-replaced agent is worse than waiting.
        None | Some((AgentJobPhase::Running, _)) if cancellable => JobStatus::Quiet,
        None | Some((AgentJobPhase::Running, _)) => JobStatus::KeepsRunning,
        Some((AgentJobPhase::Succeeded, _)) => JobStatus::Done,
        Some((AgentJobPhase::Cancelled, _)) => JobStatus::Cancelled,
        Some((AgentJobPhase::Failed, exit_code)) => JobStatus::Failed(exit_code),
    }
}

fn job_status(job: Option<&AgentJob>, cancellable: bool, theme: &Theme) -> El {
    let quiet = |words: &str| text(words).font(theme.text.xs).color(theme.muted_foreground);
    match status_of(job, cancellable) {
        JobStatus::Quiet => el(),
        JobStatus::KeepsRunning => quiet("Keeps running if you close this"),
        JobStatus::Cancelled => quiet("Cancelled"),
        JobStatus::Done => {
            let ink = theme.success_foreground;
            row().center_y().gap(space(1.5)).child(icon(&icons::CHECK, ICON_SM).color(ink).a11y_hidden()).child(text("Done").font(medium(theme.text.xs)).color(ink))
        }
        JobStatus::Failed(exit_code) => {
            let code = exit_code.map(|code| format!(" (exit {code})")).unwrap_or_default();
            text(format!("Failed{code}")).font(theme.text.xs).color(theme.destructive_foreground)
        }
    }
}

/// The setup job the open dialog should follow with a sign-in: one that just succeeded and left
/// the agent signed out.
fn finished_setup(agent: &AgentStatus) -> Option<&AgentJob> {
    let needs_sign_in = agent.readiness == AgentReadiness::SignIn && !agent.checking;
    agent.job.as_ref().filter(|job| needs_sign_in && job.phase == AgentJobPhase::Succeeded && job.kind != AgentJobKind::SignIn)
}

fn sign_in_due(state: &Kosmos, agent: &AgentStatus) -> bool {
    let continued_from = state.features.get::<SetupFlow>().and_then(|flow| flow.continued_from.as_deref());
    // A sign-in asked for from the card is already on its way.
    let asked = state.agents.starting.contains(&agent.id);
    !asked && finished_setup(agent).is_some_and(|job| continued_from != Some(job.id.as_str()))
}

/// Setup is one flow: once an install or update leaves the agent signed out, sign-in starts in
/// the same dialog. Only while it's open; a closed dialog leaves the next step on the card.
fn continue_to_sign_in(agent: &AgentStatus) -> El {
    let agent_id = agent.id;
    el().key(format!("job-continue/{:?}", agent_id)).absolute(0.0, 0.0).a11y_hidden().on_mount(move |state: &mut Kosmos, _| start_sign_in(state, agent_id))
}

fn start_sign_in(state: &mut Kosmos, agent_id: AgentId) {
    let due = state.agents.agent(agent_id).filter(|agent| sign_in_due(state, agent)).and_then(finished_setup);
    let Some(job_id) = due.map(|job| job.id.clone()) else { return };
    state.features.get_mut::<SetupFlow>().continued_from = Some(job_id);
    agents::run_job(state, agent_id, JobAction::SignIn);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{agent, job};

    fn after(kind: AgentJobKind, phase: AgentJobPhase, readiness: AgentReadiness) -> AgentStatus {
        AgentStatus { job: Some(job("job-1", kind, phase, "")), ..agent(AgentId::Claude, readiness) }
    }

    fn state_with(agent: AgentStatus) -> Kosmos {
        let mut state = Kosmos::default();
        state.agents.agents = vec![agent];
        state
    }

    #[test]
    fn a_running_job_says_whether_closing_stops_it() {
        let install = job("job", AgentJobKind::Install, AgentJobPhase::Running, "");
        assert_eq!(status_of(Some(&install), false), JobStatus::KeepsRunning);
        assert_eq!(status_of(None, false), JobStatus::KeepsRunning);
        assert_eq!(status_of(None, true), JobStatus::Quiet);
    }

    #[test]
    fn a_job_that_ended_says_how() {
        let ended = |phase| job("job", AgentJobKind::SignIn, phase, "");
        assert_eq!(status_of(Some(&ended(AgentJobPhase::Succeeded)), true), JobStatus::Done);
        assert_eq!(status_of(Some(&ended(AgentJobPhase::Cancelled)), true), JobStatus::Cancelled);
        assert_eq!(status_of(Some(&ended(AgentJobPhase::Failed)), true), JobStatus::Failed(Some(1)));
        let killed = AgentJob { exit_code: None, ..ended(AgentJobPhase::Failed) };
        assert_eq!(status_of(Some(&killed), false), JobStatus::Failed(None));
    }

    #[test]
    fn only_a_setup_that_left_the_agent_signed_out_continues_to_sign_in() {
        let due = |agent: &AgentStatus| finished_setup(agent).is_some();
        assert!(due(&after(AgentJobKind::Install, AgentJobPhase::Succeeded, AgentReadiness::SignIn)));
        assert!(due(&after(AgentJobKind::Update, AgentJobPhase::Succeeded, AgentReadiness::SignIn)));
        assert!(!due(&after(AgentJobKind::Install, AgentJobPhase::Running, AgentReadiness::SignIn)));
        assert!(!due(&after(AgentJobKind::Install, AgentJobPhase::Failed, AgentReadiness::SignIn)));
        assert!(!due(&after(AgentJobKind::Install, AgentJobPhase::Succeeded, AgentReadiness::Ready)));
        assert!(!due(&after(AgentJobKind::SignIn, AgentJobPhase::Succeeded, AgentReadiness::SignIn)), "a sign-in is never followed by another");
        let rechecking = AgentStatus { checking: true, ..after(AgentJobKind::Install, AgentJobPhase::Succeeded, AgentReadiness::SignIn) };
        assert!(!due(&rechecking), "the re-check may still find it signed in");
    }

    #[test]
    fn a_setup_is_followed_by_sign_in_once() {
        let mut state = state_with(after(AgentJobKind::Install, AgentJobPhase::Succeeded, AgentReadiness::SignIn));
        assert!(sign_in_due(&state, &state.agents.agents[0]));
        start_sign_in(&mut state, AgentId::Claude);
        assert!(state.agents.starting.contains(&AgentId::Claude));
        assert!(!sign_in_due(&state, &state.agents.agents[0]));
        // The sign-in was cancelled and the dialog reopened on the same finished install.
        state.agents.starting.clear();
        start_sign_in(&mut state, AgentId::Claude);
        assert!(state.agents.starting.is_empty());
    }
}
