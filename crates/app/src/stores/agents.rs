use std::collections::{BTreeMap, BTreeSet};

use kosmos_contracts::{
    AgentId, AgentJob, AgentJobOutput, AgentParams, AgentStatus, AgentsCancelJobMethod, AgentsInstallMethod, AgentsListMethod,
    AgentsRefreshMethod, AgentsSignInMethod, AgentsUpdateMethod, NoParams, apply_job_output,
};
use kosmos_rpc::CallError;
use rune::Tx;

use crate::{Kosmos, call_error_message};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobAction {
    Install,
    Update,
    SignIn,
}

#[derive(Debug, Default)]
pub struct AgentsStore {
    pub agents: Vec<AgentStatus>,
    /// Agents whose job request is in flight, so the terminal opens before the server answers.
    pub starting: BTreeSet<AgentId>,
    pub errors: BTreeMap<AgentId, String>,
}

impl AgentsStore {
    pub fn agent(&self, agent_id: AgentId) -> Option<&AgentStatus> {
        self.agents.iter().find(|agent| agent.id == agent_id)
    }

    /// The agent's name as its definition gives it, the one place agent names come from.
    pub fn name(&self, agent_id: AgentId) -> String {
        self.agent(agent_id).map_or_else(|| wire_name(agent_id), |agent| agent.name.clone())
    }
}

fn wire_name(agent_id: AgentId) -> String {
    serde_json::to_value(agent_id).ok().and_then(|id| id.as_str().map(str::to_owned)).unwrap_or_default()
}

pub(crate) fn load(state: &mut Kosmos) {
    state.server.call::<AgentsListMethod>(NoParams {}, |state, _, answer| {
        if let Ok(agents) = answer {
            state.agents.agents = agents;
        }
    });
    refresh(state);
}

pub fn refresh(state: &mut Kosmos) {
    state.server.tell::<AgentsRefreshMethod>(NoParams {});
}

pub fn run_job(state: &mut Kosmos, agent_id: AgentId, action: JobAction) {
    state.agents.starting.insert(agent_id);
    state.agents.errors.remove(&agent_id);
    let params = AgentParams { agent_id };
    let started = move |state: &mut Kosmos, _: &mut Tx, answer: Result<AgentJob, CallError>| job_started(state, agent_id, answer);
    match action {
        JobAction::Install => state.server.call::<AgentsInstallMethod>(params, started),
        JobAction::Update => state.server.call::<AgentsUpdateMethod>(params, started),
        JobAction::SignIn => state.server.call::<AgentsSignInMethod>(params, started),
    }
}

fn job_started(state: &mut Kosmos, agent_id: AgentId, answer: Result<AgentJob, CallError>) {
    state.agents.starting.remove(&agent_id);
    match answer {
        Ok(job) => keep_job(&mut state.agents.agents, agent_id, job),
        Err(error) => drop(state.agents.errors.insert(agent_id, call_error_message(&error))),
    }
}

/// The job result can land after a fresher `agent.updated`; never replace a newer job with it.
fn keep_job(agents: &mut [AgentStatus], agent_id: AgentId, job: AgentJob) {
    let stale = |agent: &&mut AgentStatus| agent.id == agent_id && agent.job.as_ref().is_none_or(|current| current.id != job.id);
    if let Some(agent) = agents.iter_mut().find(stale) {
        agent.job = Some(job);
    }
}

pub fn cancel_job(state: &mut Kosmos, agent_id: AgentId) {
    state.server.tell::<AgentsCancelJobMethod>(AgentParams { agent_id });
}

pub(crate) fn updated(state: &mut Kosmos, status: AgentStatus) {
    match state.agents.agents.iter_mut().find(|agent| agent.id == status.id) {
        Some(agent) => *agent = status,
        None => state.agents.agents.push(status),
    }
}

pub(crate) fn job_output(state: &mut Kosmos, chunk: &AgentJobOutput) {
    let running = state.agents.agents.iter_mut().filter_map(|agent| agent.job.as_mut()).find(|job| job.id == chunk.job_id);
    if let Some(job) = running {
        *job = apply_job_output(job, chunk);
    }
}
