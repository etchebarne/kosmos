//! What a turn would run with, from the user's last choices and what the agent offers.

use kosmos_contracts::{AccessMode, AgentChatOptions, AgentId, ChatSettings, ModelOption, TurnSelection};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSelection<'a> {
    pub selection: TurnSelection,
    /// The chosen model as the agent describes it; None until the agent has listed its models.
    pub model: Option<&'a ModelOption>,
}

/// What a turn would run with: the user's last choices for this agent, kept only where the agent
/// still offers them. A remembered model or effort that's gone falls back to the agent's default.
pub fn resolve_selection<'a>(chat: &ChatSettings, agent_id: AgentId, options: Option<&'a AgentChatOptions>) -> ResolvedSelection<'a> {
    let Some(options) = options else {
        let selection = TurnSelection { model: chat.models.get(&agent_id).cloned(), effort: chat.efforts.get(&agent_id).cloned(), access: chat.access };
        return ResolvedSelection { selection, model: None };
    };
    let model = chosen_model(chat, agent_id, options);
    let effort = model.and_then(|model| model.efforts.iter().find(|candidate| Some(&candidate.id) == chat.efforts.get(&agent_id))).map(|effort| effort.id.clone());
    let selection = TurnSelection { model: model.map(|model| model.id.clone()), effort, access: offered_access(chat.access, &options.access_modes) };
    ResolvedSelection { selection, model }
}

fn chosen_model<'a>(chat: &ChatSettings, agent_id: AgentId, options: &'a AgentChatOptions) -> Option<&'a ModelOption> {
    let named = |id: Option<&String>| options.models.iter().find(|candidate| Some(&candidate.id) == id);
    named(chat.models.get(&agent_id)).or_else(|| named(options.default_model.as_ref())).or(options.models.first())
}

const STRICTEST_FIRST: [AccessMode; 4] = [AccessMode::Supervised, AccessMode::AcceptEdits, AccessMode::Auto, AccessMode::Full];

/// The wanted mode, or the loosest one the agent has that is no looser than it.
pub fn offered_access(wanted: AccessMode, offered: &[AccessMode]) -> AccessMode {
    if offered.contains(&wanted) || offered.is_empty() {
        return wanted;
    }
    let stricter = STRICTEST_FIRST.iter().take_while(|mode| **mode != wanted).filter(|mode| offered.contains(mode)).last();
    stricter.or_else(|| STRICTEST_FIRST.iter().find(|mode| offered.contains(mode))).copied().unwrap_or(wanted)
}

pub fn access_label(mode: AccessMode) -> &'static str {
    match mode {
        AccessMode::Supervised => "Supervised",
        AccessMode::AcceptEdits => "Accept edits",
        AccessMode::Auto => "Auto",
        AccessMode::Full => "Full access",
    }
}

pub fn access_detail(mode: AccessMode) -> &'static str {
    match mode {
        AccessMode::Supervised => "Asks before commands and edits",
        AccessMode::AcceptEdits => "Edits freely, asks before commands",
        AccessMode::Auto => "Approves routine actions itself",
        AccessMode::Full => "Never asks",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kosmos_contracts::{EffortOption, default_settings};

    const AGENT: AgentId = AgentId::Claude;

    fn model(id: &str, efforts: &[&str]) -> ModelOption {
        let efforts = efforts.iter().map(|effort| EffortOption { id: (*effort).into(), name: effort.to_uppercase() }).collect();
        ModelOption { id: id.into(), name: id.to_uppercase(), description: None, efforts, default_effort: None }
    }

    fn options(default_model: Option<&str>, access_modes: &[AccessMode]) -> AgentChatOptions {
        AgentChatOptions {
            agent: AGENT,
            models: vec![model("opus", &["low", "high"]), model("sonnet", &["low"]), model("haiku", &[])],
            default_model: default_model.map(str::to_owned),
            access_modes: access_modes.to_vec(),
            images: true,
        }
    }

    fn chat(model: Option<&str>, effort: Option<&str>, access: AccessMode) -> ChatSettings {
        let mut chat = default_settings().chat;
        chat.models = model.map(|model| (AGENT, model.to_owned())).into_iter().collect();
        chat.efforts = effort.map(|effort| (AGENT, effort.to_owned())).into_iter().collect();
        chat.access = access;
        chat
    }

    fn selection(model: Option<&str>, effort: Option<&str>, access: AccessMode) -> TurnSelection {
        TurnSelection { model: model.map(str::to_owned), effort: effort.map(str::to_owned), access }
    }

    #[test]
    fn before_the_agent_answers_the_remembered_choices_go_as_they_are() {
        let resolved = resolve_selection(&chat(Some("gone"), Some("max"), AccessMode::Full), AGENT, None);
        assert_eq!(resolved.selection, selection(Some("gone"), Some("max"), AccessMode::Full));
        assert_eq!(resolved.model, None);
        assert_eq!(resolve_selection(&chat(None, None, AccessMode::Auto), AGENT, None).selection, selection(None, None, AccessMode::Auto));
    }

    #[test]
    fn a_remembered_model_and_effort_are_kept_while_still_offered() {
        let offered = options(Some("sonnet"), &STRICTEST_FIRST);
        let resolved = resolve_selection(&chat(Some("opus"), Some("high"), AccessMode::Auto), AGENT, Some(&offered));
        assert_eq!(resolved.selection, selection(Some("opus"), Some("high"), AccessMode::Auto));
        assert_eq!(resolved.model.map(|model| model.id.as_str()), Some("opus"));
    }

    #[test]
    fn a_model_that_is_gone_falls_back_to_the_default_then_the_first() {
        let with_default = options(Some("sonnet"), &STRICTEST_FIRST);
        assert_eq!(resolve_selection(&chat(Some("gone"), None, AccessMode::Auto), AGENT, Some(&with_default)).selection.model.as_deref(), Some("sonnet"));
        let without = options(None, &STRICTEST_FIRST);
        assert_eq!(resolve_selection(&chat(None, None, AccessMode::Auto), AGENT, Some(&without)).selection.model.as_deref(), Some("opus"));
        let stale_default = options(Some("retired"), &STRICTEST_FIRST);
        assert_eq!(resolve_selection(&chat(None, None, AccessMode::Auto), AGENT, Some(&stale_default)).selection.model.as_deref(), Some("opus"));
    }

    #[test]
    fn an_effort_the_model_does_not_have_goes_back_to_default() {
        let offered = options(None, &STRICTEST_FIRST);
        assert_eq!(resolve_selection(&chat(Some("sonnet"), Some("high"), AccessMode::Auto), AGENT, Some(&offered)).selection.effort, None);
        assert_eq!(resolve_selection(&chat(Some("haiku"), Some("low"), AccessMode::Auto), AGENT, Some(&offered)).selection.effort, None);
    }

    #[test]
    fn an_agent_with_no_models_runs_its_own() {
        let none = AgentChatOptions { models: Vec::new(), ..options(None, &STRICTEST_FIRST) };
        let resolved = resolve_selection(&chat(Some("opus"), Some("high"), AccessMode::Auto), AGENT, Some(&none));
        assert_eq!(resolved.selection, selection(None, None, AccessMode::Auto));
        assert_eq!(resolved.model, None);
    }

    #[test]
    fn another_agents_choices_are_not_this_ones() {
        let mut settings = chat(None, None, AccessMode::Auto);
        settings.models.insert(AgentId::Codex, "sonnet".into());
        let offered = options(None, &STRICTEST_FIRST);
        assert_eq!(resolve_selection(&settings, AGENT, Some(&offered)).selection.model.as_deref(), Some("opus"));
    }

    #[test]
    fn a_wanted_mode_is_kept_when_offered_or_when_nothing_is_listed() {
        assert_eq!(offered_access(AccessMode::Auto, &STRICTEST_FIRST), AccessMode::Auto);
        assert_eq!(offered_access(AccessMode::Full, &[]), AccessMode::Full);
    }

    #[test]
    fn a_mode_not_offered_becomes_the_loosest_one_no_looser() {
        let offered = [AccessMode::Supervised, AccessMode::AcceptEdits, AccessMode::Full];
        assert_eq!(offered_access(AccessMode::Auto, &offered), AccessMode::AcceptEdits);
        assert_eq!(offered_access(AccessMode::Full, &[AccessMode::Supervised, AccessMode::Auto]), AccessMode::Auto);
    }

    #[test]
    fn with_nothing_stricter_the_strictest_offered_is_taken() {
        assert_eq!(offered_access(AccessMode::Supervised, &[AccessMode::Auto, AccessMode::Full]), AccessMode::Auto);
        assert_eq!(offered_access(AccessMode::AcceptEdits, &[AccessMode::Full]), AccessMode::Full);
    }

    #[test]
    fn the_resolved_access_is_one_the_agent_honors() {
        let offered = options(None, &[AccessMode::Supervised, AccessMode::AcceptEdits]);
        assert_eq!(resolve_selection(&chat(None, None, AccessMode::Full), AGENT, Some(&offered)).selection.access, AccessMode::AcceptEdits);
    }
}
