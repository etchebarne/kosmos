use std::path::PathBuf;
use std::sync::OnceLock;

use kosmos_contracts::{Appearance, default_settings};
use rune::Tx;

use crate::stores::{
    agents::AgentsStore, chat::ChatStore, chat_options::ChatOptionsStore, connection::ConnectionStore, drafts::DraftsStore,
    folder_picker::FolderPickerStore, onboarding::OnboardingStore, settings::SettingsStore, shell::ShellStore, slash_commands::SlashCommandsStore,
    thread_picker::ThreadPickerStore, threads::ThreadsStore, timeline_views::TimelineViewsStore, usage::UsageStore,
    workspaces::WorkspacesStore, zoom::ZoomStore,
};
use crate::{FeatureStates, Server, Timers, stores};

/// Everything the window knows. One value, owned by the UI thread; handlers change it between frames.
#[derive(Default)]
pub struct Kosmos {
    pub server: Server,
    pub timers: Timers,
    /// Where this client keeps what only it needs to remember (drafts, the last appearance). None keeps nothing.
    pub data_dir: Option<PathBuf>,
    /// Whether someone can see the window; background work is only asked for while they can.
    pub watched: bool,
    pub features: FeatureStates,
    pub connection: ConnectionStore,
    pub onboarding: OnboardingStore,
    pub agents: AgentsStore,
    pub settings: SettingsStore,
    pub workspaces: WorkspacesStore,
    pub threads: ThreadsStore,
    pub chats: ChatStore,
    pub chat_options: ChatOptionsStore,
    pub slash_commands: SlashCommandsStore,
    pub drafts: DraftsStore,
    pub timeline_views: TimelineViewsStore,
    pub usage: UsageStore,
    pub thread_picker: ThreadPickerStore,
    pub folder_picker: FolderPickerStore,
    pub shell: ShellStore,
    pub zoom: ZoomStore,
}

impl Kosmos {
    /// The state a window starts from: what this client remembered, and nothing from the server yet.
    pub fn remembering(data_dir: PathBuf) -> Self {
        let drafts = stores::drafts::remembered(&data_dir);
        let settings = stores::settings::remembered(&data_dir);
        let zoom = stores::zoom::remembered(&data_dir);
        Kosmos { data_dir: Some(data_dir), drafts, settings, zoom, watched: true, ..Kosmos::default() }
    }

    /// How the user wants the app to look; the defaults until the settings are known.
    pub fn appearance(&self) -> &Appearance {
        static DEFAULT: OnceLock<Appearance> = OnceLock::new();
        match &self.settings.settings {
            Some(settings) => &settings.appearance,
            None => DEFAULT.get_or_init(|| default_settings().appearance),
        }
    }

    /// Forgets everything the server said, as a page reload did, for moving to another server.
    pub fn forget_server_state(&mut self) {
        let fresh = Kosmos::default();
        self.features = fresh.features;
        self.connection = fresh.connection;
        self.onboarding = fresh.onboarding;
        self.agents = fresh.agents;
        self.workspaces = fresh.workspaces;
        self.threads = fresh.threads;
        self.chats = fresh.chats;
        self.chat_options = fresh.chat_options;
        self.slash_commands = fresh.slash_commands;
        self.timeline_views = fresh.timeline_views;
        self.usage = fresh.usage;
        self.thread_picker = fresh.thread_picker;
        self.folder_picker = fresh.folder_picker;
        self.shell = fresh.shell;
    }
}

/// The window gained or lost focus: the server polls usage and rescans threads only while watched.
pub fn window_focus_changed(state: &mut Kosmos, focused: bool, _tx: &mut Tx) {
    state.watched = focused;
    stores::usage::watch(state);
    if focused {
        stores::threads::refresh(state);
    }
}

/// `poll`: runs whatever timers came due. True when state may have changed.
pub fn poll(state: &mut Kosmos, now: f64, tx: &mut Tx) -> bool {
    crate::run_due_timers(state, now, tx)
}

/// The pane a tab's content is shown in. Only the focused pane's composer takes typing that lands nowhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneContext<'a> {
    pub pane_id: &'a str,
    pub focused: bool,
}
