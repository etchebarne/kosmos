use serde::{Deserialize, Serialize};

use crate::event::define_event;
use crate::method::{NoParams, NoResult, define_method};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentId {
    Claude,
    Codex,
    Gemini,
    Opencode,
    Grok,
}

/// How the agent's CLI got onto this machine; it decides how Kosmos can update it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentInstallChannel {
    Native,
    Npm,
    Pnpm,
    Bun,
    Homebrew,
    Mise,
    Nix,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentAuthStatus {
    Authenticated,
    Unauthenticated,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentAuth {
    pub status: AgentAuthStatus,
    pub account: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentUpdate {
    pub latest_version: String,
    /// Shown to the user; Kosmos runs it when `automatic`, otherwise the user does.
    pub command: Option<String>,
    pub automatic: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentJobKind {
    Install,
    Update,
    SignIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentJobPhase {
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentJob {
    pub id: String,
    pub kind: AgentJobKind,
    pub command: String,
    pub phase: AgentJobPhase,
    pub exit_code: Option<i64>,
    /// Terminal output kept by the server; `output_start` is its offset in the whole stream,
    /// counted in UTF-16 code units as the server's strings are.
    pub output: String,
    pub output_start: u64,
}

/// What the user has to do next; derived by core so every client agrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentReadiness {
    Checking,
    Install,
    SignIn,
    Attention,
    Ready,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStatus {
    pub id: AgentId,
    pub name: String,
    pub readiness: AgentReadiness,
    pub checking: bool,
    pub installed: bool,
    pub version: Option<String>,
    pub channel: Option<AgentInstallChannel>,
    pub auth: AgentAuth,
    pub update: Option<AgentUpdate>,
    pub message: Option<String>,
    pub job: Option<AgentJob>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentParams {
    pub agent_id: AgentId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentsWriteJobInputParams {
    pub agent_id: AgentId,
    pub data: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentsResizeJobParams {
    pub agent_id: AgentId,
    pub cols: u32,
    pub rows: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentJobOutput {
    pub agent_id: AgentId,
    pub job_id: String,
    /// Where `data` begins in the job's whole stream, in UTF-16 code units.
    pub offset: u64,
    pub data: String,
}

define_method!(AgentsListMethod, "agents.list", NoParams => Vec<AgentStatus>);
define_method!(
    /// Starts fresh checks; results arrive as `agent.updated` events.
    AgentsRefreshMethod, "agents.refresh", NoParams => NoResult
);
define_method!(AgentsInstallMethod, "agents.install", AgentParams => AgentJob);
define_method!(AgentsUpdateMethod, "agents.update", AgentParams => AgentJob);
define_method!(AgentsSignInMethod, "agents.signIn", AgentParams => AgentJob);
define_method!(AgentsCancelJobMethod, "agents.cancelJob", AgentParams => NoResult);
define_method!(AgentsWriteJobInputMethod, "agents.writeJobInput", AgentsWriteJobInputParams => NoResult);
define_method!(AgentsResizeJobMethod, "agents.resizeJob", AgentsResizeJobParams => NoResult);

define_event!(AgentUpdatedEvent, "agent.updated", AgentStatus);
define_event!(AgentJobOutputEvent, "agent.jobOutput", AgentJobOutput);
