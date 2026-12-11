//! One thread's conversation and the composer that continues it.

use kosmos_app::stores::chat;
use kosmos_app::{Kosmos, PaneContext, Timer};
use kosmos_composer::{Composer, ComposerAnswer, ComposerHost};
use kosmos_contracts::{ChatRequest, ChatSnapshot, ChatStatus, FollowUp, IdleCompaction, QuestionRequest};
use kosmos_design::Design;
use kosmos_design::components::spinner;
use kosmos_design::spacing::space;
use rune::{Cx, El, Key, KeyEvent, Tx, col, text};
use std::time::Duration;

use crate::chat_layout::{centered, column, column_content_width, effect};
use crate::composer_actions::{THREAD_ACTIONS, answer};
use crate::conversation::{COMPOSER_OVERLAP, conversation, viewport_key};
use crate::idle_compaction::idle_compaction_offer;
use crate::queued_messages::queued_messages;
use crate::question_flow::QuestionFlow;
use crate::requests::{flow_of, pending_question, question_panel};
use crate::timeline::prompt_history;
use crate::view_state::{thread_view_state, thread_view_state_mut};
use crate::wall_clock::now_ms;

/// A page is the view less this much, so the last lines read stay in sight.
const PAGE_OVERLAP: f32 = 36.0;

fn root(thread_id: &str) -> El {
    col().key(format!("thread/{thread_id}")).w_full().grow(1.0).min_h(0.0).on_mount(thread_shown(thread_id.to_owned()))
}

/// The thread came into view: its conversation is read, and what the view kept of the last
/// time it was up starts over.
fn thread_shown(thread_id: String) -> impl Fn(&mut Kosmos, &mut Tx) {
    move |state, _| {
        chat::open(state, &thread_id);
        let view = thread_view_state_mut(state, &thread_id);
        (view.anchored_turn, view.newest_turn, view.answered_follows) = (None, None, None);
    }
}

fn opening(state: &Kosmos, cx: &Cx<Kosmos>, design: &Design, thread_id: &str) -> El {
    let theme = &design.theme;
    let waiting = match state.chats.errors.get(thread_id) {
        Some(error) => text(error.as_str()).font(theme.text.sm).color(theme.destructive_foreground).wrap().max_w(space(112.0)).role("alert"),
        None => spinner("Opening thread", design),
    };
    centered(cx, &format!("{thread_id}/opening"), waiting)
}

/// Where a page up (`-1`) or down (`1`) lands, from `[top, furthest, view height]`.
pub fn paged(scroll: [f32; 4], pages: f32) -> f32 {
    let [top, furthest, view, _] = scroll;
    (top + pages * (view - PAGE_OVERLAP)).clamp(0.0, furthest.max(0.0))
}

/// PageUp and PageDown scroll the conversation from wherever the keys are, the composer included.
fn page_conversation(thread_id: String) -> impl Fn(&mut Kosmos, &KeyEvent, &mut Tx) -> bool {
    move |state, event, tx| {
        let pages = match event.key {
            Key::PageUp => -1.0,
            Key::PageDown => 1.0,
            _ => return false,
        };
        let Some(view) = thread_view_state(state, &thread_id) else { return false };
        tx.scroll_to(viewport_key(&thread_id), 0.0, paged(view.scroll.get(), pages));
        true
    }
}

/// What a message must do to the running turn when that isn't the user's to choose: declining an
/// approval to say something else only makes sense said to the turn that asked, and a compaction
/// reads nothing until it's done.
pub fn settled_follow_up(declining: bool, compacting: bool) -> Option<FollowUp> {
    match (declining, compacting) {
        (true, _) => Some(FollowUp::Steer),
        (false, true) => Some(FollowUp::Queue),
        (false, false) => None,
    }
}

fn composer_answer(request: &QuestionRequest, flow: &QuestionFlow) -> Option<ComposerAnswer> {
    let question = flow.question(request)?;
    let placeholder = if question.options.is_empty() { "Type your answer" } else { "Type your own answer, or leave this blank to use the selected option" };
    let label = if flow.index + 1 < request.questions.len() { "Next question" } else { "Submit answer" };
    Some(ComposerAnswer { placeholder: placeholder.to_owned(), allow_empty: !flow.chosen(question).is_empty(), label: label.to_owned(), submit: answer })
}

fn has_approvals(chat: &ChatSnapshot) -> bool {
    chat.state.requests.iter().any(|request| matches!(request, ChatRequest::Approval(_)))
}

fn compact_offer(state: &Kosmos, chat: &ChatSnapshot) -> Option<u64> {
    let mode = state.settings.settings.as_ref().map_or(IdleCompaction::Off, |settings| settings.chat.idle_compaction);
    idle_compaction_offer(&chat.state, mode, now_ms())
}

fn thread_composer(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>, chat: &ChatSnapshot, pane: PaneContext, answer: Option<ComposerAnswer>) -> El {
    let running = chat.state.status == ChatStatus::Running;
    let approving = has_approvals(chat);
    let stopping = thread_view_state(state, &chat.thread_id).and_then(|view| view.stopping);
    let mut composer = Composer::new(&chat.thread_id, chat.agent, ComposerHost::Thread { thread_id: chat.thread_id.clone() }, THREAD_ACTIONS);
    composer.cwd = Some(&chat.cwd);
    composer.running = running;
    composer.usage = chat.state.usage.as_ref();
    composer.blocked = chat.state.elsewhere.then(|| "Another app is running this thread; you can send once its turn ends".to_owned());
    composer.hint = approving.then(|| "Send a message to decline and redirect the agent".to_owned());
    composer.prompts = prompt_history(&chat.items);
    composer.stopping = running && stopping == Some(chat.state.turn_started_at);
    composer.queue_held = chat.state.queue_held;
    composer.follow_up = settled_follow_up(approving, chat.state.compacting);
    composer.answer = answer;
    composer.compact_offer = compact_offer(state, chat);
    composer.pane_focused = pane.focused;
    composer.build(state, cx, design, layer)
}

/// The view is drawn again once a cache has run out, which is when compacting first is offered.
fn cache_ran_out(state: &mut Kosmos, tx: &mut Tx) {
    await_cache_expiry(state, tx);
}

/// Waits for the next open thread's cache to run out.
fn await_cache_expiry(state: &mut Kosmos, tx: &mut Tx) {
    let now = now_ms();
    let expiries = state.chats.chats.values().filter_map(|chat| chat.state.cache_expires_at).filter(|expires| *expires > now);
    if let Some(next) = expiries.min_by(f64::total_cmp) {
        state.timers.arm(Timer::IdleCompactionOffer, Duration::from_secs_f64((next - now) / 1000.0), cache_ran_out, tx);
    }
}

/// Mounted anew whenever the thread's cache gets a new end, so the wait is always for the latest.
fn cache_watch(chat: &ChatSnapshot) -> El {
    let expires = chat.state.cache_expires_at.unwrap_or_default();
    effect(format!("{}/cache/{expires}", chat.thread_id)).on_mount(await_cache_expiry)
}

/// The composer and what sits over it, pulled up over the conversation's end.
fn dock(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>, chat: &ChatSnapshot, pane: PaneContext) -> El {
    let theme = &design.theme;
    let thread_id = &chat.thread_id;
    let width = column_content_width(cx.layout_size(&viewport_key(thread_id)).map_or(0.0, |[width, _]| width));
    let error = state.chats.errors.get(thread_id).map(|error| text(error.as_str()).font(theme.text.sm).color(theme.destructive_foreground).wrap().role("alert"));
    let shows_all = thread_view_state(state, thread_id).is_some_and(|view| view.show_all_queued);
    let queued = queued_messages(thread_id, &chat.state.queued, shows_all, width, design);
    let waiting = (error.is_some() || queued.is_some()).then(|| col().w_full().gap(space(2.0)).pb(space(2.0)).fill(theme.background).children(error).children(queued));
    let question = pending_question(&chat.state.requests).map(|request| (request, flow_of(state, thread_id, request)));
    let panel = question.as_ref().and_then(|(request, flow)| question_panel(thread_id, request, flow, design));
    let answer = question.as_ref().and_then(|(request, flow)| composer_answer(request, flow));
    let composer = thread_composer(state, cx, design, layer, chat, pane, answer);
    column().mt(-COMPOSER_OVERLAP).pb(space(3.0)).children(waiting).children(panel).child(composer).child(cache_watch(chat))
}

pub fn thread_view(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>, thread_id: &str, pane: PaneContext) -> El {
    let Some(chat) = state.chats.chats.get(thread_id) else { return root(thread_id).child(opening(state, cx, design, thread_id)) };
    let paging = page_conversation(thread_id.to_owned());
    root(thread_id).on_key_preview(paging).child(conversation(state, cx, design, chat)).child(dock(state, cx, design, layer, chat, pane))
}
