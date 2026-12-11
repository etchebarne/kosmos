//! Agents and jobs made by hand, for the gallery and the tests.

use kosmos_contracts::{AgentAuth, AgentAuthStatus, AgentId, AgentInstallChannel, AgentJob, AgentJobKind, AgentJobPhase, AgentReadiness, AgentStatus, AgentUpdate};

pub fn agent(id: AgentId, readiness: AgentReadiness) -> AgentStatus {
    let installed = !matches!(readiness, AgentReadiness::Checking | AgentReadiness::Install);
    let signed_in = readiness == AgentReadiness::Ready;
    AgentStatus {
        id,
        name: name(id).to_owned(),
        readiness,
        checking: readiness == AgentReadiness::Checking,
        installed,
        version: installed.then(|| "2.1.0".to_owned()),
        channel: installed.then_some(AgentInstallChannel::Native),
        auth: AgentAuth { status: if signed_in { AgentAuthStatus::Authenticated } else { AgentAuthStatus::Unauthenticated }, account: None },
        update: None,
        message: None,
        job: None,
    }
}

fn name(id: AgentId) -> &'static str {
    match id {
        AgentId::Claude => "Claude Code",
        AgentId::Codex => "Codex",
        AgentId::Gemini => "Gemini CLI",
        AgentId::Opencode => "OpenCode",
        AgentId::Grok => "Grok Build",
    }
}

pub fn update(latest_version: &str, automatic: bool) -> AgentUpdate {
    AgentUpdate { latest_version: latest_version.to_owned(), command: None, automatic }
}

pub fn job(id: &str, kind: AgentJobKind, phase: AgentJobPhase, output: &str) -> AgentJob {
    let exit_code = match phase {
        AgentJobPhase::Running | AgentJobPhase::Cancelled => None,
        AgentJobPhase::Succeeded => Some(0),
        AgentJobPhase::Failed => Some(1),
    };
    AgentJob { id: id.to_owned(), kind, command: command(kind).to_owned(), phase, exit_code, output: output.to_owned(), output_start: 0 }
}

fn command(kind: AgentJobKind) -> &'static str {
    match kind {
        AgentJobKind::Install => "curl -fsSL https://claude.ai/install.sh | bash",
        AgentJobKind::Update => "claude update",
        AgentJobKind::SignIn => "claude auth login",
    }
}
