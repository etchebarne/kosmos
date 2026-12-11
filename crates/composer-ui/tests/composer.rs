//! The composer driven as a person would: keys, clicks, drops and pastes against a headless window.

use kosmos_app::Kosmos;
use kosmos_app::stores::drafts::{self, Draft, DraftAttachment};
use kosmos_composer::attachment_intake::LARGE_PASTE_CHARS;
use kosmos_composer::{Composer, ComposerActions, ComposerAnswer, ComposerHost, focus, type_to_focus};
use kosmos_contracts::{AccessMode, ChatAttachment, AgentChatOptions, AgentId, EffortOption, FollowUp, Message, ModelOption, SlashCommand, default_settings};
use kosmos_design::Design;
use rune::{ClipboardContent, Cx, El, Env, Key, KeyEvent, Mods, Runtime, Tx};

const DRAFT: &str = "thread-1";
const CWD: &str = "/repo";

/// What the composer asked of its host, in order.
#[derive(Default)]
struct Asked {
    sent: Vec<(String, FollowUp, bool)>,
    /// The names attached to each message sent.
    attachments: Vec<Vec<String>>,
    answered: Vec<String>,
    calls: Vec<&'static str>,
}

/// How the host has set the composer up, which a test changes between frames.
#[derive(Default, Clone)]
struct Setup {
    running: bool,
    queue_held: bool,
    answering: bool,
    compact_offer: Option<u64>,
    blocked: bool,
    prompts: Vec<String>,
}

fn asked(state: &mut Kosmos) -> &mut Asked {
    state.features.get_mut::<Asked>()
}

fn send(state: &mut Kosmos, _: &mut Tx, _: &ComposerHost, message: Message, follow_up: FollowUp, compact_first: bool) {
    asked(state).attachments.push(message.attachments.into_iter().map(|attachment| attachment.name).collect());
    asked(state).sent.push((message.text, follow_up, compact_first));
}

fn stop(state: &mut Kosmos, _: &mut Tx, _: &ComposerHost) {
    asked(state).calls.push("stop");
}

fn resume(state: &mut Kosmos, _: &mut Tx, _: &ComposerHost) {
    asked(state).calls.push("resume");
}

fn send_queued_now(state: &mut Kosmos, _: &mut Tx, _: &ComposerHost) {
    asked(state).calls.push("send_queued_now");
}

fn edit_queued(state: &mut Kosmos, _: &mut Tx, _: &ComposerHost) {
    asked(state).calls.push("edit_queued");
}

fn answer(state: &mut Kosmos, _: &mut Tx, _: &ComposerHost, text: String) {
    asked(state).answered.push(text);
}

const ACTIONS: ComposerActions = ComposerActions { send, stop, resume: Some(resume), send_queued_now: Some(send_queued_now), edit_queued: Some(edit_queued) };

fn view(state: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    let design = Design::current(state.appearance(), true);
    let setup = state.features.get::<Setup>().cloned().unwrap_or_default();
    let mut layer = Vec::new();
    let mut composer = Composer::new(DRAFT, AgentId::Claude, ComposerHost::Thread { thread_id: DRAFT.into() }, ACTIONS);
    composer.cwd = Some(CWD);
    composer.running = setup.running;
    composer.queue_held = setup.queue_held;
    composer.compact_offer = setup.compact_offer;
    composer.prompts = setup.prompts;
    composer.blocked = setup.blocked.then(|| "Not signed in".to_owned());
    composer.answer = setup.answering.then(|| ComposerAnswer { placeholder: "Your answer".into(), allow_empty: false, label: "Submit answer".into(), submit: answer });
    let body = rune::col().w_full().h_full().padding(16.0).child(rune::spacer()).child(composer.build(state, cx, &design, &mut layer));
    rune_kit::root(body, layer)
}

fn command(name: &str) -> SlashCommand {
    SlashCommand { name: name.into(), description: format!("Runs {name}"), argument_hint: String::new() }
}

fn model(id: &str, efforts: &[&str]) -> ModelOption {
    let efforts = efforts.iter().map(|effort| EffortOption { id: (*effort).into(), name: (*effort).into() }).collect();
    ModelOption { id: id.into(), name: id.into(), description: None, efforts, default_effort: None }
}

fn kosmos() -> Kosmos {
    let mut state = Kosmos::default();
    state.settings.settings = Some(default_settings());
    let models = vec![model("opus", &["low", "high"]), model("sonnet", &[]), model("haiku", &[])];
    let access_modes = vec![AccessMode::Supervised, AccessMode::AcceptEdits, AccessMode::Auto, AccessMode::Full];
    state.chat_options.options.insert(AgentId::Claude, AgentChatOptions { agent: AgentId::Claude, models, default_model: Some("opus".into()), access_modes, images: true });
    state.slash_commands.commands.insert((AgentId::Claude, CWD.into()), vec![command("review"), command("compact"), command("release-notes")]);
    state
}

struct Window {
    runtime: Runtime<Kosmos>,
}

impl Window {
    fn open(setup: Setup) -> Window {
        let mut state = kosmos();
        *state.features.get_mut::<Setup>() = setup;
        let mut runtime = Runtime::new(state, view, (800.0, 600.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        runtime.frame(1.0 / 60.0);
        Window { runtime }
    }

    fn idle() -> Window {
        Window::open(Setup::default())
    }

    fn frame(&mut self) {
        self.runtime.frame(1.0 / 60.0);
    }

    fn press(&mut self, key: Key, mods: Mods) {
        self.runtime.key(KeyEvent { key, mods });
        self.frame();
    }

    fn key(&mut self, key: Key) {
        self.press(key, Mods::default());
    }

    fn write(&mut self, text: &str) {
        for character in text.chars() {
            self.key(Key::Text(character.to_string()));
        }
    }

    fn update(&mut self, change: impl FnOnce(&mut Kosmos, &mut Tx)) {
        self.runtime.update(change);
        self.frame();
        self.frame();
    }

    fn click(&mut self, key: &str) {
        self.runtime.click(key);
        self.frame();
    }

    fn draft(&self) -> String {
        self.runtime.state.drafts.get(DRAFT).map(|draft| draft.text.clone()).unwrap_or_default()
    }

    fn asked(&mut self) -> &mut Asked {
        asked(&mut self.runtime.state)
    }

    fn sent(&mut self) -> Vec<(String, FollowUp, bool)> {
        self.asked().sent.clone()
    }
}

const SHIFT: Mods = Mods { shift: true, cmd: false, alt: false, ctrl: false, logo: false };
const CTRL: Mods = Mods { shift: false, cmd: true, alt: false, ctrl: true, logo: false };
const CTRL_SHIFT: Mods = Mods { shift: true, ..CTRL };
const ALT: Mods = Mods { shift: false, cmd: false, alt: true, ctrl: false, logo: false };

#[test]
fn what_is_typed_lands_in_the_draft() {
    let mut window = Window::idle();
    window.write("hello");
    assert_eq!(window.draft(), "hello");
}

#[test]
fn enter_sends_the_trimmed_message_and_empties_the_composer() {
    let mut window = Window::idle();
    window.write("  ship it ");
    window.key(Key::Enter);
    assert_eq!(window.sent(), [("ship it".to_owned(), FollowUp::Steer, false)]);
    assert_eq!(window.draft(), "");
    window.write("next");
    assert_eq!(window.draft(), "next");
}

#[test]
fn enter_on_an_empty_composer_sends_nothing() {
    let mut window = Window::idle();
    window.key(Key::Enter);
    window.write("   ");
    window.key(Key::Enter);
    assert!(window.sent().is_empty());
}

#[test]
fn shift_enter_and_alt_enter_break_the_line() {
    let mut window = Window::idle();
    window.write("one");
    window.press(Key::Enter, SHIFT);
    window.write("two");
    window.press(Key::Enter, ALT);
    window.write("three");
    assert_eq!(window.draft(), "one\ntwo\nthree");
    assert!(window.sent().is_empty());
}

#[test]
fn a_draft_the_host_restores_shows_up_in_the_editor() {
    let mut window = Window::idle();
    window.write("typed");
    window.update(|state, tx| drafts::restore(state, tx, DRAFT, Draft { text: "see [File: a.md]".into(), attachments: Vec::new() }));
    window.write(" now");
    assert_eq!(window.draft(), "see [File: a.md] now");
}

#[test]
fn a_blocked_composer_sends_nothing() {
    let mut window = Window::open(Setup { blocked: true, ..Setup::default() });
    window.write("hello");
    window.key(Key::Enter);
    window.click("composer-send:thread-1");
    assert!(window.sent().is_empty());
    assert_eq!(window.draft(), "hello");
}

#[test]
fn a_message_to_a_running_turn_steers_it_and_ctrl_queues_it_instead() {
    let mut window = Window::open(Setup { running: true, ..Setup::default() });
    window.write("first");
    window.key(Key::Enter);
    window.write("second");
    window.press(Key::Enter, CTRL);
    assert_eq!(window.sent(), [("first".to_owned(), FollowUp::Steer, false), ("second".to_owned(), FollowUp::Queue, false)]);
}

#[test]
fn a_command_waits_for_the_running_turn_whatever_a_message_would_do() {
    let mut window = Window::open(Setup { running: true, ..Setup::default() });
    window.write("/compact");
    window.key(Key::Enter);
    assert_eq!(window.sent(), [("/compact".to_owned(), FollowUp::Queue, false)]);
}

#[test]
fn enter_never_stops_a_turn_but_the_button_does() {
    let mut window = Window::open(Setup { running: true, ..Setup::default() });
    window.key(Key::Enter);
    assert!(window.asked().calls.is_empty());
    window.click("composer-send:thread-1");
    assert_eq!(window.asked().calls, ["stop"]);
}

#[test]
fn a_held_queue_is_resumed_from_an_empty_composer() {
    let mut window = Window::open(Setup { queue_held: true, ..Setup::default() });
    window.key(Key::Enter);
    assert_eq!(window.asked().calls, ["resume"]);
    window.write("or this");
    window.key(Key::Enter);
    assert_eq!(window.sent().len(), 1);
}

#[test]
fn ctrl_shift_enter_hurries_the_queue_and_alt_up_brings_the_last_one_back() {
    let mut window = Window::open(Setup { running: true, ..Setup::default() });
    window.press(Key::Enter, CTRL_SHIFT);
    window.press(Key::Up, ALT);
    assert_eq!(window.asked().calls, ["send_queued_now", "edit_queued"]);
    window.write("x");
    window.press(Key::Up, ALT);
    assert_eq!(window.asked().calls.len(), 2);
}

#[test]
fn an_open_question_takes_what_is_typed_as_its_answer() {
    let mut window = Window::open(Setup { running: true, answering: true, ..Setup::default() });
    window.key(Key::Enter);
    window.write("the second one");
    window.key(Key::Enter);
    assert_eq!(window.asked().answered, ["the second one"]);
    assert!(window.sent().is_empty());
    assert_eq!(window.draft(), "");
}

#[test]
fn an_offered_compaction_goes_with_the_message_until_it_is_turned_down() {
    let mut window = Window::open(Setup { compact_offer: Some(400_000), ..Setup::default() });
    window.write("back");
    window.key(Key::Enter);
    window.click("composer-compact:thread-1");
    window.update(|state, _| focus(state, DRAFT));
    window.write("again");
    window.key(Key::Enter);
    assert_eq!(window.sent(), [("back".to_owned(), FollowUp::Steer, true), ("again".to_owned(), FollowUp::Steer, false)]);
}

#[test]
fn up_and_down_step_through_what_was_sent() {
    let mut window = Window::open(Setup { prompts: vec!["first".into(), "second".into()], ..Setup::default() });
    window.key(Key::Up);
    assert_eq!(window.draft(), "second");
    window.key(Key::Up);
    assert_eq!(window.draft(), "first");
    window.key(Key::Down);
    window.key(Key::Down);
    assert_eq!(window.draft(), "");
    window.write("mine");
    window.key(Key::Up);
    assert_eq!(window.draft(), "mine");
}

#[test]
fn the_slash_menu_completes_the_command_it_highlights() {
    let mut window = Window::idle();
    window.write("/re");
    window.key(Key::Tab);
    assert_eq!(window.draft(), "/review ");
    window.update(|state, tx| drafts::clear(state, tx, DRAFT));
    window.write("/re");
    window.key(Key::Down);
    window.key(Key::Enter);
    assert_eq!(window.draft(), "/release-notes ");
    assert!(window.sent().is_empty());
}

#[test]
fn a_command_typed_in_full_is_sent_by_enter() {
    let mut window = Window::idle();
    window.write("/review");
    window.key(Key::Enter);
    assert_eq!(window.sent(), [("/review".to_owned(), FollowUp::Queue, false)]);
}

#[test]
fn escape_closes_the_slash_menu_until_the_command_is_typed_away() {
    let mut window = Window::idle();
    window.write("/re");
    window.key(Key::Escape);
    window.key(Key::Down);
    window.write("l");
    assert_eq!(window.draft(), "/rel");
    window.key(Key::Enter);
    assert_eq!(window.sent(), [("/rel".to_owned(), FollowUp::Queue, false)]);
    window.write("/re");
    window.key(Key::Escape);
    window.key(Key::Backspace);
    window.key(Key::Backspace);
    window.key(Key::Backspace);
    window.write("/co");
    window.key(Key::Tab);
    assert_eq!(window.draft(), "/compact ");
}

#[test]
fn a_path_does_not_bring_the_menu_up() {
    let mut window = Window::idle();
    window.write("/usr/bin");
    window.key(Key::Enter);
    assert_eq!(window.sent().len(), 1);
}

#[test]
fn a_dropped_file_goes_into_the_sentence_and_a_lone_image_only_onto_the_shelf() {
    let mut window = Window::idle();
    window.runtime.drop_files(vec!["/tmp/shot.png".into()], window.runtime.find("composer-form:thread-1"));
    window.frame();
    assert_eq!(window.draft(), "");
    window.write("see");
    window.runtime.drop_files(vec!["/tmp/notes.md".into(), "/tmp/shot.png".into()], window.runtime.find("composer-form:thread-1"));
    window.frame();
    assert_eq!(window.draft(), "see [File: notes.md] [Image: shot.png] ");
}

#[test]
fn a_very_long_paste_becomes_a_file_and_a_short_one_is_typed() {
    let mut window = Window::idle();
    window.runtime.paste_content(ClipboardContent::new("short"));
    window.frame();
    assert_eq!(window.draft(), "short");
    window.runtime.paste_content(ClipboardContent::new("a".repeat(LARGE_PASTE_CHARS)));
    window.frame();
    assert_eq!(window.draft(), "short [File: pasted-text.txt] ");
}

#[test]
fn typing_with_nothing_focused_goes_to_the_composer() {
    let mut window = Window::idle();
    window.update(|_, tx| tx.blur());
    let typed = KeyEvent { key: Key::Text("h".into()), mods: Mods::default() };
    window.update(move |state, tx| assert!(type_to_focus(state, &typed, tx)));
    window.write("i");
    assert_eq!(window.draft(), "hi");
}

#[test]
fn the_model_picker_takes_the_model_its_search_lands_on() {
    let mut window = Window::idle();
    window.click("composer-model:thread-1-button");
    window.write("son");
    window.key(Key::Enter);
    let chosen = window.runtime.state.settings.settings.as_ref().and_then(|settings| settings.chat.models.get(&AgentId::Claude).cloned());
    assert_eq!(chosen.as_deref(), Some("sonnet"));
    assert_eq!(window.draft(), "");
}

fn attached(name: &str, inline: bool) -> DraftAttachment {
    let attachment = ChatAttachment { name: name.into(), media_type: "text/markdown".into(), path: format!("/tmp/{name}") };
    DraftAttachment { attachment, preview_path: None, size: None, inline }
}

#[test]
fn removing_a_shelved_attachment_takes_it_off_the_draft() {
    let mut window = Window::idle();
    let draft = Draft { text: "read [File: in.md]".into(), attachments: vec![attached("in.md", true), attached("side.md", false)] };
    window.update(|state, tx| drafts::restore(state, tx, DRAFT, draft));
    window.click("remove");
    let left: Vec<String> = window.runtime.state.drafts.get(DRAFT).map(|draft| draft.attachments.iter().map(|attached| attached.attachment.name.clone()).collect()).unwrap_or_default();
    assert_eq!(left, ["in.md"]);
    assert_eq!(window.draft(), "read [File: in.md]");
}

#[test]
fn an_attachment_goes_with_the_message_that_names_it() {
    let mut window = Window::idle();
    let draft = Draft { text: "read [File: in.md]".into(), attachments: vec![attached("in.md", true), attached("gone.md", true)] };
    window.update(|state, tx| drafts::restore(state, tx, DRAFT, draft));
    window.key(Key::Enter);
    assert_eq!(window.sent(), [("read [File: in.md]".to_owned(), FollowUp::Steer, false)]);
    assert_eq!(window.asked().attachments, [vec!["in.md".to_owned()]]);
}
