//! The message as it's written: text, with each attachment a coloured word where it was put.

use std::collections::HashMap;
use std::rc::Rc;

use kosmos_app::Kosmos;
use kosmos_app::attachment_reference::ReferenceKind;
use kosmos_design::spacing::space;
use kosmos_design::{Design, Theme, icons};
use rune::{ClipboardContent, Color, El, KeyEvent, PillStyle, Pixels, TextStyle, Tx, col, edit_access};
use rune_kit::{Kit, Palette, TextArea, TextAreaMetrics};

use crate::attachment_intake::{attach, clipboard_attachments};
use crate::keyboard::key_down;
use crate::previews;
use crate::prompt_editor::pill_reference;
use crate::told::Told;
use crate::view_state::{commit, editor_key, shown_editor, synced};

/// The most lines shown before the text scrolls inside the composer.
const MAX_LINES: usize = 8;
const MIN_HEIGHT: f32 = space(12.0);
const LINE_HEIGHT: f32 = 22.75;

pub(crate) fn prompt_field(state: &Kosmos, design: &Design, told: &Rc<Told>, placeholder: String) -> El {
    let theme = &design.theme;
    let (edited, changed, keyed, pasted) = (Rc::clone(told), Rc::clone(told), Rc::clone(told), Rc::clone(told));
    let area = TextArea::new(&shown_editor(state, &told.draft_key))
        .plain()
        .width(None)
        .auto_grow(1, MAX_LINES)
        .placeholder(placeholder)
        .label("Message")
        .pill_style(pill_style(theme))
        .pill_image(pill_images(state, told))
        .on_edit(edit_access(move |state: &mut Kosmos| &mut synced(state, &edited.draft_key).edit))
        .on_change(move |state: &mut Kosmos, tx: &mut Tx| commit(state, tx, &changed.draft_key))
        .on_key_preview(move |state: &mut Kosmos, event: &KeyEvent, tx: &mut Tx| key_down(state, event, tx, &keyed))
        .on_input_paste(move |state: &mut Kosmos, content: &ClipboardContent, tx: &mut Tx| take_paste(state, tx, &pasted.draft_key, content))
        .build(&editor_kit(design))
        .key(editor_key(&told.draft_key));
    col().min_h(MIN_HEIGHT).px(space(4.0)).pt(space(3.5)).pb(space(1.0)).child(area)
}

/// The kit with the composer's own text: the body size on a relaxed line, a faint hint, and no
/// padding, which the composer sets around it.
fn editor_kit(design: &Design) -> Kit {
    let style = TextStyle { ..design.theme.text.sm }.lh(LINE_HEIGHT);
    let mut kit = Kit { c: Palette { text_faint: design.theme.faint_foreground, ..design.kit.c }, ..design.kit.clone() };
    kit.metrics.text_area = Some(TextAreaMetrics { style, padding: 0.0 });
    kit
}

/// Images and other files apart at a glance, each a word in the line rather than a chip on it.
fn pill_style(theme: &Theme) -> impl Fn(&str) -> PillStyle + 'static {
    let (image, file) = (theme.chip_image, theme.chip_file);
    let word = PillStyle::new().bg(Color::TRANSPARENT).pad_x(0.0);
    move |id| match pill_reference(id).map(|reference| reference.kind) {
        Some(ReferenceKind::Image) => word.fg(image).icon(&icons::IMAGE),
        _ => word.fg(file).icon(&icons::FILE_TEXT),
    }
}

/// An attached image stands in for its icon while it is at hand.
fn pill_images(state: &Kosmos, told: &Told) -> impl Fn(&str) -> Option<Pixels> + 'static {
    let attached = state.drafts.get(&told.draft_key).map(|draft| draft.attachments.as_slice()).unwrap_or_default();
    let shown: HashMap<String, Pixels> = attached.iter().filter_map(|attached| Some((attached.attachment.name.clone(), previews::pixels(state, &attached.attachment.path)?.clone()))).collect();
    move |id| shown.get(&pill_reference(id)?.name).cloned()
}

/// True when the paste was taken as attachments, so the editor doesn't paste it as text too.
fn take_paste(state: &mut Kosmos, tx: &mut Tx, draft_key: &str, content: &ClipboardContent) -> bool {
    let files = clipboard_attachments(content);
    let taken = !files.is_empty();
    attach(state, tx, draft_key, files);
    taken
}
