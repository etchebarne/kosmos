//! What every row of a conversation needs to know about the thread it's in.

use kosmos_app::Kosmos;
use kosmos_contracts::{ChatSnapshot, ToolItem};
use kosmos_design::{Design, Theme};

use crate::message_items::MessageLook;
use crate::timeline::TimelineIndex;

pub struct Scope<'a> {
    pub state: &'a Kosmos,
    pub design: &'a Design,
    pub chat: &'a ChatSnapshot,
    pub index: &'a TimelineIndex,
    pub look: MessageLook<'a>,
}

impl<'a> Scope<'a> {
    pub fn thread_id(&self) -> &'a str {
        &self.chat.thread_id
    }

    pub fn theme(&self) -> &'a Theme {
        &self.design.theme
    }

    /// A subagent's own calls, by the id of the call that ran it.
    pub fn calls(&self, parent_id: &str) -> Vec<&'a ToolItem> {
        self.index.calls(&self.chat.items, parent_id)
    }
}
