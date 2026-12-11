use kosmos_app::Kosmos;
use kosmos_contracts::ThreadSummary;
use kosmos_design::Design;
use kosmos_design::components::spinner::sized_spinner;
use kosmos_design::corners::FULL;
use kosmos_design::spacing::space;
use rune::{El, el};

use crate::thread_presentation::{ThreadActivity, thread_activity};

pub fn thread_summary<'a>(state: &'a Kosmos, thread_id: &str) -> Option<&'a ThreadSummary> {
    state.threads.snapshot.threads.iter().find(|thread| thread.id == thread_id)
}

/// What the thread is doing, from its open conversation or else the index.
pub fn activity_of(state: &Kosmos, thread_id: &str) -> Option<ThreadActivity> {
    thread_activity(thread_summary(state, thread_id), state.chats.chats.get(thread_id).map(|chat| &chat.state))
}

/// A dot while the agent waits on the user, a spinner while it works.
pub fn activity_mark(activity: ThreadActivity, design: &Design) -> El {
    match activity {
        ThreadActivity::Waiting => el().size(space(2.0), space(2.0)).radius(FULL).fill(design.theme.warning).role("img").label("Waiting for you"),
        ThreadActivity::Working => sized_spinner("Working", space(3.0), design),
    }
}
