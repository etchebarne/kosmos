//! The shelf above the text: every image as a thumbnail, and any file that isn't in the text (one
//! from a message written before references) as a card with its name and type.

use kosmos_app::Kosmos;
use kosmos_app::attachment_reference::is_image;
use kosmos_app::stores::drafts::{self, DraftAttachment};
use kosmos_design::corners::FULL;
use kosmos_design::spacing::space;
use kosmos_design::{Design, depth, icons};
use rune::{El, SurfaceFit, Tx, col, el, icon, row, text};
use rune_kit::headless;

use crate::previews;
use crate::prompt_editor::remove_references;
use crate::view_state::{commit, part_key, synced};

const TILE: f32 = space(14.0);
const REMOVE_SIZE: f32 = space(5.0);

/// None when nothing is shelved, so the composer keeps no gap for it.
pub(crate) fn attachment_tray(state: &Kosmos, design: &Design, draft_key: &str) -> Option<El> {
    let shelved = state.drafts.get(draft_key)?.shelved_attachments();
    if shelved.is_empty() {
        return None;
    }
    let tiles = shelved.into_iter().map(|attached| tile(state, design, draft_key, attached));
    Some(row().key(part_key("shelf", draft_key)).role("list").flex_wrap().gap(space(2.0)).px(space(3.0)).pt(space(3.0)).children(tiles))
}

fn tile(state: &Kosmos, design: &Design, draft_key: &str, attached: &DraftAttachment) -> El {
    let path = &attached.attachment.path;
    let shown = match (previews::pixels(state, path), &attached.preview_path) {
        (Some(pixels), _) => thumbnail(design).pixels_fit(pixels, SurfaceFit::Fill).role("img").label(&attached.attachment.name),
        (None, Some(local_path)) => loading_thumbnail(design, path, local_path),
        (None, None) => file_card(design, attached),
    };
    el().key(format!("attachment:{path}")).role("listitem").hover_group_focus().child(shown).child(remove_button(design, draft_key, attached))
}

fn thumbnail(design: &Design) -> El {
    let theme = &design.theme;
    el().size(TILE, TILE).radius(theme.radius.lg).fill(theme.muted).border(1.0, theme.border)
}

/// The tile an image fills once it is decoded, which mounting it asks for.
fn loading_thumbnail(design: &Design, path: &str, local_path: &str) -> El {
    let (path, local_path) = (path.to_owned(), local_path.to_owned());
    thumbnail(design).key("loading").on_mount(move |state: &mut Kosmos, tx: &mut Tx| previews::show_file(state, tx, &path, &local_path))
}

fn file_card(design: &Design, attached: &DraftAttachment) -> El {
    let theme = &design.theme;
    let glyph = if is_image(&attached.attachment.media_type) { &icons::IMAGE } else { &icons::FILE_TEXT };
    let badge = row().size(space(10.0), space(10.0)).center().radius(theme.radius.md).fill(theme.muted).child(icon(glyph, space(4.5)).color(theme.muted_foreground));
    let name = text(&attached.attachment.name).font(theme.text.sm).color(theme.foreground).truncate();
    let kind = text(file_kind(&attached.attachment.name)).font(theme.text.xs).color(theme.muted_foreground);
    let card = row().h(TILE).max_w(space(60.0)).center_y().gap(space(2.5)).pl(space(2.0)).pr(space(3.5)).radius(theme.radius.lg);
    depth::well(card, theme).child(badge).child(col().shrink().child(name).child(kind))
}

/// The extension, as people name file types (`PDF`, `PNG`); just `File` without one.
pub(crate) fn file_kind(name: &str) -> String {
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot < name.len() - 1 => name[dot + 1..].to_uppercase(),
        _ => "File".to_owned(),
    }
}

/// Shown while the pointer is on the tile or the button has focus.
fn remove_button(design: &Design, draft_key: &str, attached: &DraftAttachment) -> El {
    let theme = &design.theme;
    let (draft_key, name, path) = (draft_key.to_owned(), attached.attachment.name.clone(), attached.attachment.path.clone());
    let face = row()
        .key("remove")
        .pin(None, Some(-space(1.5)), Some(-space(1.5)), None)
        .size(REMOVE_SIZE, REMOVE_SIZE)
        .center()
        .radius(FULL)
        .fill(theme.popover)
        .border(1.0, theme.border)
        .focus_ring(2.0, 0.0, theme.ring)
        .group_opacity(0.0, 1.0)
        .child(icon(&icons::X, space(3.0)).color(theme.muted_foreground).group_color(theme.foreground));
    headless::Button::new(face)
        .label(format!("Remove {name}"))
        .on_press(move |state: &mut Kosmos, tx: &mut Tx| remove(state, tx, &draft_key, &name, &path))
        .build()
}

fn remove(state: &mut Kosmos, tx: &mut Tx, draft_key: &str, name: &str, path: &str) {
    remove_references(&mut synced(state, draft_key).edit, &[name.to_owned()]);
    commit(state, tx, draft_key);
    drafts::detach(state, tx, draft_key, path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_called_by_its_extension() {
        assert_eq!(file_kind("report.pdf"), "PDF");
        assert_eq!(file_kind("archive.tar.gz"), "GZ");
        assert_eq!(file_kind("Makefile"), "File");
        assert_eq!(file_kind(".env"), "File");
        assert_eq!(file_kind("trailing."), "File");
    }
}
