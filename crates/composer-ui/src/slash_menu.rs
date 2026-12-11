//! The commands that come up while one is typed at the start of a message. The list takes no
//! focus: typing stays in the editor, which hands it the keys that are the list's.

use std::rc::Rc;

use kosmos_app::Kosmos;
use kosmos_contracts::SlashCommand;
use kosmos_design::Design;
use kosmos_design::spacing::space;
use kosmos_design::typography::medium;
use rune::{Align, Cx, El, Key, KeyEvent, Side, Transition, Tx, row, text};
use rune_kit::{PopupItem, PopupList};

use crate::slash_commands::{command_text, match_commands};
use crate::told::{Told, offered_commands};
use crate::view_state::{commit, part_key, synced, typed_command, view, view_mut};

/// The widest the list gets before the composer's own width is known.
const FALLBACK_WIDTH: f32 = 480.0;
const MAX_HEIGHT: f32 = space(72.0);

/// What is being typed, when the list is up for it.
fn open_query(state: &Kosmos, told: &Told) -> Option<String> {
    let view = view(state, &told.draft_key).filter(|view| !view.slash_dismissed)?;
    let query = typed_command(&view.edit)?;
    (!offered_commands(state, told).is_empty()).then_some(query)
}

/// True when the key is the list's: moving through it, choosing, or closing it. A command typed out
/// in full is ready to send, so Enter on one is left to the composer instead of being taken twice.
pub(crate) fn takes(state: &Kosmos, told: &Told, event: &KeyEvent) -> bool {
    let Some(query) = open_query(state, told) else { return false };
    !(event.key == Key::Enter && offered_commands(state, told).iter().any(|command| command.name == query))
}

/// While the list is up, its keys are taken and every other key stays the editor's.
pub(crate) fn key_down(state: &mut Kosmos, tx: &mut Tx, told: &Told, event: &KeyEvent) -> bool {
    match event.key {
        Key::Up => step(state, told, false),
        Key::Down => step(state, told, true),
        Key::Tab | Key::Enter => choose_active(state, tx, told),
        Key::Escape => view_mut(state, &told.draft_key).slash_dismissed = true,
        _ => return false,
    }
    true
}

fn matches<'a>(state: &'a Kosmos, told: &Told) -> Vec<&'a SlashCommand> {
    let query = open_query(state, told).unwrap_or_default();
    match_commands(offered_commands(state, told), &query)
}

/// Moves the highlight, wrapping round the ends.
fn step(state: &mut Kosmos, told: &Told, forward: bool) {
    let count = matches(state, told).len();
    if count == 0 {
        return;
    }
    let view = view_mut(state, &told.draft_key);
    let active = view.slash_active.min(count - 1);
    view.slash_active = if forward { (active + 1) % count } else { (active + count - 1) % count };
}

fn choose_active(state: &mut Kosmos, tx: &mut Tx, told: &Told) {
    let active = view(state, &told.draft_key).map_or(0, |view| view.slash_active);
    if let Some(command) = matches(state, told).get(active).copied().cloned() {
        choose(state, tx, &told.draft_key, &command);
    }
}

/// Writes the command over what was typed of it, as the text it is.
fn choose(state: &mut Kosmos, tx: &mut Tx, draft_key: &str, command: &SlashCommand) {
    let edit = &mut synced(state, draft_key).edit;
    let (_, caret) = edit.range();
    edit.set_selection(0, caret);
    edit.insert(&command_text(command));
    commit(state, tx, draft_key);
}

/// The list, floating above the composer at its full width while a command is being typed.
pub(crate) fn slash_menu(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>, told: &Rc<Told>, anchor: &str) {
    if open_query(state, told).is_none() {
        return;
    }
    let commands = matches(state, told);
    let active = view(state, &told.draft_key).map_or(0, |view| view.slash_active).min(commands.len().saturating_sub(1));
    let width = cx.layout_size(anchor).map_or(FALLBACK_WIDTH, |[width, _]| width);
    let (chosen, closed, hovered) = (Rc::clone(told), Rc::clone(told), Rc::clone(told));
    PopupList::<Kosmos>::new(part_key("commands", &told.draft_key), anchor)
        .anchored(anchor, Side::Top, Align::Start, space(2.0))
        .open(true)
        .width(width)
        .max_height(MAX_HEIGHT)
        .padding(space(1.0))
        .label("Commands")
        .empty_message("No matching command")
        .items(commands.iter().map(|command| command_row(command, design)))
        .active((!commands.is_empty()).then_some(active))
        .on_active(move |state: &mut Kosmos, index| view_mut(state, &hovered.draft_key).slash_active = index)
        .on_choose(move |state: &mut Kosmos, name, tx| choose_named(state, tx, &chosen, name))
        .on_close(move |state: &mut Kosmos| view_mut(state, &closed.draft_key).slash_dismissed = true)
        .non_blocking_dismiss(true)
        .build(&design.kit, layer);
    // Typing summons it, many times a day: it is there with the keystroke, and gone with the next.
    if let Some(surface) = layer.pop() {
        layer.push(surface.transition(Transition::none()));
    }
}

fn choose_named(state: &mut Kosmos, tx: &mut Tx, told: &Told, name: &str) {
    if let Some(command) = matches(state, told).into_iter().find(|command| command.name == name).cloned() {
        choose(state, tx, &told.draft_key, &command);
    }
}

fn command_row(command: &SlashCommand, design: &Design) -> PopupItem {
    let theme = &design.theme;
    let name = text(format!("/{}", command.name)).font(medium(theme.text.sm)).color(theme.foreground);
    let hint = (!command.argument_hint.is_empty()).then(|| text(&command.argument_hint).font(theme.text.xs).color(theme.faint_foreground).max_w(space(40.0)).truncate());
    let description = text(&command.description).font(theme.text.sm).color(theme.muted_foreground).grow(1.0).truncate();
    let label = row().gap(space(2.0)).items_baseline().child(name).children(hint).child(description);
    PopupItem::new(&command.name, format!("/{}", command.name)).label_with(label)
}
