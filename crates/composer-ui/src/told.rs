//! What a composer was told by its host, kept for its handlers, and what follows from it right now.

use std::rc::Rc;

use kosmos_app::Kosmos;
use kosmos_app::stores::drafts::DraftAttachment;
use kosmos_contracts::{AgentId, FollowUp, SlashCommand, TurnSelection, is_slash_command};

use crate::primary_action::{ActionConditions, ComposerSituation, PrimaryAction, follow_up_for, is_enabled, primary_action};
use crate::composer_selection::resolve_selection;
use crate::view_state::{composers, draft_text, view};
use crate::{Composer, ComposerActions, ComposerAnswer, ComposerHost};

/// The host's word, owned, so a handler that runs after the frame still has it.
pub(crate) struct Told {
    pub draft_key: String,
    pub agent_id: AgentId,
    pub host: ComposerHost,
    pub actions: ComposerActions,
    pub cwd: Option<String>,
    pub running: bool,
    pub blocked: bool,
    pub stopping: bool,
    pub queue_held: bool,
    pub follow_up: Option<FollowUp>,
    pub answer: Option<ComposerAnswer>,
    pub compact_offer: Option<u64>,
    pub prompts: Vec<String>,
}

impl Told {
    pub fn by(composer: &Composer<'_>) -> Rc<Told> {
        Rc::new(Told {
            draft_key: composer.draft_key.to_owned(),
            agent_id: composer.agent_id,
            host: composer.host.clone(),
            actions: composer.actions,
            cwd: composer.cwd.map(str::to_owned),
            running: composer.running,
            blocked: composer.blocked.is_some(),
            stopping: composer.stopping,
            queue_held: composer.queue_held,
            follow_up: composer.follow_up,
            answer: composer.answer.clone(),
            compact_offer: composer.compact_offer,
            prompts: composer.prompts.clone(),
        })
    }
}

/// Where the composer stands: what would be sent, and what its button does.
pub(crate) struct Standing {
    pub text: String,
    pub attachments: Vec<DraftAttachment>,
    pub selection: TurnSelection,
    pub follow_up: FollowUp,
    pub action: PrimaryAction,
    pub compact_first: bool,
    pub enabled: bool,
}

/// None until the settings are known, as the composer shows nothing before then.
pub(crate) fn standing(state: &Kosmos, told: &Told, alternate: bool) -> Option<Standing> {
    let chat = &state.settings.settings.as_ref()?.chat;
    let selection = resolve_selection(chat, told.agent_id, state.chat_options.options.get(&told.agent_id)).selection;
    let text = draft_text(state, &told.draft_key).trim().to_owned();
    let attachments = state.drafts.get(&told.draft_key).map(|draft| draft.sent_attachments()).unwrap_or_default();
    let has_content = !text.is_empty() || !attachments.is_empty();
    // A command is a turn of its own, so it waits for the running one whatever a message would do.
    let settled = told.follow_up.or_else(|| is_slash_command(&text, &attachments).then_some(FollowUp::Queue));
    let follow_up = settled.unwrap_or_else(|| follow_up_for(chat.follow_up, alternate));
    let action = primary_action(ComposerSituation { answering: told.answer.is_some(), running: told.running, has_content, queue_held: told.queue_held, follow_up });
    let keep_history = view(state, &told.draft_key).is_some_and(|view| view.keep_history);
    let compact_first = action == PrimaryAction::Send && told.compact_offer.is_some() && !keep_history;
    let answerable = told.answer.as_ref().is_some_and(|answer| answer.allow_empty) || !text.is_empty();
    let enabled = is_enabled(action, ActionConditions { blocked: told.blocked, has_content, stopping: told.stopping, answerable });
    Some(Standing { text, attachments, selection, follow_up, action, compact_first, enabled })
}

/// Whether the key that flips a follow-up is down, as the last key or click said.
pub(crate) fn alternate_held(state: &Kosmos) -> bool {
    composers(state).is_some_and(|composers| composers.alternate)
}

/// The commands the agent offers in the thread's folder. A compaction takes the whole thread and
/// nothing else, so it isn't offered to a message with files on it.
pub(crate) fn offered_commands<'a>(state: &'a Kosmos, told: &Told) -> Vec<&'a SlashCommand> {
    let Some(cwd) = &told.cwd else { return Vec::new() };
    let attached = state.drafts.get(&told.draft_key).is_some_and(|draft| !draft.sent_attachments().is_empty());
    state.slash_commands.offered(told.agent_id, cwd).iter().filter(|command| !(attached && command.name == "compact")).collect()
}
