use rune::Tx;

use crate::Kosmos;

type Answer = Box<dyn FnOnce(&mut Kosmos, &mut Tx, Option<String>)>;

/// Stands in for the OS folder dialog when the server's disk isn't this machine's.
#[derive(Default)]
pub struct FolderPickerStore {
    pub open: bool,
    answer: Option<Answer>,
}

/// Opens the browser of the server's folders; `answer` hears the one chosen, or None when dismissed.
pub fn ask(state: &mut Kosmos, tx: &mut Tx, answer: impl FnOnce(&mut Kosmos, &mut Tx, Option<String>) + 'static) {
    settle(state, tx, None);
    state.folder_picker.open = true;
    state.folder_picker.answer = Some(Box::new(answer));
}

pub fn settle(state: &mut Kosmos, tx: &mut Tx, path: Option<String>) {
    state.folder_picker.open = false;
    if let Some(answer) = state.folder_picker.answer.take() {
        answer(state, tx, path);
    }
}
