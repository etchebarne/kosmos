use std::collections::{BTreeMap, BTreeSet};

use kosmos_contracts::{AgentId, ChatCommandsChanged, ChatCommandsMethod, ChatCommandsParams, SlashCommand};

use crate::Kosmos;

/// An agent in a folder: what it offers there is its own.
pub type CommandsKey = (AgentId, String);

#[derive(Debug, Default)]
pub struct SlashCommandsStore {
    /// What each agent offers in each folder.
    pub commands: BTreeMap<CommandsKey, Vec<SlashCommand>>,
    asking: BTreeSet<CommandsKey>,
}

impl SlashCommandsStore {
    pub fn offered(&self, agent_id: AgentId, cwd: &str) -> &[SlashCommand] {
        self.commands.get(&(agent_id, cwd.to_owned())).map_or(&[], Vec::as_slice)
    }
}

/// Asks the server, which answers from what it knows and keeps that fresh; a session's own list arrives by itself.
pub fn load(state: &mut Kosmos, agent_id: AgentId, cwd: &str) {
    let key = (agent_id, cwd.to_owned());
    if !state.slash_commands.asking.insert(key.clone()) {
        return;
    }
    state.server.call::<ChatCommandsMethod>(ChatCommandsParams { agent_id, cwd: cwd.to_owned() }, move |state, _, answer| {
        state.slash_commands.asking.remove(&key);
        if let Ok(result) = answer {
            state.slash_commands.commands.insert(key, result.commands);
        }
    });
}

pub(crate) fn changed(state: &mut Kosmos, changed: ChatCommandsChanged) {
    state.slash_commands.commands.insert((changed.agent_id, changed.cwd), changed.commands);
}
