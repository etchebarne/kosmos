//! Picks a folder on the server's machine, for when that isn't the one the window is on.

use kosmos_app::stores::folder_picker;
use kosmos_app::{Kosmos, call_error_message};
use kosmos_contracts::{FolderListing, FoldersListMethod, FoldersListParams};
use kosmos_design::components::{Button, ButtonVariant, Input, dialog, dialog_backdrop, dialog_footer};
use kosmos_design::spacing::{ICON, space};
use kosmos_design::{Design, depth, icons};
use crate::element_key::keyed;
use rune::{Color, El, Icon, ScrollSpec, TextEdit, Tx, col, icon, row, text};

const WIDTH: f32 = 512.0;
const LIST_HEIGHT: f32 = 288.0;

#[derive(Default)]
pub struct FolderBrowser {
    /// The folder on screen; kept after closing, so the browser starts where it was left.
    pub listing: Option<FolderListing>,
    pub typed: TextEdit,
    pub error: Option<String>,
}

fn show(browser: &mut FolderBrowser, listing: FolderListing) {
    browser.typed.replace_text(listing.path.clone());
    browser.listing = Some(listing);
    browser.error = None;
}

/// Lists `path`, or the home folder of whoever runs the server when it's None.
fn go(state: &mut Kosmos, path: Option<String>) {
    state.server.call::<FoldersListMethod>(FoldersListParams { path }, |state, _, answer| {
        let browser = state.features.get_mut::<FolderBrowser>();
        match answer {
            Ok(listing) => show(browser, listing),
            Err(error) => browser.error = Some(call_error_message(&error)),
        }
    });
}

/// Starts where it was left, or at the home folder the first time.
fn go_where_left(state: &mut Kosmos, _: &mut Tx) {
    let left = state.features.get_mut::<FolderBrowser>().listing.as_ref().map(|listing| listing.path.clone());
    go(state, left);
}

fn go_typed(state: &mut Kosmos, _: &mut Tx) {
    let typed = state.features.get_mut::<FolderBrowser>().typed.text.clone();
    go(state, Some(typed));
}

fn add_listed(state: &mut Kosmos, tx: &mut Tx) {
    let listed = state.features.get_mut::<FolderBrowser>().listing.as_ref().map(|listing| listing.path.clone());
    if listed.is_some() {
        folder_picker::settle(state, tx, listed);
    }
}

pub fn folder_browser(state: &Kosmos, design: &Design, layer: &mut Vec<El>) {
    let blank = FolderBrowser::default();
    let browser = state.features.get::<FolderBrowser>().unwrap_or(&blank);
    let cancel = Button::new("Cancel").key("folder-browser-cancel").variant(ButtonVariant::Secondary).on_press(|state: &mut Kosmos, tx: &mut Tx| folder_picker::settle(state, tx, None));
    let add = Button::new("Add this folder").key("folder-browser-add").disabled(browser.listing.is_none()).on_press(add_listed);
    layer.extend(state.folder_picker.open.then(|| dialog_backdrop("folder-browser")));
    dialog("folder-browser", "Add a folder", design)
        .open(state.folder_picker.open)
        .width(WIDTH)
        .description("Folders on the machine the Kosmos server runs on.")
        .child(browser_body(browser, design))
        .footer(dialog_footer([cancel.build(design), add.build(design)]))
        // Whoever asked hears nothing until the next question settles this one, which is all a dismissal means to them.
        .on_close(|state: &mut Kosmos| state.folder_picker.open = false)
        .build(&design.kit, layer);
}

fn browser_body(browser: &FolderBrowser, design: &Design) -> El {
    let theme = &design.theme;
    let path = Input::new(&browser.typed)
        .label("Folder path")
        .on_edit(|state: &mut Kosmos| &mut state.features.get_mut::<FolderBrowser>().typed)
        .on_submit(go_typed)
        .with(|field| field.spellcheck(false).width(None))
        .build(design)
        .w_full();
    let error = browser.error.as_deref().map(|error| text(error.to_owned()).font(theme.text.sm).color(theme.destructive_foreground).role("alert"));
    col().key("folder-browser-body").w_full().gap(space(4.0)).child(path).child(folder_list(browser.listing.as_ref(), design)).children(error).on_mount(go_where_left)
}

fn folder_list(listing: Option<&FolderListing>, design: &Design) -> El {
    let theme = &design.theme;
    let up = listing.and_then(|listing| listing.parent.as_deref()).map(|parent| folder_row("folder-up".to_owned(), &icons::CORNER_LEFT_UP, "Up", parent, true, design));
    let folders = listing.into_iter().flat_map(|listing| &listing.folders).map(|folder| folder_row(keyed("folder", &folder.path), &icons::FOLDER, &folder.name, &folder.path, false, design));
    let empty = listing.is_some_and(|listing| listing.folders.is_empty()).then(|| row().px(space(2.0)).py(space(1.5)).child(text("No folders in here.").font(theme.text.sm).color(theme.muted_foreground)));
    let rows = col().w_full().children(up).children(folders).children(empty);
    let list = col().key("folder-list").role("list").w_full().h(LIST_HEIGHT).padding(space(1.0)).radius(theme.radius.lg).scroll(ScrollSpec::default()).child(rows);
    depth::well(list, theme)
}

fn folder_row(key: String, glyph: &'static Icon, name: &str, path: &str, quiet: bool, design: &Design) -> El {
    let theme = &design.theme;
    let path = path.to_owned();
    let label = text(name.to_owned()).font(theme.text.sm).color(if quiet { theme.muted_foreground } else { theme.foreground }).truncate();
    row()
        .key(key)
        .w_full()
        .h(space(8.0))
        .center_y()
        .gap(space(2.0))
        .px(space(2.0))
        .radius(theme.radius.md)
        .fill(Color::TRANSPARENT)
        .hover_fill(theme.muted)
        .focus_ring(2.0, -2.0, theme.ring)
        .child(icon(glyph, ICON).color(theme.muted_foreground))
        .child(label)
        .on_press(move |state: &mut Kosmos| go(state, Some(path.clone())))
}
