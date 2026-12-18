//! The thread view driven as a user drives it: scrolling, folding, answering, the queue.

use kosmos_app::stores::drafts::Draft;
use kosmos_app::{Kosmos, PaneContext, Timer, kosmos};
use kosmos_chat::conversation::viewport_key;
use kosmos_chat::thread_view;
use kosmos_chat::view_state::thread_view_state;
use kosmos_contracts::{
    AgentId, ApprovalIntent, ApprovalOption, ApprovalRequest, AssistantItem, ChatItem, ChatRequest, ChatSnapshot, ChatState, ChatStatus, IDLE_CHAT_STATE,
    Question, QuestionOption, QuestionRequest, QueuedMessage, ToolItem, ToolKind, ToolStatus, UserItem,
};
use kosmos_design::Design;
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, col};

const THREAD: &str = "claude:test";
const FRAME: f64 = 1.0 / 60.0;

fn view(state: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    let design = Design::current(state.appearance(), cx.system_dark());
    let mut layer = Vec::new();
    let pane = PaneContext { pane_id: "pane", focused: true };
    let shown = state.features.get::<Hidden>().is_none().then(|| thread_view(state, cx, &design, &mut layer, THREAD, pane));
    rune_kit::root(col().w_full().h_full().children(shown), layer)
}

/// Set while the thread's tab is not the one in view.
#[derive(Default)]
struct Hidden;

fn user(id: &str, at: f64) -> ChatItem {
    ChatItem::User(UserItem { id: id.into(), created_at: at, text: format!("prompt {id}"), attachments: Vec::new(), steer: false })
}

fn said(id: &str, at: f64) -> ChatItem {
    ChatItem::Assistant(AssistantItem { id: id.into(), created_at: at, text: format!("answer {id}\n\nwith a second paragraph"), streaming: false })
}

fn tool(id: &str) -> ChatItem {
    ChatItem::Tool(ToolItem { id: id.into(), created_at: 0.0, tool: ToolKind::Command, name: "Bash".into(), title: format!("run {id}"), status: ToolStatus::Completed, input: None, output: None, images: Vec::new(), diffs: Vec::new(), exit_code: None, parent_id: None })
}

fn turns(count: usize) -> Vec<ChatItem> {
    (0..count).flat_map(|turn| [user(&format!("u{turn}"), 1_000.0 * turn as f64 + 1.0), tool(&format!("t{turn}")), said(&format!("a{turn}"), 1_000.0 * turn as f64 + 500.0)]).collect()
}

fn chat(items: Vec<ChatItem>, state: ChatState) -> ChatSnapshot {
    ChatSnapshot { thread_id: THREAD.into(), agent: AgentId::Claude, cwd: "/repo".into(), revision: 1, items, state }
}

fn showing(chat: Option<ChatSnapshot>) -> Runtime<Kosmos> {
    let mut state = Kosmos::default();
    state.settings.settings = Some(kosmos_contracts::default_settings());
    state.chats.chats.extend(chat.map(|chat| (THREAD.to_owned(), chat)));
    let mut runtime = Runtime::new(state, view, (900.0, 700.0), Env::new(true, 1.0));
    settle(&mut runtime);
    runtime
}

fn settle(runtime: &mut Runtime<Kosmos>) {
    for _ in 0..90 {
        runtime.frame(FRAME);
    }
}

/// Changes the conversation as a `chat.changed` event would: a new snapshot at the next revision.
fn change(runtime: &mut Runtime<Kosmos>, change: impl FnOnce(&mut ChatSnapshot) + 'static) {
    runtime.update(move |state, _| {
        let mut next = state.chats.chats[THREAD].clone();
        next.revision += 1;
        change(&mut next);
        state.chats.chats.insert(THREAD.to_owned(), next);
    });
    settle(runtime);
}

fn scroll_top(runtime: &Runtime<Kosmos>) -> f64 {
    runtime.scroll_offset_f64(&viewport_key(THREAD)).expect("the conversation scrolls").1
}

fn at_end(runtime: &Runtime<Kosmos>) -> bool {
    thread_view_state(&runtime.state, THREAD).is_some_and(|view| view.at_end)
}

/// Whether the words are anywhere on screen, as a screen reader would find them.
fn says(runtime: &Runtime<Kosmos>, words: &str) -> bool {
    runtime.accessibility_json().to_string().contains(words)
}

fn press(runtime: &mut Runtime<Kosmos>, key: Key) {
    runtime.key(KeyEvent { key, mods: Mods::default() });
    settle(runtime);
}

/// Presses where nothing is, which takes focus out of the composer.
fn click_away(runtime: &mut Runtime<Kosmos>) {
    runtime.pointer_down(4.0, 4.0);
    runtime.pointer_up(4.0, 4.0);
    settle(runtime);
}

fn run_timers(runtime: &mut Runtime<Kosmos>) {
    runtime.update(|state, tx| {
        kosmos::poll(state, f64::MAX, tx);
    });
    settle(runtime);
}

fn requests(runtime: &Runtime<Kosmos>) -> usize {
    runtime.state.chats.chats[THREAD].state.requests.len()
}

#[test]
fn a_thread_not_read_yet_says_it_is_opening_and_one_that_failed_says_why() {
    let mut runtime = showing(None);
    assert!(says(&runtime, "Opening thread"));
    runtime.update(|state, _| drop(state.chats.errors.insert(THREAD.into(), "no such session".into())));
    settle(&mut runtime);
    assert!(says(&runtime, "no such session"));
}

#[test]
fn a_conversation_opens_at_its_end_and_builds_only_the_turns_near_it() {
    let runtime = showing(Some(chat(turns(1_500), IDLE_CHAT_STATE)));
    assert!(scroll_top(&runtime) > 10_000.0);
    assert!(at_end(&runtime));
    assert!(runtime.find(&format!("{THREAD}/a1499/text")).is_some());
    assert!(runtime.find(&format!("{THREAD}/a0/text")).is_none());
    assert!(runtime.elements().len() < 1_500, "{} elements for 1500 turns", runtime.elements().len());
}

#[test]
fn page_keys_scroll_the_conversation_from_the_composer_and_the_button_brings_the_end_back() {
    let mut runtime = showing(Some(chat(turns(40), IDLE_CHAT_STATE)));
    let end = scroll_top(&runtime);
    assert!(runtime.find(&format!("{THREAD}/scroll-to-latest")).is_none());
    runtime.click(&format!("composer-editor:{THREAD}"));
    settle(&mut runtime);
    press(&mut runtime, Key::PageUp);
    let paged = end - scroll_top(&runtime);
    let view = runtime.presented(&viewport_key(THREAD)).expect("the conversation is on screen").0[3];
    assert!(view < 700.0 && (paged - (f64::from(view) - 36.0)).abs() < 1.0, "paged {paged} of a view {view} tall");
    assert!(!at_end(&runtime));
    runtime.click(&format!("{THREAD}/scroll-to-latest"));
    settle(&mut runtime);
    assert!(at_end(&runtime));
    runtime.click(&format!("composer-editor:{THREAD}"));
    press(&mut runtime, Key::PageUp);
    press(&mut runtime, Key::PageDown);
    assert!(at_end(&runtime));
}

#[test]
fn a_fold_opens_to_the_turns_work_and_stays_as_it_was_left() {
    let mut runtime = showing(Some(chat(turns(2), IDLE_CHAT_STATE)));
    let work = format!("{THREAD}/t1-trigger");
    assert!(runtime.find(&work).is_none() && !says(&runtime, "run t1"));
    runtime.click(&format!("{THREAD}/u1:fold-trigger"));
    settle(&mut runtime);
    assert!(says(&runtime, "run t1"));
    assert!(runtime.state.timeline_views.is_open(THREAD, "u1:fold", false));
    runtime.click(&format!("{THREAD}/u1:fold-trigger"));
    settle(&mut runtime);
    assert!(!says(&runtime, "run t1"));
}

#[test]
fn a_turn_that_begins_while_the_end_is_followed_gets_the_height_of_the_view_and_one_begun_while_away_does_not() {
    let mut runtime = showing(Some(chat(turns(30), IDLE_CHAT_STATE)));
    change(&mut runtime, |chat| chat.items.push(user("new", 99_000.0)));
    let anchored = |runtime: &Runtime<Kosmos>| thread_view_state(&runtime.state, THREAD).and_then(|view| view.anchored_turn.clone());
    assert_eq!(anchored(&runtime).as_deref(), Some("new"));
    let (_, prompt_foot) = runtime.find(&format!("{THREAD}/new/copy")).expect("the new prompt is on screen");
    assert!(at_end(&runtime) && prompt_foot < 120.0, "the prompt's foot is {prompt_foot} down the view");
    runtime.click(&format!("composer-editor:{THREAD}"));
    press(&mut runtime, Key::PageUp);
    assert!(!at_end(&runtime));
    change(&mut runtime, |chat| chat.items.push(user("later", 120_000.0)));
    assert_eq!(anchored(&runtime).as_deref(), Some("new"));
}

#[test]
fn a_thread_come_back_to_is_where_it_was_left() {
    let mut runtime = showing(Some(chat(turns(40), IDLE_CHAT_STATE)));
    press(&mut runtime, Key::PageUp);
    press(&mut runtime, Key::PageUp);
    let left = scroll_top(&runtime);
    runtime.update(|state, _| {
        state.features.get_mut::<Hidden>();
    });
    settle(&mut runtime);
    assert!(runtime.find(&viewport_key(THREAD)).is_none());
    runtime.update(|state, _| *state = Kosmos { chats: std::mem::take(&mut state.chats), timeline_views: std::mem::take(&mut state.timeline_views), features: forget_hidden(std::mem::take(&mut state.features)), ..Kosmos::default() });
    settle(&mut runtime);
    assert!((scroll_top(&runtime) - left).abs() < 2.0, "left at {left}, back at {}", scroll_top(&runtime));
    assert!(!at_end(&runtime));
}

/// The chat views' own state without the gallery's flag, as when the tab comes back.
fn forget_hidden(mut features: kosmos_app::FeatureStates) -> kosmos_app::FeatureStates {
    let views = std::mem::take(features.get_mut::<kosmos_chat::view_state::ChatViews>());
    let mut kept = kosmos_app::FeatureStates::default();
    *kept.get_mut::<kosmos_chat::view_state::ChatViews>() = views;
    kept
}

fn approval() -> ChatRequest {
    let option = |id: &str, intent| ApprovalOption { id: id.into(), label: id.into(), intent };
    ChatRequest::Approval(ApprovalRequest { id: "approve".into(), item_id: None, title: "Run it?".into(), detail: Some("rm -rf target".into()), options: vec![option("yes", ApprovalIntent::Allow), option("no", ApprovalIntent::Deny)] })
}

fn running(requests: Vec<ChatRequest>) -> ChatState {
    ChatState { status: ChatStatus::Running, turn_started_at: Some(1.0), requests, ..IDLE_CHAT_STATE }
}

#[test]
fn an_approval_is_asked_at_the_end_of_the_conversation_and_answering_takes_it_away() {
    let mut runtime = showing(Some(chat(turns(2), running(vec![approval()]))));
    assert!(says(&runtime, "Run it?"));
    runtime.click(&format!("{THREAD}/approve/no"));
    settle(&mut runtime);
    assert_eq!(requests(&runtime), 0);
}

fn question(id: &str, multi_select: bool) -> Question {
    let option = |label: &str| QuestionOption { label: label.into(), description: None };
    Question { id: id.into(), header: None, question: format!("Which {id}?"), options: vec![option("first"), option("second")], multi_select }
}

fn asking(questions: Vec<Question>) -> ChatState {
    running(vec![ChatRequest::Question(QuestionRequest { id: "ask".into(), questions })])
}

#[test]
fn a_digit_picks_an_option_which_answers_a_single_choice_a_moment_later() {
    let mut runtime = showing(Some(chat(turns(2), asking(vec![question("color", false), question("size", false)]))));
    assert!(says(&runtime, "Which color?"));
    press(&mut runtime, Key::Text("2".into()));
    assert_eq!(runtime.state.drafts.get(THREAD).map(|draft| draft.text.as_str()), Some("2"), "a digit typed in the composer is the answer being written");
    click_away(&mut runtime);
    press(&mut runtime, Key::Text("2".into()));
    assert!(says(&runtime, "Which color?"));
    run_timers(&mut runtime);
    assert!(says(&runtime, "Which size?"));
    runtime.click(&format!("{THREAD}/question/back"));
    settle(&mut runtime);
    assert!(says(&runtime, "Which color?"));
    runtime.click(&format!("{THREAD}/question/option-1"));
    run_timers(&mut runtime);
    runtime.click(&format!("{THREAD}/question/option-1"));
    assert_eq!(requests(&runtime), 1);
    run_timers(&mut runtime);
    assert_eq!(requests(&runtime), 0);
}

fn queue(count: usize) -> Vec<QueuedMessage> {
    (0..count).map(|index| QueuedMessage { id: format!("q{index}"), text: format!("queued {index}"), attachments: Vec::new() }).collect()
}

#[test]
fn a_long_queue_folds_to_its_first_two_and_a_queued_message_comes_back_ahead_of_what_is_typed() {
    let mut runtime = showing(Some(chat(turns(2), ChatState { queued: queue(5), ..running(Vec::new()) })));
    let shown = |runtime: &Runtime<Kosmos>, index: usize| runtime.find(&format!("{THREAD}/queued/q{index}/edit")).is_some();
    assert!(shown(&runtime, 1) && !shown(&runtime, 2));
    runtime.click(&format!("{THREAD}/queued/show-all"));
    settle(&mut runtime);
    assert!(shown(&runtime, 4));
    runtime.update(|state, tx| kosmos_app::stores::drafts::restore(state, tx, THREAD, Draft { text: "typed".into(), attachments: Vec::new() }));
    runtime.click(&format!("{THREAD}/queued/q3/edit"));
    settle(&mut runtime);
    assert_eq!(runtime.state.drafts.get(THREAD).map(|draft| draft.text.as_str()), Some("queued 3\n\ntyped"));
    assert_eq!(runtime.state.chats.chats[THREAD].state.queued.len(), 4);
    runtime.click(&format!("{THREAD}/queued/q0/remove"));
    settle(&mut runtime);
    assert_eq!(runtime.state.chats.chats[THREAD].state.queued.len(), 3);
}

#[test]
fn the_clock_runs_only_while_a_running_turn_is_on_screen() {
    let idle = showing(Some(chat(turns(2), IDLE_CHAT_STATE)));
    assert!(!idle.state.timers.is_armed(Timer::Clock));
    let mut runtime = showing(Some(chat(turns(2), running(Vec::new()))));
    assert!(says(&runtime, "Working for") && runtime.state.timers.is_armed(Timer::Clock));
    runtime.update(|state, _| {
        state.features.get_mut::<Hidden>();
    });
    run_timers(&mut runtime);
    assert!(!runtime.state.timers.is_armed(Timer::Clock));
}

#[test]
fn a_cache_about_to_run_out_is_waited_for() {
    let expiring = ChatState { cache_expires_at: Some(kosmos_chat::wall_clock::now_ms() + 60_000.0), ..IDLE_CHAT_STATE };
    assert!(showing(Some(chat(turns(2), expiring))).state.timers.is_armed(Timer::IdleCompactionOffer));
    let expired = ChatState { cache_expires_at: Some(1.0), ..IDLE_CHAT_STATE };
    assert!(!showing(Some(chat(turns(2), expired))).state.timers.is_armed(Timer::IdleCompactionOffer));
}
