//! A tab for starting a thread; once the first message starts one, the tab becomes that thread's.

use std::rc::Rc;

use chrono::Local;
use kosmos_app::stores::chat::NewThread;
use kosmos_app::stores::drafts::new_thread_draft;
use kosmos_app::{Kosmos, PaneContext};
use kosmos_composer::{Composer, ComposerHost, branch_menu};
use kosmos_contracts::{AgentReadiness, ChatSettings, Workspace};
use kosmos_design::components::{Button, ButtonSize, ButtonVariant};
use kosmos_design::conversation::shimmer_text;
use kosmos_design::spacing::space;
use kosmos_design::typography::medium;
use kosmos_design::{Design, icons};
use rune::{Align, Cx, El, Tx, col, el, row, text};

use crate::chat_layout::{centered, column, column_content_width};
use crate::composer_actions::NEW_THREAD_ACTIONS;
use crate::greeting::greeting_at;
use crate::message_items::{MessageLook, UserMessage, user_message};
use crate::view_state::{ChatViews, chat_views};
use crate::wall_clock::now_ms;

fn root_key(tab_id: &str) -> String {
    format!("new-thread/{tab_id}")
}

/// Picked once, so the question doesn't change under the user while the tab is open.
fn pick_greeting(tab_id: String) -> impl Fn(&mut Kosmos, &mut Tx) {
    move |state, _| {
        let greetings = &mut state.features.get_mut::<ChatViews>().greetings;
        greetings.entry(tab_id.clone()).or_insert_with(|| greeting_at(Local::now(), &tab_id));
    }
}

fn question(state: &Kosmos, tab_id: &str) -> &'static str {
    chat_views(state).and_then(|views| views.greetings.get(tab_id).copied()).unwrap_or_else(|| greeting_at(Local::now(), tab_id))
}

/// Why the chosen agent can't take a message yet.
fn blocked(state: &Kosmos, chat: &ChatSettings) -> Option<String> {
    let ready = state.agents.agent(chat.agent).is_some_and(|agent| agent.readiness == AgentReadiness::Ready);
    (!ready).then(|| format!("{} isn't ready; pick another agent or set it up in Settings", state.agents.name(chat.agent)))
}

/// At the end of the composer's folder row: instead of starting a thread here, carry on with an earlier one.
/// Its icon alone when the composer is too narrow for words.
fn resume_thread_button(tab_id: &str, pane: PaneContext, design: &Design, compact: bool) -> El {
    let pane_id = pane.pane_id.to_owned();
    let show = move |state: &mut Kosmos| state.thread_picker.show(Some(pane_id.clone()));
    let button = if compact { Button::icon(&icons::HISTORY, "Resume a thread").size(ButtonSize::IconSm) } else { Button::new("Resume a thread").leading(&icons::HISTORY).size(ButtonSize::Sm) };
    button.key(format!("{}/resume", root_key(tab_id))).variant(ButtonVariant::Ghost).on_press(show).build(design)
}

fn workspace_row(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>, tab_id: &str, workspace: &Workspace, pane: PaneContext) -> El {
    let compact = kosmos_composer::compact(cx, &new_thread_draft(tab_id));
    let branch = branch_menu(state, cx, design, layer, &workspace.path, false, compact);
    row().w_full().center_y().child(branch).child(el().grow(1.0)).child(resume_thread_button(tab_id, pane, design, compact))
}

/// The first message while its session starts, as the conversation it is about to be.
fn starting(state: &Kosmos, cx: &Cx<Kosmos>, design: &Design, tab_id: &str, first: &NewThread) -> El {
    let key = root_key(tab_id);
    let width = column_content_width(cx.layout_size(&key).map_or(0.0, |[width, _]| width));
    let look = MessageLook::of(state, design, now_ms(), width);
    let draft_key = new_thread_draft(tab_id);
    let copy = Rc::new(move |state: &Kosmos| state.chats.starting.get(&draft_key).map(|first| first.message.text.clone()));
    let message = UserMessage { key: format!("{key}/first"), text: &first.message.text, attachments: &first.message.attachments, at: 0.0, steer: false, unread: false, copy };
    let wait = row().py(space(1.0)).child(shimmer_text("Starting", design.theme.text.sm, &design.theme));
    column().gap(space(3.0)).pt(space(6.0)).child(user_message(message, &look)).child(wait)
}

fn asking(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>, tab_id: &str, workspace: &Workspace, pane: PaneContext) -> Option<El> {
    let theme = &design.theme;
    let chat = chat_settings(state)?;
    let draft_key = new_thread_draft(tab_id);
    // Wraps rather than spilling past a narrow pane, each line centered.
    let heading = text(question(state, tab_id)).font(medium(theme.text.heading)).color(theme.foreground).wrap().align(Align::Center).role("heading").level(1);
    let error = state.chats.start_errors.get(&draft_key).map(|error| text(error.as_str()).font(theme.text.sm).color(theme.destructive_foreground).wrap().role("alert"));
    let host = ComposerHost::NewThread { tab_id: tab_id.to_owned(), workspace_path: workspace.path.clone() };
    let mut composer = Composer::new(&draft_key, chat.agent, host, NEW_THREAD_ACTIONS);
    composer.cwd = Some(&workspace.path);
    composer.can_change_agent = true;
    composer.blocked = blocked(state, chat);
    composer.workspace_row = Some(workspace_row(state, cx, design, layer, tab_id, workspace, pane));
    composer.pane_focused = pane.focused;
    let composer = composer.build(state, cx, design, layer);
    let asked = column().gap(space(6.0)).child(heading.w_full()).children(error.map(|error| row().w_full().center().child(error))).child(composer);
    Some(centered(cx, &format!("{}/stage", root_key(tab_id)), asked))
}

/// What a new thread starts with; nothing until the server has said.
fn chat_settings(state: &Kosmos) -> Option<&ChatSettings> {
    state.settings.settings.as_ref().map(|settings| &settings.chat)
}

pub fn new_thread_view(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>, tab_id: &str, workspace: &Workspace, pane: PaneContext) -> El {
    let root = col().key(root_key(tab_id)).w_full().grow(1.0).min_h(0.0).on_mount(pick_greeting(tab_id.to_owned()));
    let shown = match state.chats.starting.get(&new_thread_draft(tab_id)).filter(|_| chat_settings(state).is_some()) {
        Some(first) => Some(starting(state, cx, design, tab_id, first)),
        None => asking(state, cx, design, layer, tab_id, workspace, pane),
    };
    root.children(shown)
}
