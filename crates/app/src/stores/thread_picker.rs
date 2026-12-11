/// The dialog that brings a thread from any agent's history into a tab.
#[derive(Debug, Default)]
pub struct ThreadPickerStore {
    pub open: bool,
    /// Where a picked thread opens; None for the active pane.
    pub pane_id: Option<String>,
}

impl ThreadPickerStore {
    pub fn show(&mut self, pane_id: Option<String>) {
        self.open = true;
        self.pane_id = pane_id;
    }

    pub fn close(&mut self) {
        self.open = false;
    }
}
