use serde::{Deserialize, Serialize};

use super::composer::ChatAttachment;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserItem {
    /// Unique within its thread.
    pub id: String,
    /// Unix ms; 0 when the agent's history doesn't say.
    pub created_at: f64,
    pub text: String,
    pub attachments: Vec<ChatAttachment>,
    /// Sent into a turn already running, rather than starting one.
    pub steer: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantItem {
    pub id: String,
    pub created_at: f64,
    pub text: String,
    pub streaming: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReasoningItem {
    pub id: String,
    pub created_at: f64,
    pub text: String,
    pub streaming: bool,
    /// How long the thinking took, once it's over and when it was timed.
    pub duration_ms: Option<f64>,
}

/// What a tool call does, so every agent's tools read the same; `other` keeps the agent's own name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolKind {
    Command,
    Read,
    Edit,
    Search,
    Fetch,
    Agent,
    Mcp,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolStatus {
    Running,
    Completed,
    Failed,
    Declined,
}

/// One file's change: the text before and after, or a unified patch when that's all the agent gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub path: String,
    pub old_text: Option<String>,
    pub new_text: Option<String>,
    pub patch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolItem {
    pub id: String,
    pub created_at: f64,
    pub tool: ToolKind,
    /// The agent's own name for the tool (`Bash`, `apply_patch`).
    pub name: String,
    /// The one line that says what this call does: the command, the file, the query.
    pub title: String,
    pub status: ToolStatus,
    /// The call's arguments as text worth reading, when the title doesn't already say it all.
    pub input: Option<String>,
    pub output: Option<String>,
    /// Pictures the call returned or looked at, as files on the server's machine; `chat.image` reads one.
    pub images: Vec<String>,
    pub diffs: Vec<FileDiff>,
    pub exit_code: Option<f64>,
    /// The `agent` tool item this call ran under, for a subagent's work.
    pub parent_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlanEntryStatus {
    Pending,
    InProgress,
    Completed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanEntry {
    pub text: String,
    pub status: PlanEntryStatus,
}

/// The agent's own to-do list for the task, replaced whole each time it changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub id: String,
    pub created_at: f64,
    pub entries: Vec<PlanEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoticeLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoticeEnds {
    Interrupted,
    Failed,
}

/// Something that happened to the conversation rather than in it: a failed turn, a stop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticeItem {
    pub id: String,
    pub created_at: f64,
    pub level: NoticeLevel,
    /// Set when the notice ends its turn early: the user stopped it, or it failed.
    pub ends: Option<NoticeEnds>,
    pub text: String,
}

/// Who set a compaction off: the user, the agent on its own, or Kosmos for a thread left idle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompactionTrigger {
    User,
    Agent,
    Idle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompactionStatus {
    Running,
    Completed,
    Failed,
    Stopped,
}

/// The agent summarizing the conversation so far, to make room in its context.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionItem {
    pub id: String,
    pub created_at: f64,
    pub trigger: CompactionTrigger,
    pub status: CompactionStatus,
    /// The context's size in tokens going in and coming out, where the agent says.
    pub before: Option<f64>,
    pub after: Option<f64>,
    /// Why it failed or stopped.
    pub detail: Option<String>,
}

/// One entry of a conversation. `kind` is carried by the variant, so the item structs hold none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ChatItem {
    User(UserItem),
    Assistant(AssistantItem),
    Reasoning(ReasoningItem),
    Tool(ToolItem),
    Plan(PlanItem),
    Notice(NoticeItem),
    Compaction(CompactionItem),
}

impl ChatItem {
    pub fn id(&self) -> &str {
        match self {
            Self::User(item) => &item.id,
            Self::Assistant(item) => &item.id,
            Self::Reasoning(item) => &item.id,
            Self::Tool(item) => &item.id,
            Self::Plan(item) => &item.id,
            Self::Notice(item) => &item.id,
            Self::Compaction(item) => &item.id,
        }
    }
}
