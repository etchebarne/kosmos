//! What the composer asks of the thread it writes for: sending, stopping, and the queue.

use kosmos_app::Kosmos;
use kosmos_app::stores::chat::{self, NewThread};
use kosmos_app::stores::drafts::{self, Draft, draft_of, new_thread_draft};
use kosmos_app::workspace_commands::edit_workspace;
use kosmos_composer::{ComposerActions, ComposerHost};
use kosmos_contracts::{ApprovalIntent, ChatRequest, ChatResponse, FollowUp, LayoutEdit, Message, QueuedMessage};
use rune::Tx;

use crate::conversation::viewport_key;
use crate::requests::submit_answer;
use crate::view_state::thread_view_state_mut;

pub const THREAD_ACTIONS: ComposerActions = ComposerActions { send, stop, resume: Some(resume), send_queued_now: Some(send_queued_now), edit_queued: Some(edit_last_queued) };

/// A thread that hasn't started has nothing to stop, resume or queue behind.
pub const NEW_THREAD_ACTIONS: ComposerActions = ComposerActions { send, stop, resume: None, send_queued_now: None, edit_queued: None };

fn send(state: &mut Kosmos, tx: &mut Tx, host: &ComposerHost, message: Message, follow_up: FollowUp, compact_first: bool) {
    match host {
        ComposerHost::Thread { thread_id } => send_to_thread(state, tx, thread_id, message, follow_up, compact_first),
        ComposerHost::NewThread { tab_id, workspace_path } => start_thread(state, tab_id, workspace_path, message),
    }
}

/// A message sent over a pending approval answers it with a no: the agent is being told to do something else.
fn decline_all(state: &mut Kosmos, thread_id: &str) {
    let Some(chat) = state.chats.chats.get(thread_id) else { return };
    let denials: Vec<(String, String)> = chat.state.requests.iter().filter_map(|request| match request {
        ChatRequest::Approval(approval) => approval.options.iter().find(|option| option.intent == ApprovalIntent::Deny).map(|deny| (approval.id.clone(), deny.id.clone())),
        ChatRequest::Question(_) => None,
    }).collect();
    for (request_id, option_id) in denials {
        chat::respond(state, thread_id, &request_id, ChatResponse::Approval { option_id });
    }
}

fn send_to_thread(state: &mut Kosmos, tx: &mut Tx, thread_id: &str, message: Message, follow_up: FollowUp, compact_first: bool) {
    decline_all(state, thread_id);
    state.timeline_views.follow(thread_id);
    thread_view_state_mut(state, thread_id).stopping = None;
    tx.scroll_to_bottom(viewport_key(thread_id));
    let unsent = draft_of(&message.text, &message.attachments);
    let thread = thread_id.to_owned();
    // Nothing typed is lost to a message that couldn't be sent, unless something new was typed since.
    chat::send(state, thread_id, message, follow_up, compact_first, move |state, tx, sent| {
        if !sent && state.drafts.get(&thread).is_none() {
            drafts::restore(state, tx, &thread, unsent);
        }
    });
}

fn start_thread(state: &mut Kosmos, tab_id: &str, workspace_path: &str, message: Message) {
    let Some(agent_id) = state.settings.settings.as_ref().map(|settings| settings.chat.agent) else { return };
    let draft_key = new_thread_draft(tab_id);
    let typed = state.drafts.get(&draft_key).cloned();
    let (key, tab_id, path) = (draft_key.clone(), tab_id.to_owned(), workspace_path.to_owned());
    let thread = NewThread { message, agent_id, cwd: workspace_path.to_owned() };
    chat::start(state, &draft_key, thread, move |state, tx, started| match (started, typed) {
        (Some(thread_id), _) => edit_workspace(state, path, LayoutEdit::Retarget { tab_id, thread_id }),
        // Nothing typed is lost to a session that wouldn't start.
        (None, Some(typed)) => drafts::restore(state, tx, &key, typed),
        (None, None) => (),
    });
}

fn thread_of(host: &ComposerHost) -> Option<&str> {
    match host {
        ComposerHost::Thread { thread_id } => Some(thread_id),
        ComposerHost::NewThread { .. } => None,
    }
}

fn stop(state: &mut Kosmos, _tx: &mut Tx, host: &ComposerHost) {
    let Some(thread_id) = thread_of(host) else { return };
    let turn = state.chats.chats.get(thread_id).map(|chat| chat.state.turn_started_at);
    thread_view_state_mut(state, thread_id).stopping = turn;
    chat::interrupt(state, thread_id);
}

fn resume(state: &mut Kosmos, _tx: &mut Tx, host: &ComposerHost) {
    if let Some(thread_id) = thread_of(host) {
        chat::resume(state, thread_id);
    }
}

fn queued<'a>(state: &'a Kosmos, thread_id: &str) -> &'a [QueuedMessage] {
    state.chats.chats.get(thread_id).map(|chat| chat.state.queued.as_slice()).unwrap_or_default()
}

fn send_queued_now(state: &mut Kosmos, _tx: &mut Tx, host: &ComposerHost) {
    let Some(thread_id) = thread_of(host) else { return };
    if let Some(first) = queued(state, thread_id).first().map(|message| message.id.clone()) {
        chat::send_now(state, thread_id, &first);
    }
}

fn edit_last_queued(state: &mut Kosmos, tx: &mut Tx, host: &ComposerHost) {
    let Some(thread_id) = thread_of(host) else { return };
    if let Some(last) = queued(state, thread_id).last().map(|message| message.id.clone()) {
        edit_queued(state, tx, thread_id, &last);
    }
}

/// The queued message ahead of whatever is already being written.
fn ahead_of(queued: Draft, typed: Option<&Draft>) -> Draft {
    let texts = [queued.text.as_str(), typed.map_or("", |typed| typed.text.as_str())];
    let text = texts.into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join("\n\n");
    let attachments = queued.attachments.iter().chain(typed.into_iter().flat_map(|typed| &typed.attachments)).cloned().collect();
    Draft { text, attachments }
}

/// Takes a queued message back into the composer, ahead of whatever is already being written.
pub fn edit_queued(state: &mut Kosmos, tx: &mut Tx, thread_id: &str, message_id: &str) {
    let Some(message) = queued(state, thread_id).iter().find(|message| message.id == message_id).cloned() else { return };
    let draft = ahead_of(draft_of(&message.text, &message.attachments), state.drafts.get(thread_id));
    chat::unqueue(state, thread_id, message_id);
    drafts::restore(state, tx, thread_id, draft);
}

/// The composer answering the agent's question instead of sending a message.
pub fn answer(state: &mut Kosmos, _tx: &mut Tx, host: &ComposerHost, typed: String) {
    if let Some(thread_id) = thread_of(host) {
        submit_answer(state, thread_id, &typed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queued_message_taken_back_goes_ahead_of_what_is_being_written() {
        let typed = Draft { text: "and this".into(), attachments: Vec::new() };
        assert_eq!(ahead_of(draft_of("first", &[]), Some(&typed)).text, "first\n\nand this");
        assert_eq!(ahead_of(draft_of("first", &[]), None).text, "first");
        assert_eq!(ahead_of(draft_of("", &[]), Some(&typed)).text, "and this");
    }
}
