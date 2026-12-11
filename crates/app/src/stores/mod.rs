//! One module per thing the window keeps track of. Each holds what the server last said and the
//! functions that ask it for more; the server's events land in the same place.

pub mod agents;
pub mod chat;
pub mod chat_options;
pub mod connection;
pub mod drafts;
pub mod folder_picker;
pub mod onboarding;
pub mod settings;
pub mod shell;
pub mod slash_commands;
pub mod thread_picker;
pub mod threads;
pub mod timeline_views;
pub mod usage;
pub mod workspaces;
pub mod zoom;

use kosmos_contracts::{
    AgentJobOutputEvent, AgentUpdatedEvent, ChatChangedEvent, ChatCommandsChangedEvent, SettingsChangedEvent, ThreadsChangedEvent,
    UsageChangedEvent, WorkspacesChangedEvent,
};
use kosmos_rpc::{Client, Subscription};
use rune::AppHandle;

use crate::Kosmos;
use crate::server::on_event;

/// Every event the server pushes, each to the store it belongs to.
pub(crate) fn listen(client: &Client, handle: &AppHandle<Kosmos>) -> Vec<Subscription> {
    vec![
        on_event::<AgentUpdatedEvent>(client, handle, |state, _, status| agents::updated(state, status)),
        on_event::<AgentJobOutputEvent>(client, handle, |state, _, chunk| agents::job_output(state, &chunk)),
        on_event::<SettingsChangedEvent>(client, handle, |state, _, settings| settings::adopt(state, settings)),
        on_event::<UsageChangedEvent>(client, handle, |state, _, snapshot| state.usage.snapshot = snapshot),
        on_event::<ThreadsChangedEvent>(client, handle, |state, _, snapshot| threads::adopt(state, snapshot)),
        on_event::<ChatChangedEvent>(client, handle, |state, _, changed| chat::receive(state, changed)),
        on_event::<ChatCommandsChangedEvent>(client, handle, |state, _, changed| slash_commands::changed(state, changed)),
        on_event::<WorkspacesChangedEvent>(client, handle, |state, _, snapshot| workspaces::adopt(state, snapshot)),
    ]
}

/// Reads everything from the server: at the start, and again whenever it comes back.
pub(crate) fn load(state: &mut Kosmos) {
    onboarding::load(state);
    agents::load(state);
    settings::load(state);
    workspaces::load(state);
    threads::load(state);
    usage::load(state);
    chat::reopen(state);
}
