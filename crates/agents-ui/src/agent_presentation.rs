//! What an agent's status says in words: its detail line, the next step, and what a job is called.

use kosmos_app::stores::agents::JobAction;
use kosmos_contracts::{AgentJobKind, AgentReadiness, AgentStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Warn,
    Danger,
    Idle,
}

/// The one thing the agent's card offers to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAction {
    Run(JobAction),
    /// Checks again, for an agent whose sign-in couldn't be confirmed.
    Retry,
}

impl AgentAction {
    pub fn label(self) -> &'static str {
        match self {
            AgentAction::Run(JobAction::Install) => "Install",
            AgentAction::Run(JobAction::SignIn) => "Sign in",
            AgentAction::Run(JobAction::Update) => "Update",
            AgentAction::Retry => "Retry",
        }
    }

    /// The job this action starts; a retry starts none.
    pub fn job_kind(self) -> Option<AgentJobKind> {
        match self {
            AgentAction::Run(JobAction::Install) => Some(AgentJobKind::Install),
            AgentAction::Run(JobAction::SignIn) => Some(AgentJobKind::SignIn),
            AgentAction::Run(JobAction::Update) => Some(AgentJobKind::Update),
            AgentAction::Retry => None,
        }
    }
}

pub fn agent_tone(agent: &AgentStatus) -> Tone {
    match agent.readiness {
        AgentReadiness::Ready => Tone::Ok,
        AgentReadiness::SignIn => Tone::Warn,
        AgentReadiness::Attention => Tone::Danger,
        AgentReadiness::Checking | AgentReadiness::Install => Tone::Idle,
    }
}

pub fn agent_detail(agent: &AgentStatus) -> String {
    match agent.readiness {
        AgentReadiness::Checking => "Checking…".to_owned(),
        AgentReadiness::Install => "Not installed".to_owned(),
        AgentReadiness::SignIn => format!("{} · Not signed in", installed_version(agent)),
        AgentReadiness::Attention => agent.message.clone().unwrap_or_else(|| "Couldn't confirm it's signed in".to_owned()),
        AgentReadiness::Ready => ready_detail(agent),
    }
}

fn installed_version(agent: &AgentStatus) -> &str {
    agent.version.as_deref().unwrap_or("Installed")
}

fn ready_detail(agent: &AgentStatus) -> String {
    let version = installed_version(agent);
    let Some(update) = &agent.update else {
        let account = agent.auth.account.as_deref().map(|account| format!(" · {account}")).unwrap_or_default();
        return format!("{version}{account}");
    };
    let how = if update.automatic { "" } else { " · update manually" };
    format!("{version} → {}{how}", update.latest_version)
}

pub fn agent_action(agent: &AgentStatus) -> Option<AgentAction> {
    match agent.readiness {
        AgentReadiness::Install => Some(AgentAction::Run(JobAction::Install)),
        AgentReadiness::SignIn => Some(AgentAction::Run(JobAction::SignIn)),
        AgentReadiness::Attention => Some(AgentAction::Retry),
        AgentReadiness::Ready => agent.update.as_ref().filter(|update| update.automatic).map(|_| AgentAction::Run(JobAction::Update)),
        AgentReadiness::Checking => None,
    }
}

pub fn job_title(kind: AgentJobKind, agent_name: &str) -> String {
    match kind {
        AgentJobKind::Install => format!("Installing {agent_name}"),
        AgentJobKind::Update => format!("Updating {agent_name}"),
        AgentJobKind::SignIn => format!("Signing in to {agent_name}"),
    }
}

pub fn job_progress(kind: AgentJobKind) -> &'static str {
    match kind {
        AgentJobKind::Install => "Installing…",
        AgentJobKind::Update => "Updating…",
        AgentJobKind::SignIn => "Signing in…",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{agent, update};
    use kosmos_contracts::AgentId;

    fn with(readiness: AgentReadiness, change: impl FnOnce(&mut AgentStatus)) -> AgentStatus {
        let mut status = agent(AgentId::Claude, readiness);
        change(&mut status);
        status
    }

    #[test]
    fn each_readiness_has_its_tone_and_next_step() {
        let cases = [
            (AgentReadiness::Checking, Tone::Idle, None),
            (AgentReadiness::Install, Tone::Idle, Some(AgentAction::Run(JobAction::Install))),
            (AgentReadiness::SignIn, Tone::Warn, Some(AgentAction::Run(JobAction::SignIn))),
            (AgentReadiness::Attention, Tone::Danger, Some(AgentAction::Retry)),
            (AgentReadiness::Ready, Tone::Ok, None),
        ];
        for (readiness, tone, action) in cases {
            let status = with(readiness, |_| ());
            assert_eq!((agent_tone(&status), agent_action(&status)), (tone, action), "{readiness:?}");
        }
    }

    #[test]
    fn only_an_update_kosmos_can_run_is_offered() {
        let automatic = with(AgentReadiness::Ready, |status| status.update = Some(update("2.2.0", true)));
        let manual = with(AgentReadiness::Ready, |status| status.update = Some(update("2.2.0", false)));
        assert_eq!(agent_action(&automatic), Some(AgentAction::Run(JobAction::Update)));
        assert_eq!(agent_action(&manual), None);
        assert_eq!(agent_detail(&automatic), "2.1.0 → 2.2.0");
        assert_eq!(agent_detail(&manual), "2.1.0 → 2.2.0 · update manually");
    }

    #[test]
    fn the_detail_says_what_is_missing() {
        assert_eq!(agent_detail(&with(AgentReadiness::Checking, |_| ())), "Checking…");
        assert_eq!(agent_detail(&with(AgentReadiness::Install, |_| ())), "Not installed");
        assert_eq!(agent_detail(&with(AgentReadiness::SignIn, |_| ())), "2.1.0 · Not signed in");
        assert_eq!(agent_detail(&with(AgentReadiness::SignIn, |status| status.version = None)), "Installed · Not signed in");
        assert_eq!(agent_detail(&with(AgentReadiness::Attention, |_| ())), "Couldn't confirm it's signed in");
        assert_eq!(agent_detail(&with(AgentReadiness::Attention, |status| status.message = Some("Keychain is locked".into()))), "Keychain is locked");
    }

    #[test]
    fn a_ready_agent_names_its_account_when_it_has_one() {
        assert_eq!(agent_detail(&with(AgentReadiness::Ready, |_| ())), "2.1.0");
        assert_eq!(agent_detail(&with(AgentReadiness::Ready, |status| status.auth.account = Some("ada@example.com".into()))), "2.1.0 · ada@example.com");
    }

    #[test]
    fn jobs_are_named_after_what_they_do() {
        assert_eq!(job_title(AgentJobKind::Install, "Codex"), "Installing Codex");
        assert_eq!(job_title(AgentJobKind::Update, "Codex"), "Updating Codex");
        assert_eq!(job_title(AgentJobKind::SignIn, "Codex"), "Signing in to Codex");
        assert_eq!(job_progress(AgentJobKind::SignIn), "Signing in…");
    }
}
