//! Messages waiting for the running turn to end, shown as the bubbles they'll become.

use kosmos_app::Kosmos;
use kosmos_app::stores::chat;
use kosmos_contracts::QueuedMessage;
use kosmos_design::spacing::space;
use kosmos_design::{Design, icons};
use rune::{El, Tx, col, row, text};

use crate::chat_layout::relaxed;
use crate::composer_actions::edit_queued;
use crate::quiet_action::{quiet_action, quiet_icon_action};
use crate::view_state::thread_view_state_mut;

/// More queued messages than this fold down to the first few.
const QUEUE_FOLDS_ABOVE: usize = 3;
const FOLDED_QUEUE: usize = 2;
const SHOWN_LINES: usize = 4;
const MESSAGE_SHARE: f32 = 0.8;

/// How many of `queued` messages show while the rest are folded away; None when all do.
pub fn folded_count(queued: usize, show_all: bool) -> Option<usize> {
    (queued > QUEUE_FOLDS_ABOVE && !show_all).then_some(FOLDED_QUEUE)
}

fn said(message: &QueuedMessage) -> String {
    if !message.text.is_empty() {
        return message.text.clone();
    }
    message.attachments.iter().map(|attachment| attachment.name.as_str()).collect::<Vec<_>>().join(", ")
}

fn queued_actions(thread_id: &str, message: &QueuedMessage, design: &Design) -> El {
    let theme = &design.theme;
    let key = |action: &str| format!("{thread_id}/queued/{}/{action}", message.id);
    let on = |thread: &str, id: &str| (thread.to_owned(), id.to_owned());
    let (thread, id) = on(thread_id, &message.id);
    let send_now = quiet_action(key("send-now"), "Send now", move |state: &mut Kosmos| chat::send_now(state, &thread, &id), &design.theme);
    let (thread, id) = on(thread_id, &message.id);
    let edit = quiet_action(key("edit"), "Edit", move |state: &mut Kosmos, tx: &mut Tx| edit_queued(state, tx, &thread, &id), &design.theme);
    let (thread, id) = on(thread_id, &message.id);
    let remove = quiet_icon_action(key("remove"), &icons::X, "Remove queued message", false, move |state: &mut Kosmos| chat::unqueue(state, &thread, &id), &design.theme);
    let label = text("Queued").font(theme.text.xs).color(theme.faint_foreground);
    row().center_y().gap(space(1.0)).child(row().px(space(1.0)).child(label)).child(send_now).child(edit).child(remove)
}

fn queued_message(thread_id: &str, message: &QueuedMessage, width: f32, design: &Design) -> El {
    let theme = &design.theme;
    let words = text(said(message)).font(relaxed(theme.text.sm)).color(theme.muted_foreground).wrap_anywhere().max_lines(SHOWN_LINES);
    let bubble = col().max_w(width * MESSAGE_SHARE).px(space(4.0)).py(space(2.0)).radius(theme.radius.xxl).border(1.0, theme.border).border_dash(4.0, 3.0).child(words);
    col().items_end().gap(space(1.0)).role("listitem").child(bubble).child(queued_actions(thread_id, message, design))
}

fn show_all(thread_id: String) -> impl Fn(&mut Kosmos) {
    move |state| thread_view_state_mut(state, &thread_id).show_all_queued = true
}

/// `width` is the reading column's, which a message takes a share of.
pub fn queued_messages(thread_id: &str, queued: &[QueuedMessage], shows_all: bool, width: f32, design: &Design) -> Option<El> {
    if queued.is_empty() {
        return None;
    }
    let folded = folded_count(queued.len(), shows_all);
    let shown = queued.iter().take(folded.unwrap_or(queued.len())).map(|message| queued_message(thread_id, message, width, design));
    let unfold = folded.map(|_| quiet_action(format!("{thread_id}/queued/show-all"), &format!("Show all {} queued", queued.len()), show_all(thread_id.to_owned()), &design.theme));
    Some(col().w_full().items_end().gap(space(1.5)).role("list").children(shown).children(unfold))
}
