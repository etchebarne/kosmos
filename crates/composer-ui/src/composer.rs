//! The composer laid out: the shelf, the text, and the footer with what the turn will run with.

use std::path::PathBuf;
use std::rc::Rc;

use kosmos_app::Kosmos;
use kosmos_app::stores::{chat_options, slash_commands};
use kosmos_app::token_count::format_tokens;
use kosmos_contracts::AccessMode;
use kosmos_design::components::{Button, ButtonSize, ButtonVariant};
use kosmos_design::corners::FULL;
use kosmos_design::motion::eased_hover;
use kosmos_design::spacing::space;
use kosmos_design::typography::medium;
use kosmos_design::{Design, depth, icons};
use rune::{Cx, El, FileDialogOptions, Icon, Tx, col, el, icon, row, spacer, text};
use rune_kit::headless;

use crate::access_menu::access_menu;
use crate::attachment_intake::{Incoming, attach};
use crate::attachment_tray::attachment_tray;
use crate::composer_selection::resolve_selection;
use crate::context_meter::context_meter;
use crate::model_picker::ModelPicker;
use crate::primary_action::{PrimaryAction, button_title, placeholder};
use crate::prompt_field::prompt_field;
use crate::sending::{act, pressed_with_alternate};
use crate::slash_menu::slash_menu;
use crate::told::{Standing, Told, alternate_held, standing};
use crate::type_to_focus::pane_marker;
use crate::view_state::{part_key, view, view_mut};
use crate::Composer;

/// Below this width the footer's menus show their icons alone.
const COMPACT_BELOW: f32 = space(80.0);

/// Whether the composer for `draft_key` was last laid out too narrow for its menus' words.
pub(crate) fn compact(cx: &Cx<Kosmos>, draft_key: &str) -> bool {
    cx.layout_with(&part_key("form", draft_key), |rect| rect[2] < COMPACT_BELOW).unwrap_or(false)
}

static STOP: Icon = Icon { name: "composer-stop", view: 24.0, body: r#"<rect width="14" height="14" x="5" y="5" rx="2" fill="currentColor"/>"# };
static RESUME: Icon = Icon { name: "composer-resume", view: 24.0, body: r#"<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z" fill="currentColor"/>"# };

pub(crate) fn composer(composer: Composer<'_>, state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    let root = col().key(format!("composer/{}", composer.draft_key)).gap(space(1.5));
    let told = Told::by(&composer);
    let Some(standing) = standing(state, &told, alternate_held(state)) else { return root };
    let form_key = part_key("form", composer.draft_key);
    slash_menu(state, cx, design, layer, &told, &form_key);
    let hint = placeholder(composer.blocked.as_deref(), composer.answer.as_ref().map(|answer| answer.placeholder.as_str()), composer.hint.as_deref(), composer.running, standing.follow_up);
    let form = form(state, design, &told, &form_key)
        .children(attachment_tray(state, design, composer.draft_key))
        .child(prompt_field(state, design, &told, hint))
        .child(footer(&composer, state, design, layer, &told, &standing, compact(cx, composer.draft_key)));
    let workspace = composer.workspace_row.map(|workspace| row().min_h(space(7.0)).center_y().gap(space(0.5)).px(space(2.0)).child(workspace));
    root.child(pane_marker(composer.draft_key, composer.pane_focused)).child(offers_marker(&told)).child(form).children(workspace)
}

/// The card everything sits on, which takes dropped files and rings while they hover.
fn form(state: &Kosmos, design: &Design, told: &Rc<Told>, key: &str) -> El {
    let theme = &design.theme;
    let dragging = view(state, &told.draft_key).is_some_and(|view| view.drag_over);
    let card = depth::surface(col().key(key).radius(theme.radius.xxl), theme);
    let ringed = if dragging { card.outline(2.0, 0.0, theme.ring) } else { card };
    let (dropped, hovered) = (Rc::clone(told), Rc::clone(told));
    ringed
        .on_drop_files(move |state: &mut Kosmos, files: &[PathBuf], tx: &mut Tx| drop_files(state, tx, &dropped.draft_key, files))
        .on_drop_hover(move |state: &mut Kosmos, over, _: &mut Tx| view_mut(state, &hovered.draft_key).drag_over = over)
}

fn drop_files(state: &mut Kosmos, tx: &mut Tx, draft_key: &str, files: &[PathBuf]) {
    view_mut(state, draft_key).drag_over = false;
    attach(state, tx, draft_key, files.iter().cloned().map(Incoming::File).collect());
}

/// Asks the agent what it offers when the composer first shows for it, and again for another folder.
fn offers_marker(told: &Rc<Told>) -> El {
    let shown = Rc::clone(told);
    el().key(format!("offers:{:?}:{}", told.agent_id, told.cwd.as_deref().unwrap_or_default().replace('/', "_")))
        .absolute(0.0, 0.0)
        .a11y_hidden()
        .on_mount(move |state: &mut Kosmos, _: &mut Tx| load_offers(state, &shown))
}

fn load_offers(state: &mut Kosmos, told: &Told) {
    chat_options::load(state, told.agent_id);
    if let Some(cwd) = &told.cwd {
        slash_commands::load(state, told.agent_id, cwd);
    }
}

fn footer(composer: &Composer<'_>, state: &Kosmos, design: &Design, layer: &mut Vec<El>, told: &Rc<Told>, standing: &Standing, compact: bool) -> El {
    let options = state.chat_options.options.get(&composer.agent_id);
    let model = state.settings.settings.as_ref().and_then(|settings| resolve_selection(&settings.chat, composer.agent_id, options).model);
    let picker = ModelPicker { draft_key: composer.draft_key, agent_id: composer.agent_id, can_change_agent: composer.can_change_agent, model, effort: standing.selection.effort.as_deref(), compact };
    let own_access = [standing.selection.access];
    let offered: &[AccessMode] = options.map_or(&own_access, |options| options.access_modes.as_slice());
    let offer = composer.compact_offer.filter(|_| standing.action == PrimaryAction::Send);
    let trailing = row()
        .center_y()
        .gap(space(2.0))
        .pl(space(2.0))
        .children(offer.map(|tokens| compact_toggle(state, design, &told.draft_key, tokens)))
        .children(context_meter(composer.usage, part_key("context", composer.draft_key), design, layer))
        .child(primary_button(composer, design, told, standing));
    row()
        .center_y()
        .gap(space(0.5))
        .padding(space(2.0))
        .child(attach_button(design, told))
        .child(picker.build(state, design, layer))
        .child(access_menu(state, design, layer, composer.draft_key, standing.selection.access, offered, compact))
        .child(spacer())
        .child(trailing)
}

fn attach_button(design: &Design, told: &Rc<Told>) -> El {
    let picked = Rc::clone(told);
    Button::icon(&icons::PAPERCLIP, "Attach files")
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::IconSm)
        .key(part_key("attach", &told.draft_key))
        .on_press(move |_: &mut Kosmos, tx: &mut Tx| pick_files(tx, Rc::clone(&picked)))
        .build(design)
}

fn pick_files(tx: &mut Tx, told: Rc<Told>) {
    let options = FileDialogOptions { title: "Attach files".into(), ..FileDialogOptions::default() };
    tx.open_files(options, move |state: &mut Kosmos, picked, tx| {
        if let Ok(Some(files)) = picked {
            attach(state, tx, &told.draft_key, files.into_iter().map(Incoming::File).collect());
        }
    });
}

fn action_glyph(action: PrimaryAction) -> &'static Icon {
    match action {
        PrimaryAction::Send | PrimaryAction::Answer => &icons::ARROW_UP,
        PrimaryAction::Steer => &icons::CORNER_DOWN_RIGHT,
        PrimaryAction::Queue => &icons::LIST_PLUS,
        PrimaryAction::Stop => &STOP,
        PrimaryAction::Resume => &RESUME,
    }
}

fn primary_button(composer: &Composer<'_>, design: &Design, told: &Rc<Told>, standing: &Standing) -> El {
    let title = button_title(standing.action, composer.answer.as_ref().map(|answer| answer.label.as_str()), composer.stopping, standing.compact_first);
    let variant = if standing.action == PrimaryAction::Stop { ButtonVariant::Secondary } else { ButtonVariant::Default };
    let pressed = Rc::clone(told);
    Button::icon(action_glyph(standing.action), title)
        .variant(variant)
        .size(ButtonSize::IconSm)
        .disabled(!standing.enabled)
        .key(part_key("send", composer.draft_key))
        .on_press(move |state: &mut Kosmos, tx: &mut Tx| press(state, tx, &pressed))
        .build(design)
        .radius(FULL)
}

fn press(state: &mut Kosmos, tx: &mut Tx, told: &Told) {
    let alternate = pressed_with_alternate(state, tx);
    act(state, tx, told, alternate);
}

/// Offered on coming back to a long thread: its cache is gone, so sending it whole pays for all of it again.
fn compact_toggle(state: &Kosmos, design: &Design, draft_key: &str, tokens: u64) -> El {
    let theme = &design.theme;
    let keep = view(state, draft_key).is_some_and(|view| view.keep_history);
    let said = if keep { "Keep history".to_owned() } else { format!("Compact {}", format_tokens(tokens as f64)) };
    let face = row()
        .key(part_key("compact", draft_key))
        .h(space(7.0))
        .px(space(2.0))
        .gap(space(1.0))
        .center_y()
        .radius(theme.radius.md)
        .focus_ring(3.0, 0.0, theme.focus_halo())
        .child(icon(&icons::MINIMIZE_2, space(3.5)).color(theme.muted_foreground))
        .child(text(said).font(medium(theme.text.label)).color(theme.muted_foreground));
    let toggled = draft_key.to_owned();
    headless::Toggle::new(!keep, eased_hover(depth::ghost(face, theme))).on_toggle(move |state: &mut Kosmos| view_mut(state, &toggled).keep_history ^= true).build()
}
