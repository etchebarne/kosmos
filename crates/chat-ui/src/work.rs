//! A run of the agent's work: alone it's its own row, together it's one line that opens to the list.

use kosmos_app::Kosmos;
use kosmos_contracts::{ReasoningItem, ToolItem, ToolKind, ToolStatus};
use kosmos_design::components::Disclosure;
use kosmos_design::conversation::shimmer_text;
use kosmos_design::spacing::{ICON_SM, space};
use kosmos_design::{Theme, depth, icons};
use rune::{Color, El, Icon, ScrollSpec, Tx, col, icon, row, text};

use crate::chat_layout::code_text;
use crate::conversation_scope::Scope;
use crate::diff_view::{change_count, diff_view};
use crate::markdown::{markdown, markdown_style};
use crate::picture_view::{asking, picture, unasked};
use crate::timeline::WorkEntry;
use crate::work_presentation::{reasoning_headline, reasoning_preview, tool_failed, tool_label, work_summary};

/// Thinking and output taller than these scroll inside their own box.
const REASONING_HEIGHT: f32 = 384.0;
const OUTPUT_HEIGHT: f32 = 320.0;
/// A line still being run shimmers, and only its start is worth the sweep.
const LIVE_LABEL_LENGTH: usize = 120;

fn tool_icon(kind: ToolKind) -> &'static Icon {
    match kind {
        ToolKind::Command => &icons::TERMINAL,
        ToolKind::Read => &icons::FILE_TEXT,
        ToolKind::Edit => &icons::FILE_PEN,
        ToolKind::Search => &icons::SEARCH,
        ToolKind::Fetch => &icons::GLOBE,
        ToolKind::Agent => &icons::BOT,
        ToolKind::Mcp => &icons::PLUG,
        ToolKind::Other => &icons::WRENCH,
    }
}

/// What a row opens to, set off from it by a line down its side.
fn details(theme: &Theme, shown: El) -> El {
    let lined = shown.w_full().pl(space(4.0)).border_sides([0.0, 0.0, 0.0, 1.0], theme.border);
    col().w_full().pt(space(1.0)).pb(space(2.0)).pl(space(1.5)).child(lined)
}

fn set_row_open(thread_id: String, row_id: String, open: bool) -> impl Fn(&mut Kosmos, &mut Tx) {
    move |state, tx| {
        tx.keep_on_screen(format!("{thread_id}/{row_id}-trigger"));
        state.timeline_views.set_open(&thread_id, &row_id, open);
    }
}

/// A row of the conversation that opens: `summary` always, `content` while open, remembered per thread.
pub fn opening_row(scope: &Scope, row_id: &str, default_open: bool, summary: El, content: impl FnOnce() -> El) -> El {
    let open = scope.state.timeline_views.is_open(scope.thread_id(), row_id, default_open);
    let row = Disclosure::new(format!("{}/{row_id}", scope.thread_id()), open).summary_with(move |_| summary);
    let row = if open { row.content(content()) } else { row };
    row.on_toggle_tx(set_row_open(scope.thread_id().to_owned(), row_id.to_owned(), !open)).build(scope.design)
}

fn summary_line() -> El {
    row().min_w(0.0).shrink().center_y().gap(space(2.0))
}

fn quiet_icon(glyph: &'static Icon, theme: &Theme) -> El {
    icon(glyph, ICON_SM).color(theme.muted_foreground).group_color(theme.foreground)
}

fn quiet_words(words: impl Into<String>, theme: &Theme) -> El {
    text(words).font(theme.text.sm).color(theme.muted_foreground).group_color(theme.foreground).truncate()
}

fn failed_mark(theme: &Theme) -> El {
    icon(&icons::X, ICON_SM).color(theme.destructive_foreground).label("Failed")
}

pub fn work_group(scope: &Scope, id: &str, entries: &[WorkEntry], live: bool) -> El {
    let theme = scope.theme();
    if let [entry] = entries {
        return work_entry_row(scope, entry);
    }
    let summary = match entries.last().filter(|_| live) {
        Some(newest) => entry_summary(scope, newest),
        None => group_summary(entries, theme),
    };
    opening_row(scope, id, false, summary, || details(theme, col().children(entries.iter().map(|entry| work_entry_row(scope, entry)))))
}

fn group_summary(entries: &[WorkEntry], theme: &Theme) -> El {
    let newest_failed = entries.iter().rev().find_map(WorkEntry::tool).is_some_and(tool_failed);
    summary_line().child(quiet_icon(&icons::HAMMER, theme)).child(quiet_words(work_summary(entries), theme)).children(newest_failed.then(|| failed_mark(theme)))
}

fn work_entry_row(scope: &Scope, entry: &WorkEntry) -> El {
    match entry {
        WorkEntry::Reasoning(item) => reasoning_row(scope, item),
        WorkEntry::Tool(item) => tool_row(scope, item),
    }
}

fn entry_summary(scope: &Scope, entry: &WorkEntry) -> El {
    match entry {
        WorkEntry::Reasoning(item) => reasoning_summary(item, scope.theme()),
        WorkEntry::Tool(item) => tool_summary(scope, item),
    }
}

/// The agent's thinking: a line of it, opening to all of it.
fn reasoning_row(scope: &Scope, item: &ReasoningItem) -> El {
    let theme = scope.theme();
    let thinking = || {
        let style = markdown_style(scope.design, theme.muted_foreground);
        let words = markdown(format!("{}/{}/text", scope.thread_id(), item.id), &item.text, item.streaming, style, &scope.look);
        details(theme, col().child(words)).max_h(REASONING_HEIGHT).scroll(ScrollSpec::default())
    };
    opening_row(scope, &item.id, false, reasoning_summary(item, theme), thinking)
}

fn live_words(label: &str, style: rune::TextStyle, theme: &Theme) -> El {
    let start: String = label.chars().take(LIVE_LABEL_LENGTH).collect();
    row().min_w(0.0).shrink().clip_x().child(shimmer_text(&start, style, theme))
}

fn reasoning_summary(item: &ReasoningItem, theme: &Theme) -> El {
    let line = match item.streaming {
        true => live_words(Some(reasoning_headline(&item.text)).filter(|headline| !headline.is_empty()).as_deref().unwrap_or("Thinking"), theme.text.sm, theme),
        false => quiet_words(reasoning_preview(&item.text), theme),
    };
    summary_line().child(quiet_icon(&icons::BRAIN, theme)).child(line)
}

fn has_details(scope: &Scope, item: &ToolItem) -> bool {
    item.input.is_some() || !item.images.is_empty() || item.output.as_deref().is_some_and(|output| !output.is_empty()) || !item.diffs.is_empty() || !scope.calls(&item.id).is_empty()
}

/// One thing the agent did: a line saying what, opening to how it went.
fn tool_row(scope: &Scope, item: &ToolItem) -> El {
    let summary = tool_summary(scope, item);
    if !has_details(scope, item) {
        return row().w_full().min_w(0.0).center_y().py(space(1.0)).child(summary);
    }
    opening_row(scope, &item.id, false, summary, || tool_details(scope, item))
}

fn tool_details(scope: &Scope, item: &ToolItem) -> El {
    let theme = scope.theme();
    let key = |part: &str| format!("{}/{}/{part}", scope.thread_id(), item.id);
    let input = item.input.as_deref().map(|input| output(key("input"), input, theme.muted_foreground, theme));
    let diffs = item.diffs.iter().enumerate().map(|(index, diff)| diff_view(key(&format!("diff-{index}")), diff, scope.design));
    let calls = scope.calls(&item.id).into_iter().map(|call| tool_row(scope, call));
    let ink = if tool_failed(item) { theme.destructive_foreground } else { theme.muted_foreground };
    let said = item.output.as_deref().filter(|said| !said.is_empty()).map(|said| output(key("output"), said, ink, theme));
    let drawn = item.images.iter().filter_map(|source| Some((source, scope.look.pictures.drawn(source)?)));
    let pictures = drawn.map(|(source, image)| picture(image, "Picture from the tool", scope.thread_id(), source, theme));
    let asks = asking(&key("pictures"), scope.thread_id(), unasked(&scope.look.pictures, &item.images));
    let exit = item.exit_code.filter(|code| *code != 0.0).map(|code| text(format!("exit {code}")).font(theme.text.xs).color(theme.faint_foreground));
    details(theme, col().gap(space(2.0)).children(input).children(diffs).children(calls).children(said).children(pictures).children(exit).children(asks))
}

fn tool_words(scope: &Scope, item: &ToolItem) -> El {
    let theme = scope.theme();
    let label = tool_label(item, &scope.chat.cwd);
    let style = if item.tool == ToolKind::Command { theme.text.mono } else { theme.text.sm };
    match item.status {
        ToolStatus::Running => live_words(&label, style, theme),
        ToolStatus::Declined => quiet_words(label.as_str(), theme).font(style).strike(0, label.len(), None),
        _ => quiet_words(label, theme).font(style),
    }
}

fn tool_summary(scope: &Scope, item: &ToolItem) -> El {
    let theme = scope.theme();
    let changes = if item.tool == ToolKind::Edit { change_count(&item.diffs, theme) } else { None };
    let failed = (item.status != ToolStatus::Running && tool_failed(item)).then(|| failed_mark(theme));
    summary_line().child(quiet_icon(tool_icon(item.tool), theme)).child(tool_words(scope, item)).children(changes).children(failed)
}

fn output(key: String, said: &str, ink: Color, theme: &Theme) -> El {
    let words = text(said).font(code_text(theme)).color(ink).wrap_anywhere().selectable(true);
    depth::well(col().key(key).w_full().max_h(OUTPUT_HEIGHT).px(space(2.5)).py(space(1.5)).radius(theme.radius.md), theme).scroll(ScrollSpec::default()).child(words)
}
