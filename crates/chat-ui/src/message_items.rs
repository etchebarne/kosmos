//! What is said in a conversation: the user's messages, the agent's replies, its plan, and the
//! lines that mark what happened to the thread.

use std::rc::Rc;
use std::time::Duration;

use kosmos_app::attachment_reference::is_image;
use kosmos_app::{Kosmos, Timer};
use kosmos_contracts::{AssistantItem, ChatAttachment, CompactionItem, CompactionStatus, NoticeItem, NoticeLevel, PlanEntry, PlanEntryStatus, PlanItem};
use kosmos_design::components::spinner::sized_spinner;
use kosmos_design::conversation::{fade_out_bottom, shimmer_text};
use kosmos_design::corners::FULL;
use kosmos_design::mixing::fade;
use kosmos_design::spacing::{ICON_SM, ICON_XS, space};
use kosmos_design::{Design, icons};
use rune::{Color, El, Tx, col, el, icon, rich, row, text};
use rune_kit::MarkdownStyle;

use crate::chat_layout::relaxed;
use crate::chat_presentation::{compaction_label, format_timestamp};
use crate::inline_attachment::{ShownPrompt, shown_prompt};
use crate::markdown::markdown;
use crate::quiet_action::{quiet_action, quiet_icon_action};
use crate::view_state::{ChatViews, chat_views};

/// A message taller than twice this folds to it, so one long paste doesn't bury the thread.
const FOLDED_HEIGHT: f32 = 176.0;
/// How much of its column a message may take.
const MESSAGE_SHARE: f32 = 0.8;
const COPIED: Duration = Duration::from_millis(1000);

/// What a message's copy button copies, read when it's pressed so no row carries its text twice.
pub type CopySource = Rc<dyn Fn(&Kosmos) -> Option<String>>;

/// What every message is drawn with.
pub struct MessageLook<'a> {
    pub design: &'a Design,
    pub views: Option<&'a ChatViews>,
    pub now: f64,
    /// The reading column's inner width, which a message's own width is a share of.
    pub column_width: f32,
}

impl<'a> MessageLook<'a> {
    pub fn of(state: &'a Kosmos, design: &'a Design, now: f64, column_width: f32) -> Self {
        MessageLook { design, views: chat_views(state), now, column_width }
    }

    fn is_expanded(&self, key: &str) -> bool {
        self.views.is_some_and(|views| views.expanded_messages.contains(key))
    }

    fn just_copied(&self, key: &str) -> bool {
        self.views.is_some_and(|views| views.copied.as_deref() == Some(key))
    }
}

/// What the user said, as it is shown.
pub struct UserMessage<'a> {
    /// Unique among everything on screen: the thread and the message.
    pub key: String,
    pub text: &'a str,
    pub attachments: &'a [ChatAttachment],
    /// Unix ms; 0 when nothing says.
    pub at: f64,
    pub steer: bool,
    /// A steer the agent hasn't read yet.
    pub unread: bool,
    pub copy: CopySource,
}

/// What the user said, set to the right like their side of any conversation.
pub fn user_message(message: UserMessage, look: &MessageLook) -> El {
    let shown = shown_prompt(message.text, message.attachments);
    let chips = (!shown.loose.is_empty()).then(|| loose_attachments(&shown.loose, look));
    let bubble = (!message.text.is_empty()).then(|| user_bubble(&message.key, &shown, look));
    let badge = (message.unread || message.steer).then(|| steer_badge(message.unread, look.design));
    let actions = message_actions(&message.key, !message.text.is_empty(), message.at, message.copy, look);
    let foot = row().center_y().justify_end().gap(space(1.5)).children(badge).child(actions);
    col().w_full().items_end().gap(space(1.5)).hover_group().children(chips).children(bubble).child(foot)
}

fn message_width(look: &MessageLook) -> f32 {
    look.column_width * MESSAGE_SHARE
}

fn loose_attachments(loose: &[&ChatAttachment], look: &MessageLook) -> El {
    let chips = loose.iter().map(|attachment| attachment_chip(attachment, look.design));
    row().max_w(message_width(look)).flex_wrap().justify_end().gap(space(1.5)).children(chips)
}

/// Marks a message that went into a turn already running; always in view, unlike the actions beside it.
fn steer_badge(unread: bool, design: &Design) -> El {
    let theme = &design.theme;
    let label = if unread { shimmer_text("Steer · waiting to be read", theme.text.xs, theme) } else { text("Steer").font(theme.text.xs).color(theme.faint_foreground) };
    row().h(space(5.0)).center_y().gap(space(1.0)).child(icon(&icons::CORNER_DOWN_RIGHT, ICON_XS).color(theme.faint_foreground)).child(label)
}

fn bubble_text(shown: &ShownPrompt, look: &MessageLook) -> El {
    let theme = &look.design.theme;
    let spans = shown.inline.iter().map(|attachment| attachment.span()).collect();
    let pills = shown.inline.iter().map(|attachment| attachment.pill(theme));
    rich(shown.text.as_str(), spans).pills(pills).font(relaxed(theme.text.sm)).color(theme.secondary_foreground).wrap_anywhere().selectable(true)
}

/// Whether the message is tall enough to fold. Only a long one is measured.
fn is_foldable(shown: &ShownPrompt, width: f32, look: &MessageLook) -> bool {
    let style = relaxed(look.design.theme.text.sm);
    let lines_to_fold = (FOLDED_HEIGHT * 2.0 / style.line_height).floor() as usize;
    let could_reach = shown.text.lines().count() >= lines_to_fold || shown.text.len() >= lines_to_fold * 24;
    could_reach && rune::text::measure(&shown.text, &[], style, Some(width)).1 + space(5.0) >= FOLDED_HEIGHT * 2.0
}

fn toggle_expanded(key: String) -> impl Fn(&mut Kosmos) {
    move |state| {
        let expanded = &mut state.features.get_mut::<ChatViews>().expanded_messages;
        if !expanded.remove(&key) {
            expanded.insert(key.clone());
        }
    }
}

fn user_bubble(key: &str, shown: &ShownPrompt, look: &MessageLook) -> El {
    let theme = &look.design.theme;
    let width = message_width(look);
    let foldable = is_foldable(shown, width - space(8.0), look);
    let expanded = look.is_expanded(key);
    let body = col().max_w(width).px(space(4.0)).py(space(2.5)).radius(theme.radius.xxl).fill(theme.secondary).child(bubble_text(shown, look));
    let body = if foldable && !expanded { fade_out_bottom(body.max_h(FOLDED_HEIGHT).clip_rounded(theme.radius.xxl), FOLDED_HEIGHT) } else { body };
    let label = if expanded { "Show less" } else { "Show full message" };
    let unfold = foldable.then(|| quiet_action(format!("{key}/unfold"), label, toggle_expanded(key.to_owned()), look.design).expanded(expanded));
    col().items_end().gap(space(1.0)).child(body).children(unfold)
}

/// A reply the agent wrote, with its copy and time line when it's the turn's last word.
pub fn assistant_message(key: String, item: &AssistantItem, last_word: bool, style: MarkdownStyle, copy: CopySource, look: &MessageLook) -> El {
    let theme = &look.design.theme;
    let empty = !item.streaming && item.text.trim().is_empty();
    let body = if empty { text("(empty response)").font(theme.text.sm).color(theme.faint_foreground) } else { markdown(format!("{key}/text"), &item.text, item.streaming, style, look.design) };
    let actions = (last_word && !empty).then(|| message_actions(&key, true, item.created_at, copy, look));
    col().w_full().gap(space(1.5)).hover_group().child(body).children(actions)
}

/// Copy and when, out of the way until the message is pointed at; it keeps its height so nothing moves.
fn message_actions(key: &str, has_text: bool, at: f64, copy: CopySource, look: &MessageLook) -> El {
    let theme = &look.design.theme;
    let time = (at > 0.0).then(|| text(format_timestamp(at, look.now)).font(theme.text.xs).color(theme.faint_foreground));
    let button = has_text.then(|| copy_button(key, copy, look));
    row().h(space(5.0)).center_y().gap(space(1.5)).group_opacity(0.0, 1.0).children(time).children(button)
}

fn forget_copied(state: &mut Kosmos, _tx: &mut Tx) {
    state.features.get_mut::<ChatViews>().copied = None;
}

fn copy_message(key: String, copy: CopySource) -> impl Fn(&mut Kosmos, &mut Tx) {
    move |state, tx| {
        let Some(text) = copy(state) else { return };
        tx.copy(text);
        state.features.get_mut::<ChatViews>().copied = Some(key.clone());
        state.timers.arm(Timer::CopiedMessage, COPIED, forget_copied, tx);
    }
}

fn copy_button(key: &str, copy: CopySource, look: &MessageLook) -> El {
    let copied = look.just_copied(key);
    let (glyph, name) = if copied { (&icons::CHECK, "Copied") } else { (&icons::COPY, "Copy message") };
    quiet_icon_action(format!("{key}/copy"), glyph, name, copied, copy_message(key.to_owned(), copy), look.design)
}

pub fn attachment_chip(attachment: &ChatAttachment, design: &Design) -> El {
    let theme = &design.theme;
    let glyph = if is_image(&attachment.media_type) { &icons::IMAGE } else { &icons::FILE_TEXT };
    let name = text(attachment.name.as_str()).font(theme.text.xs).color(theme.muted_foreground).truncate();
    let chip = row().h(space(7.0)).max_w(space(56.0)).center_y().gap(space(1.5)).px(space(2.0)).radius(theme.radius.md).border(1.0, theme.border);
    chip.child(icon(glyph, ICON_SM).color(theme.muted_foreground)).child(name)
}

/// The agent's own to-do list for the task.
pub fn plan(item: &PlanItem, design: &Design) -> El {
    let theme = &design.theme;
    let entries = item.entries.iter().map(|entry| plan_entry(entry, design));
    col().w_full().gap(space(1.5)).px(space(3.5)).py(space(3.0)).radius(theme.radius.xl).border(1.0, theme.border).children(entries)
}

fn plan_mark(status: PlanEntryStatus, design: &Design) -> El {
    let theme = &design.theme;
    match status {
        PlanEntryStatus::Completed => icon(&icons::CHECK, ICON_SM).color(theme.muted_foreground).label("Done"),
        PlanEntryStatus::InProgress => sized_spinner("In progress", ICON_SM, design),
        PlanEntryStatus::Pending => el().size(space(3.0), space(3.0)).radius(FULL).border(1.0, theme.input).role("img").label("To do"),
    }
}

fn plan_entry(entry: &PlanEntry, design: &Design) -> El {
    let theme = &design.theme;
    let ink = if entry.status == PlanEntryStatus::InProgress { theme.foreground } else { theme.muted_foreground };
    let words = text(entry.text.as_str()).font(theme.text.sm).color(ink).wrap().shrink();
    let words = if entry.status == PlanEntryStatus::Completed { words.strike(0, entry.text.len(), None) } else { words };
    let mark = row().h(space(5.0)).w(ICON_SM).center().child(plan_mark(entry.status, design));
    row().w_full().items_start().gap(space(2.5)).child(mark).child(words)
}

/// Something that happened to the conversation: a line across it, red when it's a failure.
pub fn notice(item: &NoticeItem, design: &Design) -> El {
    let theme = &design.theme;
    if item.level != NoticeLevel::Error {
        return divider(text(item.text.as_str()).font(theme.text.xs).color(theme.faint_foreground).wrap().shrink(), design);
    }
    let words = text(item.text.as_str()).font(theme.text.sm).color(theme.destructive_foreground).wrap_anywhere().selectable(true);
    col().w_full().px(space(3.0)).py(space(2.0)).radius(theme.radius.lg).fill(fade(theme.destructive, 0.1)).border(1.0, fade(theme.destructive, 0.3)).child(words)
}

/// The conversation being summarized to make room: a line across it, alive while it's happening.
pub fn compaction(item: &CompactionItem, design: &Design) -> El {
    let theme = &design.theme;
    let label = compaction_label(item);
    let ink = if item.status == CompactionStatus::Failed { theme.destructive_foreground } else { theme.faint_foreground };
    let words = match item.status {
        CompactionStatus::Running => shimmer_text(&label, theme.text.xs, theme),
        _ => text(label).font(theme.text.xs).color(ink).wrap().shrink(),
    };
    divider(words, design)
}

fn divider(words: El, design: &Design) -> El {
    let line = |color: Color| el().h(1.0).grow(1.0).fill(color);
    row().w_full().center_y().gap(space(3.0)).child(line(design.theme.border)).child(words).child(line(design.theme.border))
}
