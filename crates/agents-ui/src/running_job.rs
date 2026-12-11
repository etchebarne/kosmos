//! The install, update or sign-in in progress, one click from its terminal.

use kosmos_app::Kosmos;
use kosmos_contracts::{AgentJobPhase, AgentStatus};
use kosmos_design::Design;
use kosmos_design::components::spinner::sized_spinner;
use kosmos_design::components::{status_bar_item, status_bar_text};
use kosmos_design::spacing::ICON_XS;
use rune::El;

use crate::agent_presentation::job_title;

/// Whether the agent has a job under way, counting one whose request is still in flight.
pub fn is_working(agent: &AgentStatus, state: &Kosmos) -> bool {
    state.agents.starting.contains(&agent.id) || agent.job.as_ref().is_some_and(|job| job.phase == AgentJobPhase::Running)
}

/// What the entry says: the first job by name, and how many more run behind it.
fn running_label(running: &[&AgentStatus]) -> Option<String> {
    let first = running.first()?;
    let title = first.job.as_ref().map_or_else(|| format!("Starting {}", first.name), |job| job_title(job.kind, &first.name));
    let more = if running.len() > 1 { format!(" +{}", running.len() - 1) } else { String::new() };
    Some(format!("{title}…{more}"))
}

pub fn running_job_item(state: &Kosmos, design: &Design) -> Option<El> {
    let running: Vec<&AgentStatus> = state.agents.agents.iter().filter(|agent| is_working(agent, state)).collect();
    let label = running_label(&running)?;
    let first = running.first()?;
    let agent_id = first.id;
    let item = status_bar_item("running-job")
        .child(sized_spinner(format!("{} is working", first.name), ICON_XS, design))
        .child(status_bar_text(label, &design.theme).truncate())
        .on_press(move |state: &mut Kosmos| state.shell.open_job(agent_id));
    Some(item.build(design))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{agent, job};
    use kosmos_contracts::{AgentId, AgentJobKind, AgentReadiness};

    fn installing(id: AgentId) -> AgentStatus {
        AgentStatus { job: Some(job("job", AgentJobKind::Install, AgentJobPhase::Running, "")), ..agent(id, AgentReadiness::Install) }
    }

    #[test]
    fn nothing_running_says_nothing() {
        assert_eq!(running_label(&[]), None);
    }

    #[test]
    fn the_first_job_is_named_and_the_rest_counted() {
        let (claude, codex, starting) = (installing(AgentId::Claude), installing(AgentId::Codex), agent(AgentId::Gemini, AgentReadiness::Install));
        assert_eq!(running_label(&[&claude]).as_deref(), Some("Installing Claude Code…"));
        assert_eq!(running_label(&[&claude, &codex, &starting]).as_deref(), Some("Installing Claude Code… +2"));
        assert_eq!(running_label(&[&starting]).as_deref(), Some("Starting Gemini CLI…"));
    }
}
