use kosmos_contracts::AgentId;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    #[default]
    Appearance,
    Chat,
    Agents,
    Server,
}

/// The window's dialogs, which never stack: a job takes the settings' place and hands it back when it closes.
#[derive(Debug, Default)]
pub struct ShellStore {
    pub settings_open: bool,
    pub settings_section: SettingsSection,
    /// The agent whose install, update or sign-in is on screen.
    pub job: Option<AgentId>,
    /// Whether the open job replaced the settings dialog, which then comes back when it closes.
    job_from_settings: bool,
}

impl ShellStore {
    pub fn open_settings(&mut self, section: SettingsSection) {
        self.settings_section = section;
        self.settings_open = true;
    }

    pub fn open_job(&mut self, agent_id: AgentId) {
        self.job_from_settings = self.settings_open;
        self.settings_open = false;
        self.job = Some(agent_id);
    }

    pub fn close_job(&mut self) {
        self.job = None;
        self.settings_open = std::mem::take(&mut self.job_from_settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_opened_from_settings_hands_the_dialog_back() {
        let mut shell = ShellStore::default();
        shell.open_settings(SettingsSection::Agents);
        shell.open_job(AgentId::Claude);
        assert!(!shell.settings_open);
        shell.close_job();
        assert!(shell.settings_open && shell.job.is_none());
    }

    #[test]
    fn a_job_opened_from_the_status_bar_leaves_settings_closed() {
        let mut shell = ShellStore::default();
        shell.open_job(AgentId::Claude);
        shell.close_job();
        assert!(!shell.settings_open);
    }
}
