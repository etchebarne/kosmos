//! One agent's card: its logo and name, what state it is in, and the one thing to do about it.

use kosmos_app::Kosmos;
use kosmos_app::stores::agents::{self, JobAction};
use kosmos_contracts::{AgentId, AgentReadiness, AgentStatus};
use kosmos_design::components::{Button, ButtonVariant, spinner};
use kosmos_design::corners::FULL;
use kosmos_design::spacing::{ICON_SM, space};
use kosmos_design::typography::medium;
use kosmos_design::{Design, Theme, agent_logos, depth, icons, motion};
use rune::{Color, El, Spring, SpringPair, Transition, col, el, icon, row, text};

use crate::agent_presentation::{AgentAction, Tone, agent_action, agent_detail, agent_tone, job_progress};
use crate::running_job::is_working;

const LOGO: f32 = 44.0;
/// How far below its place a card starts when the shelf rises in.
const RISE: f32 = 8.0;

pub fn agent_card(state: &Kosmos, agent: &AgentStatus, enter_delay: Option<f32>, design: &Design) -> El {
    let theme = &design.theme;
    let card = depth::surface(col().key(format!("agent-{:?}", agent.id)).role("listitem").min_w(0.0).items_center().radius(theme.radius.xxl), theme)
        .px(space(3.0))
        .pt(space(7.0))
        .pb(space(3.0))
        .child(agent_logos::agent_logo(agent.id, LOGO).color(theme.card_foreground))
        .child(text(agent.name.clone()).font(medium(theme.text.sm)).color(theme.card_foreground).mt(space(4.0)))
        .child(detail_line(state, agent, theme).mt(space(1.0)))
        .child(row().w_full().h(space(8.0)).center().mt(space(6.0)).child(action(state, agent, design)));
    match enter_delay {
        Some(delay) => motion::rise_in(card, RISE, delay),
        None => card,
    }
}

fn tone_color(tone: Tone, theme: &Theme) -> Color {
    match tone {
        Tone::Ok => theme.success,
        Tone::Warn => theme.warning,
        Tone::Danger => theme.destructive,
        Tone::Idle => theme.idle,
    }
}

/// A dot in the agent's tone and what it stands for; a failed request says so in its place.
fn detail_line(state: &Kosmos, agent: &AgentStatus, theme: &Theme) -> El {
    let error = state.agents.errors.get(&agent.id);
    let ink = if error.is_some() { theme.destructive_foreground } else { theme.muted_foreground };
    let detail = error.cloned().unwrap_or_else(|| agent_detail(agent));
    let dot = motion::eased_hover(el().size(space(1.5), space(1.5)).radius(FULL).fill(tone_color(agent_tone(agent), theme))).a11y_hidden();
    row().w_full().min_w(0.0).center().gap(space(1.5)).child(dot).child(text(detail).font(theme.text.xs).color(ink).truncate())
}

/// What the card's action area shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActionState {
    Checking,
    /// A job is under way; the label says which, when that is known.
    Busy(&'static str),
    Offer(AgentAction),
    Ready,
}

fn action_state(agent: &AgentStatus, working: bool) -> ActionState {
    let offered = agent_action(agent);
    // A re-check can flip the action (installed elsewhere, signed out), so hold it until done.
    if agent.readiness == AgentReadiness::Checking || (agent.checking && !working) {
        return ActionState::Checking;
    }
    if working {
        let kind = agent.job.as_ref().map(|job| job.kind).or_else(|| offered.and_then(AgentAction::job_kind));
        return ActionState::Busy(kind.map_or("Working…", job_progress));
    }
    offered.map_or(ActionState::Ready, ActionState::Offer)
}

fn action(state: &Kosmos, agent: &AgentStatus, design: &Design) -> El {
    let shown = action_state(agent, is_working(agent, state));
    let content = match shown {
        ActionState::Checking => spinner(format!("Checking {}", agent.name), design),
        ActionState::Busy(label) => busy_button(agent, label, design),
        ActionState::Offer(offered) => offer_button(agent.id, offered, design),
        ActionState::Ready => ready(&design.theme),
    };
    // Keyed by state so each change fades in, instead of one control snapping into another.
    let fade_in = Transition::asymmetric(Transition::scale(0.95), Transition::none()).springs(SpringPair::new(motion::CONTROL, Spring::NONE));
    row().key(format!("agent-{:?}-action-{shown:?}", agent.id)).w_full().center().transition(fade_in).child(content)
}

fn busy_button(agent: &AgentStatus, label: &str, design: &Design) -> El {
    let agent_id = agent.id;
    Button::new(label)
        .key(format!("agent-{agent_id:?}-open-job"))
        .variant(ButtonVariant::Secondary)
        .busy(format!("{} is working", agent.name))
        .on_press(move |state: &mut Kosmos| state.shell.open_job(agent_id))
        .build(design)
        .w_full()
}

fn offer_button(agent_id: AgentId, offered: AgentAction, design: &Design) -> El {
    let variant = match offered {
        AgentAction::Run(JobAction::Update) | AgentAction::Retry => ButtonVariant::Secondary,
        AgentAction::Run(_) => ButtonVariant::Default,
    };
    Button::new(offered.label())
        .key(format!("agent-{agent_id:?}-{}", offered.label().to_lowercase().replace(' ', "-")))
        .variant(variant)
        .on_press(move |state: &mut Kosmos| take_action(state, agent_id, offered))
        .build(design)
        .w_full()
}

/// A job opens its terminal before the server answers; a retry only checks again.
fn take_action(state: &mut Kosmos, agent_id: AgentId, offered: AgentAction) {
    match offered {
        AgentAction::Retry => agents::refresh(state),
        AgentAction::Run(job) => {
            state.shell.open_job(agent_id);
            agents::run_job(state, agent_id, job);
        }
    }
}

fn ready(theme: &Theme) -> El {
    let ink = theme.success_foreground;
    row().center_y().gap(space(1.0)).child(icon(&icons::CHECK, ICON_SM).color(ink).a11y_hidden()).child(text("Ready").font(medium(theme.text.xs)).color(ink))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{agent, job, update};
    use kosmos_contracts::{AgentJobKind, AgentJobPhase};

    fn claude(readiness: AgentReadiness) -> AgentStatus {
        agent(AgentId::Claude, readiness)
    }

    #[test]
    fn an_agent_at_rest_offers_its_next_step_or_says_it_is_ready() {
        assert_eq!(action_state(&claude(AgentReadiness::Install), false), ActionState::Offer(AgentAction::Run(JobAction::Install)));
        assert_eq!(action_state(&claude(AgentReadiness::Attention), false), ActionState::Offer(AgentAction::Retry));
        assert_eq!(action_state(&claude(AgentReadiness::Ready), false), ActionState::Ready);
        let outdated = AgentStatus { update: Some(update("2.2.0", true)), ..claude(AgentReadiness::Ready) };
        assert_eq!(action_state(&outdated, false), ActionState::Offer(AgentAction::Run(JobAction::Update)));
    }

    #[test]
    fn a_check_holds_the_action_until_it_is_done() {
        assert_eq!(action_state(&claude(AgentReadiness::Checking), false), ActionState::Checking);
        let rechecking = AgentStatus { checking: true, ..claude(AgentReadiness::SignIn) };
        assert_eq!(action_state(&rechecking, false), ActionState::Checking);
        assert_eq!(action_state(&rechecking, true), ActionState::Busy("Signing in…"), "its own job's re-check doesn't hide the job");
    }

    #[test]
    fn a_working_agent_says_what_it_is_doing() {
        let starting = claude(AgentReadiness::Install);
        assert_eq!(action_state(&starting, true), ActionState::Busy("Installing…"), "before the server answers, the request says what's coming");
        let updating = AgentStatus { job: Some(job("job", AgentJobKind::Update, AgentJobPhase::Running, "")), ..claude(AgentReadiness::Ready) };
        assert_eq!(action_state(&updating, true), ActionState::Busy("Updating…"));
        assert_eq!(action_state(&claude(AgentReadiness::Attention), true), ActionState::Busy("Working…"));
    }
}
