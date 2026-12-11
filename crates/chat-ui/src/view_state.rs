//! What the chat views keep between frames that isn't the server's to know: how each thread is
//! being looked at, and the small things in flight.

use std::collections::{HashMap, HashSet};

use kosmos_app::Kosmos;
use rune::Live;

use crate::question_flow::QuestionFlow;

/// How one thread is being looked at while its view is up.
pub struct ThreadViewState {
    /// The turn a stop was asked of, by when it began; it stops being "stopping" once another runs.
    pub stopping: Option<Option<f64>>,
    pub show_all_queued: bool,
    /// The turn that began while the thread was open and followed, which gets the height of the view.
    pub anchored_turn: Option<String>,
    /// The newest turn seen since the view came up; None until it has looked.
    pub newest_turn: Option<Option<String>>,
    pub at_end: bool,
    /// The follow requests answered so far; None until the view has looked.
    pub answered_follows: Option<u64>,
    pub flow: QuestionFlow,
    /// Where the conversation is scrolled to: `[top, furthest, view height, 0]`, written as it scrolls.
    pub scroll: Live<[f32; 4]>,
}

impl Default for ThreadViewState {
    fn default() -> Self {
        ThreadViewState {
            stopping: None,
            show_all_queued: false,
            anchored_turn: None,
            newest_turn: None,
            at_end: true,
            answered_follows: None,
            flow: QuestionFlow::default(),
            scroll: Live::new([0.0; 4]),
        }
    }
}

/// A single choice waiting its moment before it answers its question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advancing {
    pub thread_id: String,
    pub request_id: String,
    pub index: usize,
}

#[derive(Default)]
pub struct ChatViews {
    threads: HashMap<String, ThreadViewState>,
    /// The question each new-thread tab asks, picked once so it doesn't change under the user.
    pub greetings: HashMap<String, &'static str>,
    /// Long messages shown whole, by message key.
    pub expanded_messages: HashSet<String>,
    /// The message whose copy button was just pressed.
    pub copied: Option<String>,
    pub advancing: Option<Advancing>,
}

impl ChatViews {
    pub fn thread(&self, thread_id: &str) -> Option<&ThreadViewState> {
        self.threads.get(thread_id)
    }

    pub fn thread_mut(&mut self, thread_id: &str) -> &mut ThreadViewState {
        self.threads.entry(thread_id.to_owned()).or_default()
    }
}

pub fn chat_views(state: &Kosmos) -> Option<&ChatViews> {
    state.features.get::<ChatViews>()
}

pub fn thread_view_state<'a>(state: &'a Kosmos, thread_id: &str) -> Option<&'a ThreadViewState> {
    chat_views(state)?.thread(thread_id)
}

pub fn thread_view_state_mut<'a>(state: &'a mut Kosmos, thread_id: &str) -> &'a mut ThreadViewState {
    state.features.get_mut::<ChatViews>().thread_mut(thread_id)
}
