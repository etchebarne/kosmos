//! A conversation's turns, cut once per change to it: rows are built one at a time, long after
//! the view that asked for them, and each needs to know where its turn is.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use kosmos_contracts::{ChatItem, ChatSnapshot};

use crate::timeline::TimelineIndex;

/// What tells one state of a conversation's items from another. Every change replaces the items
/// and raises the revision; the ends guard a thread read again from a server that counts anew.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    revision: u64,
    items: (usize, usize),
    ends: Option<(String, String)>,
}

impl Stamp {
    fn of(chat: &ChatSnapshot) -> Stamp {
        let ends = chat.items.first().zip(chat.items.last()).map(|(first, last)| (first.id().to_owned(), last.id().to_owned()));
        Stamp { revision: chat.revision, items: (chat.items.as_ptr() as usize, chat.items.len()), ends }
    }
}

thread_local! {
    static INDEXES: RefCell<HashMap<String, (Stamp, Rc<TimelineIndex>)>> = RefCell::new(HashMap::new());
}

fn cut(items: &[ChatItem]) -> Rc<TimelineIndex> {
    Rc::new(TimelineIndex::of(items))
}

pub fn timeline_index(chat: &ChatSnapshot) -> Rc<TimelineIndex> {
    let stamp = Stamp::of(chat);
    INDEXES.with_borrow_mut(|indexes| match indexes.get(&chat.thread_id) {
        Some((seen, index)) if *seen == stamp => Rc::clone(index),
        _ => {
            let index = cut(&chat.items);
            indexes.insert(chat.thread_id.clone(), (stamp, Rc::clone(&index)));
            index
        }
    })
}
