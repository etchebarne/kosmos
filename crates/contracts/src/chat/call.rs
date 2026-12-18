use serde::{Deserialize, Serialize};

use super::change::{ChatChanged, ChatSnapshot};
use super::composer::{AgentChatOptions, ChatAttachment, FollowUp, SlashCommand, TurnSelection};
use super::request::ChatResponse;
use crate::agents::{AgentId, AgentParams};
use crate::event::define_event;
use crate::method::{NoResult, define_method};

/// What every message carries, however it is sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub text: String,
    pub attachments: Vec<ChatAttachment>,
    pub selection: TurnSelection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatCommandsParams {
    pub agent_id: AgentId,
    pub cwd: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatCommandsResult {
    pub commands: Vec<SlashCommand>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatThreadParams {
    pub thread_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatStartParams {
    #[serde(flatten)]
    pub message: Message,
    pub agent_id: AgentId,
    pub cwd: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatStartResult {
    pub thread_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSendParams {
    #[serde(flatten)]
    pub message: Message,
    pub thread_id: String,
    pub follow_up: FollowUp,
    pub compact_first: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatRespondParams {
    pub thread_id: String,
    pub request_id: String,
    pub response: ChatResponse,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatQueuedMessageParams {
    pub thread_id: String,
    pub message_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentsSaveParams {
    pub name: String,
    pub media_type: String,
    /// Base64.
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatImageParams {
    pub thread_id: String,
    /// As the conversation has it: an absolute path, one relative to the thread's folder, or a `file:` URL.
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatImage {
    pub media_type: String,
    /// Base64.
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatCommandsChanged {
    pub agent_id: AgentId,
    pub cwd: String,
    pub commands: Vec<SlashCommand>,
}

define_method!(ChatOptionsMethod, "chat.options", AgentParams => AgentChatOptions);
define_method!(
    /// The folder's slash commands for an agent, as far as they're known before a session there says.
    ChatCommandsMethod, "chat.commands", ChatCommandsParams => ChatCommandsResult
);
define_method!(
    /// The thread's conversation so far, read from the agent's history unless its session is live here.
    ChatOpenMethod, "chat.open", ChatThreadParams => ChatSnapshot
);
define_method!(
    /// Starts a new thread in a folder with its first message; answers once the agent has named the session.
    ChatStartMethod, "chat.start", ChatStartParams => ChatStartResult
);
define_method!(
    /// Sends a message to a thread, resuming its session if needed; `follow_up` says what it does to a
    /// turn already running. `compact_first` compacts an idle thread and sends the message after.
    ChatSendMethod, "chat.send", ChatSendParams => NoResult
);
define_method!(ChatInterruptMethod, "chat.interrupt", ChatThreadParams => NoResult);
define_method!(ChatRespondMethod, "chat.respond", ChatRespondParams => NoResult);
define_method!(ChatUnqueueMethod, "chat.unqueue", ChatQueuedMessageParams => NoResult);
define_method!(
    /// Sends a queued message at once: into the running turn, or as a turn of its own.
    ChatSendNowMethod, "chat.sendNow", ChatQueuedMessageParams => NoResult
);
define_method!(
    /// Lets a held queue go on.
    ChatResumeMethod, "chat.resume", ChatThreadParams => NoResult
);
define_method!(
    /// Keeps bytes that have no path of their own (a pasted image) so they can be attached.
    AttachmentsSaveMethod, "attachments.save", AttachmentsSaveParams => ChatAttachment
);
define_method!(
    /// A picture a conversation shows, read from the server's machine: one a reply points at, or one a
    /// tool call holds. Only a file that is a picture is read.
    ChatImageMethod, "chat.image", ChatImageParams => ChatImage
);

define_event!(ChatChangedEvent, "chat.changed", ChatChanged);
define_event!(
    /// An agent's slash commands in a folder, said by a session running there.
    ChatCommandsChangedEvent, "chat.commandsChanged", ChatCommandsChanged
);
