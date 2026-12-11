use serde::{Deserialize, Serialize};

use super::item::ChatItem;
use super::state::ChatState;
use crate::agents::AgentId;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSnapshot {
    pub thread_id: String,
    pub agent: AgentId,
    pub cwd: String,
    /// Counts every change to this thread; a change at or below a snapshot's revision is already in it.
    pub revision: u64,
    pub items: Vec<ChatItem>,
    pub state: ChatState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", rename_all_fields = "camelCase")]
pub enum ChatChange {
    /// Adds the item, or replaces the one with its id.
    Item { item: ChatItem },
    /// Streamed text to append to an assistant or reasoning item.
    Text { item_id: String, text: String },
    /// Streamed output to append to a tool item.
    Output { item_id: String, text: String },
    State { state: ChatState },
    /// The whole conversation, read again from the agent's history after another app took the thread on.
    Items { items: Vec<ChatItem> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatChanged {
    pub thread_id: String,
    pub revision: u64,
    pub change: ChatChange,
}

/// The snapshot with one change applied; the single definition of what each change means.
pub fn apply_chat_change(snapshot: &ChatSnapshot, changed: &ChatChanged) -> ChatSnapshot {
    if changed.revision <= snapshot.revision {
        return snapshot.clone();
    }
    let next = ChatSnapshot { revision: changed.revision, ..snapshot.clone() };
    match &changed.change {
        ChatChange::Item { item } => ChatSnapshot { items: upsert_item(&snapshot.items, item), ..next },
        ChatChange::Text { item_id, text } => ChatSnapshot { items: map_item(&snapshot.items, item_id, |item| with_text(item, text)), ..next },
        ChatChange::Output { item_id, text } => ChatSnapshot { items: map_item(&snapshot.items, item_id, |item| with_output(item, text)), ..next },
        ChatChange::State { state } => ChatSnapshot { state: state.clone(), ..next },
        ChatChange::Items { items } => ChatSnapshot { items: items.clone(), ..next },
    }
}

fn upsert_item(items: &[ChatItem], item: &ChatItem) -> Vec<ChatItem> {
    let mut next = items.to_vec();
    match next.iter_mut().find(|existing| existing.id() == item.id()) {
        Some(existing) => *existing = item.clone(),
        None => next.push(item.clone()),
    }
    next
}

fn map_item(items: &[ChatItem], item_id: &str, change: impl Fn(&ChatItem) -> ChatItem) -> Vec<ChatItem> {
    items.iter().map(|item| if item.id() == item_id { change(item) } else { item.clone() }).collect()
}

fn with_text(item: &ChatItem, text: &str) -> ChatItem {
    let mut next = item.clone();
    match &mut next {
        ChatItem::Assistant(assistant) => assistant.text.push_str(text),
        ChatItem::Reasoning(reasoning) => reasoning.text.push_str(text),
        _ => {}
    }
    next
}

fn with_output(item: &ChatItem, text: &str) -> ChatItem {
    let mut next = item.clone();
    if let ChatItem::Tool(tool) = &mut next {
        tool.output.get_or_insert_default().push_str(text);
    }
    next
}
