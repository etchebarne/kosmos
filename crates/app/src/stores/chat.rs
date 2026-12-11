use std::collections::{HashMap, HashSet};

use kosmos_contracts::{
    AgentId, ChatChanged, ChatInterruptMethod, ChatOpenMethod, ChatQueuedMessageParams, ChatRespondMethod, ChatRespondParams, ChatResponse,
    ChatResumeMethod, ChatSendMethod, ChatSendNowMethod, ChatSendParams, ChatSnapshot, ChatStartMethod, ChatStartParams, ChatThreadParams,
    ChatUnqueueMethod, FollowUp, Message, apply_chat_change,
};
use kosmos_rpc::CallError;
use rune::Tx;

use crate::{Kosmos, call_error_message};

/// The first message of a thread that doesn't exist yet.
#[derive(Debug, Clone, PartialEq)]
pub struct NewThread {
    pub message: Message,
    pub agent_id: AgentId,
    pub cwd: String,
}

#[derive(Debug, Default)]
pub struct ChatStore {
    /// Conversations opened in this window, by thread id.
    pub chats: HashMap<String, ChatSnapshot>,
    /// Why a thread couldn't be opened or a message couldn't be sent, by thread id.
    pub errors: HashMap<String, String>,
    /// The first message of each thread whose session is still starting, by the key of the draft it came from.
    pub starting: HashMap<String, NewThread>,
    /// Why a thread couldn't start, by the key of its draft.
    pub start_errors: HashMap<String, String>,
    /// Threads asked for and not yet answered.
    opening: HashSet<String>,
    /// Changes that arrived before their thread's snapshot did; applied once it lands.
    early: HashMap<String, Vec<ChatChanged>>,
}

impl ChatStore {
    fn adopt(&mut self, snapshot: ChatSnapshot) {
        self.opening.remove(&snapshot.thread_id);
        let waiting = self.early.remove(&snapshot.thread_id).unwrap_or_default();
        let caught_up = waiting.iter().fold(snapshot, |chat, changed| apply_chat_change(&chat, changed));
        self.chats.insert(caught_up.thread_id.clone(), caught_up);
    }

    fn receive(&mut self, changed: ChatChanged) {
        if let Some(chat) = self.chats.get_mut(&changed.thread_id) {
            *chat = apply_chat_change(chat, &changed);
        } else if self.opening.contains(&changed.thread_id) {
            self.early.entry(changed.thread_id.clone()).or_default().push(changed);
        }
    }
}

pub(crate) fn receive(state: &mut Kosmos, changed: ChatChanged) {
    state.chats.receive(changed);
}

/// Reads the thread's conversation, once; a thread already open stays as it is.
pub fn open(state: &mut Kosmos, thread_id: &str) {
    if state.chats.chats.contains_key(thread_id) || state.chats.opening.contains(thread_id) {
        return;
    }
    read(state, thread_id.to_owned());
}

fn read(state: &mut Kosmos, thread_id: String) {
    state.chats.opening.insert(thread_id.clone());
    let asked = thread_id.clone();
    state.server.call::<ChatOpenMethod>(ChatThreadParams { thread_id }, move |state, _, answer| opened(state, asked, answer));
}

fn opened(state: &mut Kosmos, thread_id: String, answer: Result<ChatSnapshot, CallError>) {
    match answer {
        Ok(snapshot) => state.chats.adopt(snapshot),
        Err(error) => {
            state.chats.opening.remove(&thread_id);
            state.chats.early.remove(&thread_id);
            state.chats.errors.insert(thread_id, call_error_message(&error));
        }
    }
}

/// Every open conversation, read again: what changed while the server was out of reach was never heard.
pub(crate) fn reopen(state: &mut Kosmos) {
    let open: Vec<String> = state.chats.chats.keys().cloned().collect();
    open.into_iter().for_each(|thread_id| read(state, thread_id));
}

/// Starts a thread with its first message. `then` hears the new thread's id, or None when it
/// couldn't start; `key` names the draft it came from.
pub fn start(state: &mut Kosmos, key: &str, thread: NewThread, then: impl FnOnce(&mut Kosmos, &mut Tx, Option<String>) + Send + 'static) {
    state.chats.start_errors.remove(key);
    state.chats.starting.insert(key.to_owned(), thread.clone());
    let key = key.to_owned();
    let NewThread { message, agent_id, cwd } = thread;
    state.server.call::<ChatStartMethod>(ChatStartParams { message, agent_id, cwd }, move |state, tx, answer| match answer {
        Ok(started) => open_started(state, key, started.thread_id, then),
        Err(error) => {
            state.chats.starting.remove(&key);
            state.chats.start_errors.insert(key, call_error_message(&error));
            then(state, tx, None);
        }
    });
}

/// The new thread shows once its conversation is here, so the tab never turns to an empty one.
fn open_started(state: &mut Kosmos, key: String, thread_id: String, then: impl FnOnce(&mut Kosmos, &mut Tx, Option<String>) + Send + 'static) {
    state.chats.opening.insert(thread_id.clone());
    let asked = thread_id.clone();
    state.server.call::<ChatOpenMethod>(ChatThreadParams { thread_id }, move |state, tx, answer| {
        state.chats.starting.remove(&key);
        let started = answer.is_ok().then(|| asked.clone());
        if let Err(error) = &answer {
            state.chats.start_errors.insert(key, call_error_message(error));
        }
        opened(state, asked, answer);
        then(state, tx, started);
    });
}

/// `then` hears false when the message couldn't be sent; the reason is in `errors`. `follow_up` is
/// what it does to a running turn; `compact_first` compacts an idle thread ahead of it.
pub fn send(
    state: &mut Kosmos,
    thread_id: &str,
    message: Message,
    follow_up: FollowUp,
    compact_first: bool,
    then: impl FnOnce(&mut Kosmos, &mut Tx, bool) + Send + 'static,
) {
    state.chats.errors.remove(thread_id);
    let asked = thread_id.to_owned();
    let params = ChatSendParams { message, thread_id: thread_id.to_owned(), follow_up, compact_first };
    state.server.call::<ChatSendMethod>(params, move |state, tx, answer| {
        if let Err(error) = &answer {
            state.chats.errors.insert(asked, call_error_message(error));
        }
        then(state, tx, answer.is_ok());
    });
}

pub fn interrupt(state: &mut Kosmos, thread_id: &str) {
    state.server.tell::<ChatInterruptMethod>(ChatThreadParams { thread_id: thread_id.to_owned() });
}

/// Sends a queued message at once: into the running turn, or as a turn of its own.
pub fn send_now(state: &mut Kosmos, thread_id: &str, message_id: &str) {
    state.server.tell::<ChatSendNowMethod>(queued_message(thread_id, message_id));
}

/// Lets a held queue go on.
pub fn resume(state: &mut Kosmos, thread_id: &str) {
    state.server.tell::<ChatResumeMethod>(ChatThreadParams { thread_id: thread_id.to_owned() });
}

/// The request is gone at once; the server's own state change confirms it.
pub fn respond(state: &mut Kosmos, thread_id: &str, request_id: &str, response: ChatResponse) {
    if let Some(chat) = state.chats.chats.get_mut(thread_id) {
        chat.state.requests.retain(|request| request.id() != request_id);
    }
    let params = ChatRespondParams { thread_id: thread_id.to_owned(), request_id: request_id.to_owned(), response };
    state.server.tell::<ChatRespondMethod>(params);
}

pub fn unqueue(state: &mut Kosmos, thread_id: &str, message_id: &str) {
    if let Some(chat) = state.chats.chats.get_mut(thread_id) {
        chat.state.queued.retain(|queued| queued.id != message_id);
    }
    state.server.tell::<ChatUnqueueMethod>(queued_message(thread_id, message_id));
}

fn queued_message(thread_id: &str, message_id: &str) -> ChatQueuedMessageParams {
    ChatQueuedMessageParams { thread_id: thread_id.to_owned(), message_id: message_id.to_owned() }
}
