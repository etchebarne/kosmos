use kosmos_app::Kosmos;
use kosmos_app::stores::{folder_picker, workspaces};
use rune::{FileDialogOptions, FileDialogResult, Tx};

/// Opens the folder as a workspace and switches to it; one that isn't a folder is left alone.
pub fn open_workspace(state: &mut Kosmos, path: String) {
    workspaces::open(state, path, |_, _, _| ());
}

fn server_is_remote(state: &Kosmos) -> bool {
    state.connection.connection.as_ref().is_some_and(|connection| connection.remote)
}

fn open_picked(state: &mut Kosmos, picked: FileDialogResult) {
    if let Ok(Some(path)) = picked {
        open_workspace(state, path.to_string_lossy().into_owned());
    }
}

/// Asks for a folder on the server's machine, with the OS dialog when that is this one, and opens what's picked.
pub fn pick_workspace(state: &mut Kosmos, tx: &mut Tx) {
    if server_is_remote(state) {
        folder_picker::ask(state, tx, |state, _, path| path.into_iter().for_each(|path| open_workspace(state, path)));
    } else {
        let options = FileDialogOptions { title: "Open folder".to_owned(), ..FileDialogOptions::default() };
        tx.open_folder(options, |state: &mut Kosmos, picked, _| open_picked(state, picked));
    }
}
