//! How much the agent may do without asking.

use kosmos_app::Kosmos;
use kosmos_app::stores::settings;
use kosmos_contracts::{AccessMode, ChatSettingsPatch, SettingsPatch};
use kosmos_design::components::{menu, radio_item};
use kosmos_design::spacing::space;
use kosmos_design::typography::medium;
use kosmos_design::{Design, icons};
use rune::{El, Tx, icon, text};
use rune_kit::Placement;

use crate::composer_selection::{access_detail, access_label};
use crate::footer_trigger::FooterTrigger;
use crate::view_state::{OpenMenu, part_key, view, view_mut};

pub(crate) fn access_menu(state: &Kosmos, design: &Design, layer: &mut Vec<El>, draft_key: &str, access: AccessMode, offered: &[AccessMode], compact: bool) -> El {
    let theme = &design.theme;
    let open = view(state, draft_key).is_some_and(|view| view.open_menu == Some(OpenMenu::Access));
    let label = text(access_label(access)).font(medium(theme.text.label)).color(theme.muted_foreground).truncate();
    let content = vec![icon(&icons::SHIELD_CHECK, space(3.5)).color(theme.muted_foreground), label];
    let key = part_key("access", draft_key);
    let toggled = draft_key.to_owned();
    let trigger = FooterTrigger { key: format!("{key}-button"), name: "Access", content, open, disabled: false, compact }
        .build(design, move |state: &mut Kosmos, _: &mut Tx| toggle(state, &toggled));
    let closed = draft_key.to_owned();
    let modes = offered.iter().fold(menu(key).label("Access").placement(Placement::TopStart).min_width(space(48.0)).max_width(space(80.0)), |menu, mode| {
        let (mode, picked) = (*mode, draft_key.to_owned());
        menu.item(radio_item(access_label(mode), mode == access).description(access_detail(mode)).on_select_tx(move |state: &mut Kosmos, tx: &mut Tx| pick(state, tx, &picked, mode)))
    });
    modes.trigger(trigger).open(open).on_close(move |state: &mut Kosmos| view_mut(state, &closed).open_menu = None).build(&design.kit, layer).shrink()
}

fn toggle(state: &mut Kosmos, draft_key: &str) {
    let view = view_mut(state, draft_key);
    view.open_menu = if view.open_menu == Some(OpenMenu::Access) { None } else { Some(OpenMenu::Access) };
}

fn pick(state: &mut Kosmos, tx: &mut Tx, draft_key: &str, access: AccessMode) {
    view_mut(state, draft_key).open_menu = None;
    settings::update(state, tx, SettingsPatch { chat: Some(ChatSettingsPatch { access: Some(access), ..ChatSettingsPatch::default() }), ..SettingsPatch::default() });
}
