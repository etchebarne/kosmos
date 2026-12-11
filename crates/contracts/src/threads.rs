use serde::{Deserialize, Serialize};

use crate::agents::AgentId;
use crate::event::define_event;
use crate::method::{NoParams, NoResult, define_method};

/// The folder a thread's work belongs to: the git checkout holding its directory, worktrees counted under their main one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ThreadProject {
    pub path: String,
    pub name: String,
}

/// Where a turn is running: in Kosmos, or in another app that Kosmos can only watch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThreadRunning {
    Here,
    Elsewhere,
}

/// One conversation from an agent's own history, wherever it was started: the agent's app, another
/// tool, or Kosmos. Read from the agent's store, never copied.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadSummary {
    /// `<agent>:<the agent's own session id>`, so the same session is one thread however it's found.
    pub id: String,
    pub agent: AgentId,
    /// The agent's own session id, the one its `resume` takes.
    pub native_id: String,
    pub title: String,
    pub cwd: String,
    pub branch: Option<String>,
    /// Null for threads outside any project, such as ones run in the home folder.
    pub project: Option<ThreadProject>,
    /// Unix ms.
    pub created_at: f64,
    pub updated_at: f64,
    /// Finished work, shelved below the active threads.
    pub settled: bool,
    /// Null when no turn is running on it right now.
    pub running: Option<ThreadRunning>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ThreadsSnapshot {
    /// Most recently active first.
    pub threads: Vec<ThreadSummary>,
    pub scanning: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadsSettleParams {
    pub id: String,
    pub settled: bool,
}

define_method!(ThreadsGetMethod, "threads.get", NoParams => ThreadsSnapshot);
define_method!(
    /// Rescans the agents' histories, unless one was just done; changes arrive as `threads.changed`.
    ThreadsRefreshMethod, "threads.refresh", NoParams => NoResult
);
define_method!(
    /// Settles a thread, or brings a settled one back among the active; the change arrives as `threads.changed`.
    ThreadsSettleMethod, "threads.settle", ThreadsSettleParams => NoResult
);

define_event!(ThreadsChangedEvent, "threads.changed", ThreadsSnapshot);
