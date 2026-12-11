use serde::{Deserialize, Serialize};

use super::composer::ChatAttachment;
use super::request::ChatRequest;

/// How full the model's context is, in tokens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChatUsage {
    pub used: f64,
    pub max: Option<f64>,
}

/// A message sent while a turn was running, not yet in the conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedMessage {
    pub id: String,
    pub text: String,
    pub attachments: Vec<ChatAttachment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatStatus {
    Idle,
    Running,
}

/// Everything about a thread's session that isn't a conversation item; small, so it's sent whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatState {
    pub status: ChatStatus,
    /// Unix ms, while a turn runs.
    pub turn_started_at: Option<f64>,
    pub requests: Vec<ChatRequest>,
    pub queued: Vec<QueuedMessage>,
    /// Sent into the running turn, which hasn't read them yet; the agent reads between steps.
    pub steering: Vec<QueuedMessage>,
    /// The queue waits for the user: they stopped a turn, or one failed, with messages still queued.
    pub queue_held: bool,
    /// Another app is running a turn on this thread. Its work shows as it's written to the agent's
    /// history, but the turn isn't Kosmos's to steer, stop or add to until it ends.
    pub elsewhere: bool,
    /// The running turn is a compaction the user asked for, which takes no steers.
    pub compacting: bool,
    pub usage: Option<ChatUsage>,
    /// Unix ms until which the agent keeps the conversation cached, where it says; past it, the
    /// whole context is paid for again.
    pub cache_expires_at: Option<f64>,
}

/// The state of a thread nobody has talked to here yet.
pub const IDLE_CHAT_STATE: ChatState = ChatState {
    status: ChatStatus::Idle,
    turn_started_at: None,
    requests: Vec::new(),
    queued: Vec::new(),
    steering: Vec::new(),
    queue_held: false,
    elsewhere: false,
    compacting: false,
    usage: None,
    cache_expires_at: None,
};
