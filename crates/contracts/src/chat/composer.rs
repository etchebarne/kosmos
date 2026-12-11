use serde::{Deserialize, Serialize};

use crate::agents::AgentId;

/// How much an agent may do without asking, the same four steps for every agent; each adapter maps
/// them onto its own permission settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccessMode {
    Supervised,
    AcceptEdits,
    Auto,
    Full,
}

/// A file sent along with a message, already on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatAttachment {
    pub name: String,
    pub media_type: String,
    pub path: String,
}

/// What a turn runs with. A null model or effort leaves the choice to the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnSelection {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub access: AccessMode,
}

/// Something the agent does when a message begins with a slash and its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlashCommand {
    /// Without the slash.
    pub name: String,
    pub description: String,
    /// What it takes after its name, such as `<file>`; empty when nothing.
    pub argument_hint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffortOption {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelOption {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// Empty when the model's reasoning can't be set.
    pub efforts: Vec<EffortOption>,
    pub default_effort: Option<String>,
}

/// What the composer can offer for one agent, asked of the agent itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentChatOptions {
    pub agent: AgentId,
    pub models: Vec<ModelOption>,
    pub default_model: Option<String>,
    /// The access modes this agent can honor, loosest last.
    pub access_modes: Vec<AccessMode>,
    pub images: bool,
}

/// What a message sent while a turn runs does: join that turn, or wait for it to end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FollowUp {
    Steer,
    Queue,
}

/// Below this much context, a thread left idle isn't worth compacting: sending it whole again costs little.
pub const IDLE_COMPACTION_MIN_TOKENS: u64 = 200_000;

/// The message runs a slash command, which is a turn of its own rather than something to say to a running one.
pub fn is_slash_command<Attachment>(text: &str, attachments: &[Attachment]) -> bool {
    attachments.is_empty() && starts_with_command(js_trim(text))
}

/// The message is the bare compact command: a compaction of the thread rather than something said in it.
pub fn is_compact_command<Attachment>(text: &str, attachments: &[Attachment]) -> bool {
    attachments.is_empty() && js_trim(text).eq_ignore_ascii_case("/compact")
}

/// `/^\/[\w:-]+(\s|$)/`, as the server tests it.
fn starts_with_command(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('/') else { return false };
    let after_name = rest.trim_start_matches(is_command_name_char);
    after_name.len() < rest.len() && after_name.chars().next().is_none_or(is_js_whitespace)
}

fn is_command_name_char(char: char) -> bool {
    char.is_ascii_alphanumeric() || matches!(char, '_' | ':' | '-')
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

// JavaScript's `trim` and `\s` take U+FEFF for whitespace and leave U+0085 alone; Rust's do the reverse.
fn is_js_whitespace(char: char) -> bool {
    char == '\u{feff}' || (char != '\u{85}' && char.is_whitespace())
}
