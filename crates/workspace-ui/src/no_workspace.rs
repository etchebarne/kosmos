use kosmos_app::Kosmos;
use kosmos_contracts::ThreadProject;
use kosmos_design::components::{Button, ButtonVariant};
use kosmos_design::spacing::space;
use kosmos_design::typography::medium;
use kosmos_design::{Design, brand, icons};
use rune::{Color, El, col, row, text};

use crate::element_key::keyed;
use crate::folder_suggestions::suggested_folders;
use crate::open_folder::{open_workspace, pick_workspace};

const SUGGESTIONS_WIDTH: f32 = 288.0;

/// With no workspace open: open a folder, or one the agents have worked in lately.
pub fn no_workspace(state: &Kosmos, design: &Design) -> El {
    let theme = &design.theme;
    let suggestions = suggested_folders(state.threads.snapshot.threads.iter().map(|thread| thread.project.as_ref()), &[]);
    let title = text("Open a folder to start working").font(medium(theme.text.title)).color(theme.foreground).role("heading");
    let open = Button::new("Open folder…").key("open-folder-start").leading(&icons::FOLDER_OPEN).variant(ButtonVariant::Secondary).on_press(pick_workspace).build(design);
    col()
        .key("no-workspace")
        .w_full()
        .grow(1.0)
        .center()
        .gap(space(8.0))
        .pb(space(16.0))
        .child(brand::kosmos_mark(space(16.0)).color(theme.faint_foreground))
        .child(col().center().gap(space(3.0)).child(title).child(open))
        .children((!suggestions.is_empty()).then(|| suggested(&suggestions, design)))
}

fn suggested(folders: &[&ThreadProject], design: &Design) -> El {
    let theme = &design.theme;
    let heading = text("Where your agents worked lately").font(theme.text.xs).color(theme.muted_foreground);
    let rows = folders.iter().map(|folder| suggestion(folder, design));
    col().key("suggested-folders").w(SUGGESTIONS_WIDTH).gap(space(1.0)).child(row().px(space(2.5)).child(heading)).children(rows)
}

fn suggestion(folder: &ThreadProject, design: &Design) -> El {
    let theme = &design.theme;
    let path = folder.path.clone();
    row()
        .key(keyed("suggested", &folder.path))
        .w_full()
        .h(space(8.0))
        .center_y()
        .px(space(2.5))
        .radius(theme.radius.md)
        .fill(Color::TRANSPARENT)
        .hover_fill(theme.accent)
        .focus_ring(2.0, 0.0, theme.ring)
        .child(text(folder.name.clone()).font(theme.text.sm).color(theme.foreground).truncate())
        .on_press(move |state: &mut Kosmos| open_workspace(state, path.clone()))
}
