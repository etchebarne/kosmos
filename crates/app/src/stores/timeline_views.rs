use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollPosition {
    pub top: f32,
    pub at_end: bool,
}

#[derive(Debug, Default, Clone)]
pub struct ThreadView {
    /// Folds and groups the user opened or closed, by row id; anything absent keeps its default.
    pub open: HashMap<String, bool>,
    /// Raised to ask the conversation to follow its end again.
    pub follow_requests: u64,
    /// Where the thread was scrolled to when it was last left.
    pub scroll: Option<ScrollPosition>,
}

/// How each thread was left, so coming back to it finds it the same.
#[derive(Debug, Default)]
pub struct TimelineViewsStore {
    pub views: HashMap<String, ThreadView>,
}

impl TimelineViewsStore {
    pub fn is_open(&self, thread_id: &str, row_id: &str, default_open: bool) -> bool {
        self.views.get(thread_id).and_then(|view| view.open.get(row_id)).copied().unwrap_or(default_open)
    }

    pub fn set_open(&mut self, thread_id: &str, row_id: &str, open: bool) {
        self.view_mut(thread_id).open.insert(row_id.to_owned(), open);
    }

    pub fn follow(&mut self, thread_id: &str) {
        self.view_mut(thread_id).follow_requests += 1;
    }

    pub fn save_scroll(&mut self, thread_id: &str, position: ScrollPosition) {
        self.view_mut(thread_id).scroll = Some(position);
    }

    fn view_mut(&mut self, thread_id: &str) -> &mut ThreadView {
        self.views.entry(thread_id.to_owned()).or_default()
    }
}
