use std::collections::{BTreeMap, BTreeSet};

use kosmos_contracts::{AgentChatOptions, AgentId, AgentParams, ChatOptionsMethod};

use crate::Kosmos;

#[derive(Debug, Default)]
pub struct ChatOptionsStore {
    /// What each agent offers the composer, once it has answered.
    pub options: BTreeMap<AgentId, AgentChatOptions>,
    asking: BTreeSet<AgentId>,
}

/// Asks the agent once; a failed ask is retried the next time.
pub fn load(state: &mut Kosmos, agent_id: AgentId) {
    if state.chat_options.options.contains_key(&agent_id) || !state.chat_options.asking.insert(agent_id) {
        return;
    }
    state.server.call::<ChatOptionsMethod>(AgentParams { agent_id }, move |state, _, answer| {
        state.chat_options.asking.remove(&agent_id);
        if let Ok(options) = answer {
            state.chat_options.options.insert(agent_id, options);
        }
    });
}
