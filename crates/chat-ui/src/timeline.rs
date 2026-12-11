//! A conversation's items cut into what it shows: turns, the work inside them, and what a
//! finished turn folds away. Every rule of how a conversation reads is a pure function here.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use kosmos_contracts::{AssistantItem, ChatItem, CompactionItem, CompactionTrigger, NoticeEnds, NoticeItem, PlanItem, ReasoningItem, ToolItem, UserItem};

use crate::chat_presentation::format_duration;

/// Something the agent did on the way to its answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WorkEntry<'a> {
    Reasoning(&'a ReasoningItem),
    Tool(&'a ToolItem),
}

impl<'a> WorkEntry<'a> {
    pub fn id(&self) -> &'a str {
        match self {
            WorkEntry::Reasoning(item) => &item.id,
            WorkEntry::Tool(item) => &item.id,
        }
    }

    pub fn tool(&self) -> Option<&'a ToolItem> {
        match self {
            WorkEntry::Tool(item) => Some(item),
            WorkEntry::Reasoning(_) => None,
        }
    }

    fn of(item: &'a ChatItem) -> Option<WorkEntry<'a>> {
        match item {
            ChatItem::Reasoning(item) => Some(WorkEntry::Reasoning(item)),
            ChatItem::Tool(item) => Some(WorkEntry::Tool(item)),
            _ => None,
        }
    }

    /// Thinking with nothing in it is only noise.
    fn is_shown(&self) -> bool {
        match self {
            WorkEntry::Tool(_) => true,
            WorkEntry::Reasoning(item) => item.streaming || !item.text.trim().is_empty(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TimelineRow<'a> {
    /// `last_word` marks the turn's last word, which gets the copy and time line.
    Assistant { item: &'a AssistantItem, last_word: bool },
    /// `live` marks the running turn's newest work, shown as the one thing happening now.
    Work { entries: Vec<WorkEntry<'a>>, live: bool },
    Plan(&'a PlanItem),
    Notice(&'a NoticeItem),
    Compaction(&'a CompactionItem),
}

impl TimelineRow<'_> {
    pub fn id(&self) -> Cow<'_, str> {
        match self {
            TimelineRow::Assistant { item, .. } => Cow::Borrowed(&item.id),
            TimelineRow::Work { entries, .. } => Cow::Owned(format!("{}:work", entries[0].id())),
            TimelineRow::Plan(item) => Cow::Borrowed(&item.id),
            TimelineRow::Notice(item) => Cow::Borrowed(&item.id),
            TimelineRow::Compaction(item) => Cow::Borrowed(&item.id),
        }
    }

    fn stays_when_folded(&self, answer: Option<&AssistantItem>) -> bool {
        match self {
            TimelineRow::Assistant { item, .. } => answer.is_some_and(|answer| std::ptr::eq(answer, *item)),
            TimelineRow::Compaction(_) => true,
            TimelineRow::Notice(notice) => notice.ends.is_none(),
            _ => false,
        }
    }
}

/// A finished turn's work, tucked behind one line under its prompt.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnFold<'a> {
    pub label: String,
    /// What stays in view while the rest is folded.
    pub visible: Vec<TimelineRow<'a>>,
    pub default_open: bool,
}

/// One prompt and everything that came of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Turn<'a> {
    pub id: &'a str,
    /// None for what an agent's history holds before the first prompt.
    pub prompt: Option<&'a UserItem>,
    pub rows: Vec<TimelineRow<'a>>,
    pub fold: Option<TurnFold<'a>>,
    /// The turn still running.
    pub active: bool,
    /// A compaction that was asked for, which is the whole turn: its own line says all there is to say.
    pub compaction: bool,
}

pub struct Timeline<'a> {
    pub turns: Vec<Turn<'a>>,
    /// Each subagent's own calls, by the id of the call that ran it.
    pub children: HashMap<&'a str, Vec<&'a ToolItem>>,
}

/// Where each turn's items are, by index, so a long conversation is cut once and each turn is
/// read from it only when it shows.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct TimelineIndex {
    sections: Vec<Section>,
    children: HashMap<String, Vec<usize>>,
}

#[derive(Debug, Clone, PartialEq)]
struct Section {
    prompt: Option<usize>,
    entries: Vec<usize>,
}

impl TimelineIndex {
    pub fn of(items: &[ChatItem]) -> TimelineIndex {
        let children = subagent_calls(items);
        let nested: HashSet<usize> = children.values().flatten().copied().collect();
        TimelineIndex { sections: turn_sections(items, &nested), children }
    }

    pub fn turn_count(&self) -> usize {
        self.sections.len()
    }

    pub fn turn_id<'a>(&self, items: &'a [ChatItem], index: usize) -> &'a str {
        let section = &self.sections[index];
        items[section.prompt.unwrap_or_else(|| section.entries[0])].id()
    }

    /// The turn at `index`; `running` says whether the conversation's newest turn still is.
    pub fn turn<'a>(&self, items: &'a [ChatItem], index: usize, running: bool) -> Turn<'a> {
        let section = &self.sections[index];
        let next = self.sections.get(index + 1).and_then(|next| user_at(items, next.prompt));
        let entries: Vec<&ChatItem> = section.entries.iter().map(|&entry| &items[entry]).collect();
        turn(user_at(items, section.prompt), &entries, next, running && index + 1 == self.sections.len())
    }

    /// The calls a subagent made, by the id of the call that ran it.
    pub fn calls<'a>(&self, items: &'a [ChatItem], parent_id: &str) -> Vec<&'a ToolItem> {
        let calls = self.children.get(parent_id).map(Vec::as_slice).unwrap_or_default();
        calls.iter().filter_map(|&call| WorkEntry::of(&items[call])?.tool()).collect()
    }
}

fn user_at(items: &[ChatItem], index: Option<usize>) -> Option<&UserItem> {
    match &items[index?] {
        ChatItem::User(user) => Some(user),
        _ => None,
    }
}

pub fn build_timeline(items: &[ChatItem], running: bool) -> Timeline<'_> {
    let index = TimelineIndex::of(items);
    let turns = (0..index.turn_count()).map(|turn| index.turn(items, turn, running)).collect();
    let children = index.children.keys().filter_map(|parent| Some((items.iter().find(|item| item.id() == parent)?.id(), index.calls(items, parent)))).collect();
    Timeline { turns, children }
}

fn subagent_calls(items: &[ChatItem]) -> HashMap<String, Vec<usize>> {
    let ids: HashSet<&str> = items.iter().map(ChatItem::id).collect();
    let mut children: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, item) in items.iter().enumerate() {
        let ChatItem::Tool(ToolItem { parent_id: Some(parent), .. }) = item else { continue };
        if ids.contains(parent.as_str()) {
            children.entry(parent.clone()).or_default().push(index);
        }
    }
    children
}

fn turn_sections(items: &[ChatItem], nested: &HashSet<usize>) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for (index, item) in items.iter().enumerate().filter(|(index, _)| !nested.contains(index)) {
        match (item, sections.last_mut()) {
            (ChatItem::User(_), _) => sections.push(Section { prompt: Some(index), entries: Vec::new() }),
            (_, Some(section)) if !is_asked_compaction(Some(item)) => section.entries.push(index),
            _ => sections.push(Section { prompt: None, entries: vec![index] }),
        }
    }
    sections
}

/// One the agent didn't begin by itself in the middle of other work, so it is a turn of its own with no prompt.
fn is_asked_compaction(item: Option<&ChatItem>) -> bool {
    matches!(item, Some(ChatItem::Compaction(compaction)) if compaction.trigger != CompactionTrigger::Agent)
}

/// `next` is the prompt that follows this one's work, if a prompt does; `active` is the newest turn still running.
fn turn<'a>(prompt: Option<&'a UserItem>, entries: &[&'a ChatItem], next: Option<&'a UserItem>, active: bool) -> Turn<'a> {
    let rows = turn_rows(entries, active);
    let id = prompt.map_or_else(|| entries[0].id(), |prompt| prompt.id.as_str());
    let fold = if active { None } else { turn_fold(prompt, entries, &rows, next) };
    Turn { id, prompt, fold, active, compaction: prompt.is_none() && is_asked_compaction(entries.first().copied()), rows }
}

fn last_assistant<'a>(entries: &[&'a ChatItem]) -> Option<&'a AssistantItem> {
    entries.iter().rev().find_map(|entry| match entry {
        ChatItem::Assistant(item) => Some(item),
        _ => None,
    })
}

fn turn_rows<'a>(entries: &[&'a ChatItem], active: bool) -> Vec<TimelineRow<'a>> {
    let last_word = if active { None } else { last_assistant(entries) };
    let mut rows = Vec::new();
    let mut group: Vec<WorkEntry<'a>> = Vec::new();
    for entry in entries {
        if let Some(work) = WorkEntry::of(entry) {
            group.extend(Some(work).filter(WorkEntry::is_shown));
            continue;
        }
        close_group(&mut rows, &mut group, false);
        rows.extend(plain_row(entry, last_word));
    }
    close_group(&mut rows, &mut group, active);
    rows
}

fn close_group<'a>(rows: &mut Vec<TimelineRow<'a>>, group: &mut Vec<WorkEntry<'a>>, live: bool) {
    if !group.is_empty() {
        rows.push(TimelineRow::Work { entries: std::mem::take(group), live });
    }
}

fn plain_row<'a>(entry: &'a ChatItem, last_word: Option<&AssistantItem>) -> Option<TimelineRow<'a>> {
    match entry {
        ChatItem::Assistant(item) => Some(TimelineRow::Assistant { item, last_word: last_word.is_some_and(|last| std::ptr::eq(last, item)) }),
        ChatItem::Plan(item) => Some(TimelineRow::Plan(item)),
        ChatItem::Notice(item) => Some(TimelineRow::Notice(item)),
        ChatItem::Compaction(item) => Some(TimelineRow::Compaction(item)),
        ChatItem::User(_) | ChatItem::Reasoning(_) | ChatItem::Tool(_) => None,
    }
}

fn notices<'a>(entries: &[&'a ChatItem]) -> impl Iterator<Item = &'a NoticeItem> {
    entries.iter().filter_map(|entry| match entry {
        ChatItem::Notice(notice) => Some(notice),
        _ => None,
    })
}

fn turn_fold<'a>(prompt: Option<&UserItem>, entries: &[&'a ChatItem], rows: &[TimelineRow<'a>], next: Option<&UserItem>) -> Option<TurnFold<'a>> {
    // A failed turn stays open: what went wrong is the thing to read.
    if notices(entries).any(|notice| notice.ends == Some(NoticeEnds::Failed)) {
        return None;
    }
    let stopped = notices(entries).find(|notice| notice.ends == Some(NoticeEnds::Interrupted));
    let answer = last_assistant(entries);
    let visible: Vec<TimelineRow<'a>> = rows.iter().filter(|row| row.stays_when_folded(answer)).cloned().collect();
    if visible.len() == rows.len() - usize::from(stopped.is_some()) {
        return None;
    }
    // Work a steer landed in went on until the steer was read, whatever its last item says.
    let end = match next.filter(|next| next.steer) {
        Some(steer) => Some(steer.created_at),
        None => stopped.map(|notice| notice.created_at).or(answer.map(|answer| answer.created_at)).or(entries.last().map(|entry| created_at(entry))),
    };
    let label = fold_label(stopped.is_some(), elapsed_between(prompt.map(|prompt| prompt.created_at), end));
    Some(TurnFold { label, visible, default_open: stopped.is_some() && next.is_none() })
}

fn created_at(item: &ChatItem) -> f64 {
    match item {
        ChatItem::User(item) => item.created_at,
        ChatItem::Assistant(item) => item.created_at,
        ChatItem::Reasoning(item) => item.created_at,
        ChatItem::Tool(item) => item.created_at,
        ChatItem::Plan(item) => item.created_at,
        ChatItem::Notice(item) => item.created_at,
        ChatItem::Compaction(item) => item.created_at,
    }
}

fn elapsed_between(from: Option<f64>, to: Option<f64>) -> Option<f64> {
    let (from, to) = (from?, to?);
    (from != 0.0 && to >= from).then_some(to - from)
}

fn fold_label(stopped: bool, elapsed: Option<f64>) -> String {
    match (stopped, elapsed) {
        (true, None) => "You stopped this response".to_owned(),
        (true, Some(elapsed)) => format!("You stopped after {}", format_duration(elapsed)),
        (false, None) => "Worked".to_owned(),
        (false, Some(elapsed)) => format!("Worked for {}", format_duration(elapsed)),
    }
}

/// Nothing is being written or run right now, so the agent must be thinking.
pub fn is_thinking(turn: &Turn, awaiting_user: bool) -> bool {
    if !turn.active || turn.compaction || awaiting_user {
        return false;
    }
    match turn.rows.last() {
        None => true,
        Some(TimelineRow::Assistant { item, .. }) => !item.streaming,
        Some(newest) => !matches!(newest, TimelineRow::Work { .. }),
    }
}

/// The user's own messages, oldest first, for stepping back through them; repeats in a row count once.
pub fn prompt_history(items: &[ChatItem]) -> Vec<String> {
    let mut prompts: Vec<String> = items.iter().filter_map(|item| match item { ChatItem::User(user) => Some(user), _ => None }).filter(|user| !user.text.is_empty()).map(|user| user.text.clone()).collect();
    prompts.dedup();
    prompts
}
