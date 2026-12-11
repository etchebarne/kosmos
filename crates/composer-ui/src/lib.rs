//! Where a message is written: the text, what's attached, and what the turn will run with.

mod access_menu;
pub mod attachment_intake;
mod attachment_tray;
mod branch_menu;
mod composer;
pub mod composer_selection;
mod context_meter;
mod footer_trigger;
mod keyboard;
mod model_picker;
mod previews;
pub mod primary_action;
pub mod prompt_editor;
mod prompt_field;
pub mod prompt_history;
mod sending;
pub mod slash_commands;
mod slash_menu;
mod told;
mod type_to_focus;
mod view_state;

use kosmos_app::Kosmos;
use kosmos_contracts::{AgentId, ChatUsage, FollowUp, Message};
use kosmos_design::Design;
use rune::{ClipboardContent, Cx, El, KeyEvent, Tx};

/// Who the composer writes for; handed back to every action so the host knows which thread it means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposerHost {
    Thread { thread_id: String },
    NewThread { tab_id: String, workspace_path: String },
}

/// What the composer asks of its host. Plain functions, so the composer never has to know the chat views.
#[derive(Clone, Copy)]
pub struct ComposerActions {
    /// `follow_up` only matters to a turn already running; `compact_first` only to an idle thread.
    pub send: fn(&mut Kosmos, &mut Tx, &ComposerHost, Message, FollowUp, bool),
    pub stop: fn(&mut Kosmos, &mut Tx, &ComposerHost),
    pub resume: Option<fn(&mut Kosmos, &mut Tx, &ComposerHost)>,
    /// Ctrl+Shift+Enter: the first queued message shouldn't wait.
    pub send_queued_now: Option<fn(&mut Kosmos, &mut Tx, &ComposerHost)>,
    /// Alt+Up at the very start: bring the last queued message back to edit.
    pub edit_queued: Option<fn(&mut Kosmos, &mut Tx, &ComposerHost)>,
}

/// An agent's question the composer is answering instead of sending a message.
#[derive(Clone)]
pub struct ComposerAnswer {
    pub placeholder: String,
    /// An option is chosen, so nothing needs typing.
    pub allow_empty: bool,
    /// `Next question`, `Submit answer`.
    pub label: String,
    pub submit: fn(&mut Kosmos, &mut Tx, &ComposerHost, String),
}

/// Everything a composer is told. Built with [`Composer::new`] and its setters, so a new option
/// never breaks a host that doesn't use it.
pub struct Composer<'a> {
    /// Which draft this edits: a thread's id, or the new thread's.
    pub draft_key: &'a str,
    pub agent_id: AgentId,
    pub host: ComposerHost,
    pub actions: ComposerActions,
    /// The folder the thread works in, whose slash commands are offered; None before one is chosen.
    pub cwd: Option<&'a str>,
    pub can_change_agent: bool,
    pub running: bool,
    pub usage: Option<&'a ChatUsage>,
    /// Why nothing can be sent yet, shown in place of the prompt hint.
    pub blocked: Option<String>,
    /// Said in the empty input instead of the usual hint.
    pub hint: Option<String>,
    /// The user's earlier messages here, oldest first, to step back through.
    pub prompts: Vec<String>,
    /// A stop was asked for and hasn't landed yet.
    pub stopping: bool,
    pub queue_held: bool,
    /// What a message must do to the running turn, when that isn't the user's to choose.
    pub follow_up: Option<FollowUp>,
    pub answer: Option<ComposerAnswer>,
    /// Tokens of history worth compacting before the next message, when the thread has sat idle past its cache.
    pub compact_offer: Option<u64>,
    /// The row under the input, before the thread starts: the branch it will work on.
    pub workspace_row: Option<El>,
    /// Whether the pane around it has focus; only then does typing that lands nowhere else go to it.
    pub pane_focused: bool,
}

impl<'a> Composer<'a> {
    pub fn new(draft_key: &'a str, agent_id: AgentId, host: ComposerHost, actions: ComposerActions) -> Self {
        Composer {
            draft_key,
            agent_id,
            host,
            actions,
            cwd: None,
            can_change_agent: false,
            running: false,
            usage: None,
            blocked: None,
            hint: None,
            prompts: Vec::new(),
            stopping: false,
            queue_held: false,
            follow_up: None,
            answer: None,
            compact_offer: None,
            workspace_row: None,
            pane_focused: true,
        }
    }

    pub fn build(self, state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
        composer::composer(self, state, cx, design, layer)
    }
}

/// The branch a new thread will work on, and the menu that switches it.
pub fn branch_menu(state: &Kosmos, _cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>, cwd: &str, disabled: bool, compact: bool) -> El {
    branch_menu::branch_menu(state, design, layer, cwd, disabled, compact)
}

/// Whether the composer for `draft_key` is too narrow for words beside its icons: what sits
/// around it can follow suit.
pub fn compact(cx: &Cx<Kosmos>, draft_key: &str) -> bool {
    composer::compact(cx, draft_key)
}

/// For `App::on_key_capture`, which hears every key first: notes whether Ctrl or ⌘ is down, the
/// key that flips what a follow-up message does. Never takes the key. Lone modifier presses only
/// arrive with `App::modifier_keys`.
pub fn key_capture(state: &mut Kosmos, event: &KeyEvent, _tx: &mut Tx) -> bool {
    sending::note_alternate(state, sending::is_alternate(event.mods));
    false
}

/// For `App::on_key`: typing that lands nowhere goes to the composer in the pane with focus.
/// True when it took the key.
pub fn type_to_focus(state: &mut Kosmos, event: &KeyEvent, tx: &mut Tx) -> bool {
    type_to_focus::key_down(state, event, tx)
}

/// For the root's `El::on_paste_content`: a paste with no field to take it goes to the composer in
/// the pane with focus, as attachments when it holds files, an image or a very long text.
pub fn paste_unfocused(state: &mut Kosmos, content: &ClipboardContent, tx: &mut Tx) {
    type_to_focus::paste(state, content, tx);
}

/// For `App::on_focus`: a window left with Ctrl down never hears it come up, and branches change
/// behind the app's back while it is away.
pub fn window_focus_changed(state: &mut Kosmos, focused: bool, _tx: &mut Tx) {
    if focused {
        branch_menu::read_all(state);
    } else {
        sending::note_alternate(state, false);
    }
}

/// Puts the caret at the end of this draft's composer and sends unfocused typing its way, for a
/// host that turns to it without mounting it anew.
pub fn focus(state: &mut Kosmos, draft_key: &str) {
    type_to_focus::take_typing(state, draft_key);
}

/// A state a composer's own handlers would put it in, for galleries and tests to show without the clicks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Staged {
    ModelPicker,
    AccessMenu,
    /// Files are being dragged over it.
    DragOver,
    /// The offered compaction was turned down.
    KeepHistory,
}

pub fn stage(state: &mut Kosmos, draft_key: &str, staged: Staged) {
    let view = view_state::view_mut(state, draft_key);
    match staged {
        Staged::ModelPicker => view.open_menu = Some(view_state::OpenMenu::Model),
        Staged::AccessMenu => view.open_menu = Some(view_state::OpenMenu::Access),
        Staged::DragOver => view.drag_over = true,
        Staged::KeepHistory => view.keep_history = true,
    }
}

/// The branches a folder's menu shows, as the server would have listed them, for galleries and tests.
pub fn stage_branches(state: &mut Kosmos, cwd: &str, branches: kosmos_contracts::Branches, open: bool, error: Option<String>) {
    branch_menu::stage(state, cwd, branches, open, error);
}
