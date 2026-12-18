//! The thread itself: everything said and done, pinned to the newest unless the user scrolls away.

use std::borrow::Cow;
use std::rc::Rc;

use kosmos_app::Kosmos;
use kosmos_app::stores::timeline_views::ScrollPosition;
use kosmos_contracts::{ChatItem, ChatRequest, ChatSnapshot, ChatStatus, NoticeEnds, QueuedMessage, UserItem};
use kosmos_design::components::{Button, ButtonSize, ButtonVariant, Disclosure};
use kosmos_design::corners::FULL;
use kosmos_design::spacing::space;
use kosmos_design::{Design, icons};
use rune::{Cx, El, GrowthSpec, ScrollPos, ScrollSpec, Transition, Tx, col, el, row};

use crate::chat_layout::{column, column_content_width, effect};
use crate::conversation_scope::Scope;
use crate::markdown::markdown_style;
use crate::copy_action::CopySource;
use crate::message_items::{MessageLook, UserMessage, assistant_message, compaction, notice, plan, user_message};
use crate::requests::approval_card;
use crate::timeline::{TimelineRow, Turn, is_thinking};
use crate::timeline_cache::timeline_index;
use crate::view_state::{thread_view_state, thread_view_state_mut};
use crate::wall_clock::now_ms;
use crate::work::work_group;
use crate::working_clock::{thinking, working, working_elsewhere};

/// The composer is pulled up over the conversation's end by this much, so the conversation
/// scrolls away behind the composer's middle, not its rounded top.
pub const COMPOSER_OVERLAP: f32 = space(11.0);
/// Room above the first turn.
const START_ROOM: f32 = space(6.0);
/// Room under the last turn: the composer's overlap and the space above it.
const END_ROOM: f32 = space(21.0);
const TURN_GAP: f32 = space(6.0);
const ROW_GAP: f32 = space(3.0);
/// A turn not yet measured is taken to be this tall.
const TURN_ESTIMATE: f32 = 160.0;
/// What a new turn's height leaves of the view: the room around the conversation, so the turn
/// fills the view exactly and its prompt sits at the top, as high as the first turn's.
const ANCHOR_INSET: f32 = START_ROOM + END_ROOM;
/// The scroll-to-latest button waits this long, so a brief drift from the end doesn't flash it.
const SCROLL_BUTTON_DELAY: f32 = 0.15;
const SCROLL_BUTTON_LIFT: f32 = space(14.0);

/// The key of a thread's scrolling conversation, for whoever scrolls it from outside.
pub fn viewport_key(thread_id: &str) -> String {
    format!("{thread_id}/conversation")
}

fn turns_key(thread_id: &str) -> String {
    format!("{thread_id}/turns")
}

fn is_running(chat: &ChatSnapshot) -> bool {
    chat.state.status == ChatStatus::Running || chat.state.elsewhere
}

fn user_text(thread_id: String, item_id: String) -> CopySource {
    Rc::new(move |state: &Kosmos| {
        let items = &state.chats.chats.get(&thread_id)?.items;
        items.iter().find(|item| item.id() == item_id).and_then(|item| match item {
            ChatItem::User(user) => Some(user.text.clone()),
            ChatItem::Assistant(reply) => Some(reply.text.clone()),
            _ => None,
        })
    })
}

fn steer_text(thread_id: String, steer_id: String) -> CopySource {
    Rc::new(move |state: &Kosmos| {
        let steering = &state.chats.chats.get(&thread_id)?.state.steering;
        steering.iter().find(|steer| steer.id == steer_id).map(|steer| steer.text.clone())
    })
}

fn message_key(scope: &Scope, id: &str) -> String {
    format!("{}/{id}", scope.thread_id())
}

/// A turn's rows come and go as it runs (its clock, its thinking line), so each is keyed: the
/// rows after one that leaves keep who they are.
fn row_key(scope: &Scope, id: &str) -> String {
    format!("{}/{id}/row", scope.thread_id())
}

fn prompt(scope: &Scope, item: &UserItem) -> El {
    let copy = user_text(scope.thread_id().to_owned(), item.id.clone());
    let message = UserMessage { key: message_key(scope, &item.id), text: &item.text, attachments: &item.attachments, at: item.created_at, steer: item.steer, unread: false, copy };
    user_message(message, &scope.look).key(row_key(scope, &item.id))
}

/// A steer the agent hasn't read yet, shown where it will join the conversation.
fn unread_steer(scope: &Scope, steer: &QueuedMessage) -> El {
    let copy = steer_text(scope.thread_id().to_owned(), steer.id.clone());
    let message = UserMessage { key: message_key(scope, &steer.id), text: &steer.text, attachments: &steer.attachments, at: 0.0, steer: true, unread: true, copy };
    user_message(message, &scope.look).key(row_key(scope, &steer.id))
}

fn timeline_row(scope: &Scope, row: &TimelineRow) -> El {
    let shown = match row {
        TimelineRow::Assistant { item, last_word } => {
            let copy = user_text(scope.thread_id().to_owned(), item.id.clone());
            let style = markdown_style(scope.design, scope.theme().foreground);
            assistant_message(message_key(scope, &item.id), item, *last_word, style, copy, &scope.look)
        }
        TimelineRow::Work { entries, live } => work_group(scope, &row.id(), entries, *live),
        TimelineRow::Plan(item) => plan(item, scope.design),
        TimelineRow::Notice(item) => notice(item, scope.design),
        TimelineRow::Compaction(item) => compaction(item, scope.design),
    };
    match row {
        // Its fold is keyed already, and the key is what opens and closes it.
        TimelineRow::Work { .. } => shown,
        _ => shown.key(row_key(scope, &row.id())),
    }
}

/// The fold's own line already says the turn was stopped.
fn is_stop_notice(row: &TimelineRow) -> bool {
    matches!(row, TimelineRow::Notice(notice) if notice.ends == Some(NoticeEnds::Interrupted))
}

fn set_fold_open(thread_id: String, fold_id: String, open: bool) -> impl Fn(&mut Kosmos, &mut Tx) {
    move |state, tx| {
        tx.keep_on_screen(format!("{thread_id}/{fold_id}-trigger"));
        state.timeline_views.set_open(&thread_id, &fold_id, open);
    }
}

/// The turn's rows as they show, and the line that folds them when it has one.
fn folded_rows<'t, 'a>(scope: &Scope, turn: &'t Turn<'a>) -> (Option<El>, &'t [TimelineRow<'a>]) {
    let Some(fold) = &turn.fold else { return (None, &turn.rows) };
    let fold_id = format!("{}:fold", turn.id);
    let open = scope.state.timeline_views.is_open(scope.thread_id(), &fold_id, fold.default_open);
    let toggle = set_fold_open(scope.thread_id().to_owned(), fold_id.clone(), !open);
    let line = Disclosure::new(format!("{}/{fold_id}", scope.thread_id()), open).label(fold.label.as_str()).on_toggle_tx(toggle).build(scope.design);
    (Some(line), if open { &turn.rows } else { &fold.visible })
}

/// What ends the newest turn: the agent thinking, steers it hasn't read, and what it asks a yes for.
fn turn_tail(scope: &Scope, turn: &Turn) -> Vec<El> {
    let state = &scope.chat.state;
    let pondering = is_thinking(turn, !state.requests.is_empty()).then(|| thinking(scope.theme()).key(row_key(scope, "thinking")));
    let steers = state.steering.iter().map(|steer| unread_steer(scope, steer));
    let approvals = state.requests.iter().filter_map(|request| match request {
        ChatRequest::Approval(approval) => Some(approval_card(scope.thread_id(), approval, scope.design).key(row_key(scope, &approval.id))),
        ChatRequest::Question(_) => None,
    });
    pondering.into_iter().chain(steers).chain(approvals).collect()
}

fn turn_head(scope: &Scope, turn: &Turn) -> Vec<El> {
    let state = &scope.chat.state;
    let clock = state.turn_started_at.filter(|_| turn.active && !turn.compaction).map(|since| working(scope.thread_id(), since, scope.look.now, scope.theme()).key(row_key(scope, "clock")));
    let elsewhere = (turn.active && state.elsewhere).then(|| working_elsewhere(scope.theme()).key(row_key(scope, "elsewhere")));
    clock.into_iter().chain(elsewhere).collect()
}

struct TurnPlace {
    newest: bool,
    /// The least height the turn takes, when it is the one that began while the thread was followed.
    anchored: Option<f32>,
}

fn turn_section(scope: &Scope, turn: &Turn, place: TurnPlace) -> El {
    let (fold, rows) = folded_rows(scope, turn);
    let shown = rows.iter().filter(|row| turn.fold.is_none() || !is_stop_notice(row)).map(|row| timeline_row(scope, row));
    let tail = if place.newest { turn_tail(scope, turn) } else { Vec::new() };
    let section = col().w_full().gap(ROW_GAP).pb(if place.newest { 0.0 } else { TURN_GAP }).min_h(place.anchored.unwrap_or(0.0));
    section.children(turn.prompt.map(|item| prompt(scope, item))).children(turn_head(scope, turn)).children(fold).children(shown).children(tail)
}

/// What a turn's row is built from, long after the view that asked for it.
#[derive(Clone)]
struct RowContext {
    thread_id: String,
    system_dark: bool,
    /// The scrolling view's size, which a new turn's height and a message's width come from.
    view: [f32; 2],
}

fn turn_row(state: &Kosmos, context: &RowContext, turn_index: usize) -> El {
    let Some(chat) = state.chats.chats.get(&context.thread_id) else { return el() };
    let design = Design::current(state.appearance(), context.system_dark);
    let index = timeline_index(chat);
    let turn = index.turn(&chat.items, turn_index, is_running(chat));
    let look = MessageLook::of(state, &design, now_ms(), column_content_width(context.view[0])).in_thread(state, &chat.thread_id);
    let scope = Scope { state, design: &design, chat, index: &index, look };
    let anchored = thread_view_state(state, &context.thread_id).and_then(|view| view.anchored_turn.as_deref()) == Some(turn.id);
    let place = TurnPlace { newest: turn_index + 1 == index.turn_count(), anchored: anchored.then_some(context.view[1] - ANCHOR_INSET) };
    turn_section(&scope, &turn, place)
}

fn turn_key<'a>(state: &'a Kosmos, thread_id: &str, turn_index: usize) -> Cow<'a, str> {
    let id = state.chats.chats.get(thread_id).map(|chat| timeline_index(chat).turn_id(&chat.items, turn_index));
    Cow::Borrowed(id.unwrap_or_default())
}

fn turns(chat: &ChatSnapshot, context: RowContext) -> El {
    let thread_id = context.thread_id.clone();
    let count = timeline_index(chat).turn_count();
    let rows = col().key(turns_key(&chat.thread_id)).w_full().growth(GrowthSpec::default()).virtual_rows(
        count,
        TURN_ESTIMATE,
        move |state: &Kosmos, index| turn_key(state, &thread_id, index),
        move |state: &Kosmos, index| turn_row(state, &context, index),
    );
    // Turns only change when the conversation does, so a long thread isn't asked for every turn's key each frame.
    rows.virtual_rows_version((chat.revision, chat.items.len(), chat.items.first().map(ChatItem::id), chat.items.last().map(ChatItem::id)))
}

/// The newest turn that has something to grow into; a compaction is one line, so the turn before it keeps the view.
fn newest_turn_id(chat: &ChatSnapshot) -> Option<String> {
    let index = timeline_index(chat);
    let running = is_running(chat);
    (0..index.turn_count()).rev().map(|turn| index.turn(&chat.items, turn, running)).find(|turn| !turn.compaction).map(|turn| turn.id.to_owned())
}

/// A turn that begins while the thread is open and followed is given the height of the view.
fn turn_began(thread_id: String, newest: Option<String>) -> impl Fn(&mut Kosmos, &mut Tx) {
    move |state, _| {
        let view = thread_view_state_mut(state, &thread_id);
        let seen = view.newest_turn.replace(newest.clone());
        if seen.is_some_and(|seen| seen != newest) && view.at_end {
            view.anchored_turn = newest.clone();
        }
    }
}

/// Whoever asked for the end to be followed again gets it, once per asking.
fn follow_asked(thread_id: String, requests: u64) -> impl Fn(&mut Kosmos, &mut Tx) {
    move |state, tx| {
        let view = thread_view_state_mut(state, &thread_id);
        if view.answered_follows.replace(requests).is_some_and(|answered| answered != requests) {
            tx.scroll_to_bottom(viewport_key(&thread_id));
        }
    }
}

/// Remembers where the thread was left the last time it showed, and puts it back there.
fn conversation_shown(thread_id: String) -> impl Fn(&mut Kosmos, &mut Tx) {
    move |state, tx| {
        let view = thread_view_state_mut(state, &thread_id);
        let left = view.scroll.get();
        if left[2] > 0.0 {
            let position = ScrollPosition { top: left[0], at_end: view.at_end };
            state.timeline_views.save_scroll(&thread_id, position);
        }
        let saved = state.timeline_views.views.get(&thread_id).and_then(|view| view.scroll);
        if let Some(saved) = saved.filter(|saved| !saved.at_end) {
            tx.release_stick_bottom(viewport_key(&thread_id));
            tx.scroll_to_y(viewport_key(&thread_id), saved.top);
        }
    }
}

fn at_end_changed(thread_id: String) -> impl Fn(&mut Kosmos, bool) -> bool {
    move |state, at_end| {
        let view = thread_view_state_mut(state, &thread_id);
        let top = view.scroll.get()[0];
        let changed = std::mem::replace(&mut view.at_end, at_end) != at_end;
        state.timeline_views.save_scroll(&thread_id, ScrollPosition { top, at_end });
        changed
    }
}

fn scroll_to_latest(thread_id: &str, design: &Design) -> El {
    let key = viewport_key(thread_id);
    let button = Button::icon(&icons::ARROW_DOWN, "Scroll to latest").key(format!("{thread_id}/scroll-to-latest")).variant(ButtonVariant::Secondary).size(ButtonSize::IconSm);
    let button = button.on_press(move |_: &mut Kosmos, tx: &mut Tx| tx.scroll_to_bottom(key.clone())).build(design).radius(FULL);
    row().pin(Some(0.0), None, Some(0.0), Some(SCROLL_BUTTON_LIFT)).center().child(button).transition(Transition::opacity()).enter_delay(SCROLL_BUTTON_DELAY)
}

fn effects(state: &Kosmos, chat: &ChatSnapshot) -> [El; 2] {
    let thread_id = &chat.thread_id;
    let newest = newest_turn_id(chat);
    let follows = state.timeline_views.views.get(thread_id).map_or(0, |view| view.follow_requests);
    [
        effect(format!("{thread_id}/turn-began/{}", newest.as_deref().unwrap_or_default())).on_mount(turn_began(thread_id.clone(), newest)),
        effect(format!("{thread_id}/follow/{follows}")).on_mount(follow_asked(thread_id.clone(), follows)),
    ]
}

pub fn conversation(state: &Kosmos, cx: &Cx<Kosmos>, design: &Design, chat: &ChatSnapshot) -> El {
    let thread_id = &chat.thread_id;
    let key = viewport_key(thread_id);
    let view = cx.layout_size(&key).unwrap_or_default();
    let context = RowContext { thread_id: thread_id.clone(), system_dark: cx.system_dark(), view };
    let content = column().pt(START_ROOM).pb(END_ROOM).child(turns(chat, context)).children(effects(state, chat));
    let scrolled = thread_view_state(state, thread_id).map(|view| view.scroll.clone());
    let follows = move |at: ScrollPos| {
        if let Some(scroll) = &scrolled {
            scroll.set([at.offset[1], at.max[1], at.viewport[1], 0.0]);
        }
    };
    let viewport = col().key(key).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::stick_bottom()).on_mount(conversation_shown(thread_id.clone())).on_at_bottom_if(at_end_changed(thread_id.clone())).on_scroll_offset(follows).child(content);
    let away = thread_view_state(state, thread_id).is_some_and(|view| !view.at_end);
    col().w_full().grow(1.0).min_h(0.0).child(viewport).children(away.then(|| scroll_to_latest(thread_id, design)))
}
