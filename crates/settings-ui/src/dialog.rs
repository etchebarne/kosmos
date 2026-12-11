//! The settings dialog: its sections down one side, the picked one beside them.

use kosmos_app::Kosmos;
use kosmos_app::stores::shell::SettingsSection;
use kosmos_design::components::{Button, ButtonSize, ButtonVariant, Tabs, dialog_backdrop};
use kosmos_design::spacing::space;
use kosmos_design::typography::{SEMIBOLD, medium, tight, weighted};
use kosmos_design::{Design, Theme, depth, icons};
use rune::{Cx, El, Icon, ScrollSpec, Transition, col, row, text};
use rune_kit::Dialog;

use crate::appearance::{self, ColorsEditor};
use crate::chat;
use crate::server::{self, ServerForm};

const WIDTH: f32 = 1024.0;
const HEIGHT: f32 = 704.0;
/// The window keeps this much around the dialog, so it shrinks before it touches the edges.
const WINDOW_MARGIN: f32 = space(12.0);
const NAV_WIDTH: f32 = space(56.0);

struct Section {
    section: SettingsSection,
    id: &'static str,
    label: &'static str,
    glyph: &'static Icon,
    description: &'static str,
}

/// Each feature adds its section here; the dialog lists them in this order.
const SECTIONS: [Section; 4] = [
    Section {
        section: SettingsSection::Appearance,
        id: "appearance",
        label: "Appearance",
        glyph: &icons::PALETTE,
        description: "How Kosmos looks. Changes apply as you pick them.",
    },
    Section { section: SettingsSection::Chat, id: "chat", label: "Chat", glyph: &icons::MESSAGES_SQUARE, description: "How conversations with agents behave." },
    Section {
        section: SettingsSection::Agents,
        id: "agents",
        label: "Agents",
        glyph: &icons::BOT,
        description: "Install, sign in to and update the coding agents Kosmos runs.",
    },
    Section {
        section: SettingsSection::Server,
        id: "server",
        label: "Server",
        glyph: &icons::SERVER,
        description: "Where Kosmos keeps your threads and runs your agents.",
    },
];

fn shown_section(section: SettingsSection) -> (usize, &'static Section) {
    let index = SECTIONS.iter().position(|listed| listed.section == section).unwrap_or(0);
    (index, &SECTIONS[index])
}

/// Closing forgets what was half done in the dialog, so it opens clean the next time.
fn close(state: &mut Kosmos) {
    state.shell.settings_open = false;
    *state.features.get_mut::<ColorsEditor>() = ColorsEditor::default();
    *state.features.get_mut::<ServerForm>() = ServerForm::default();
}

pub fn settings_dialog(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) {
    if !state.shell.settings_open {
        return;
    }
    let (index, section) = shown_section(state.shell.settings_section);
    // What the section floats (a color picker, a tooltip) goes above the dialog, so after it.
    let mut floating = Vec::new();
    let content = section_content(section.section, state, cx, design, &mut floating);
    let body = row().grow(1.0).min_h(0.0).w_full().child(nav(index, design)).child(panel(section, content, &design.theme)).child(close_button(design));
    layer.push(dialog_backdrop("settings"));
    Dialog::new("settings", "Settings")
        .open(true)
        .header(false)
        .width(WIDTH)
        .height(HEIGHT)
        .layer_margin(WINDOW_MARGIN)
        .description(section.description)
        .child(body)
        .on_close(close)
        .build(&design.kit, layer);
    layer.extend(floating);
}

fn section_content(section: SettingsSection, state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    match section {
        SettingsSection::Appearance => appearance::appearance_settings(state, cx, design, layer),
        SettingsSection::Chat => chat::chat_settings(state, design),
        SettingsSection::Agents => kosmos_agents_ui::agent_shelf(state, cx, design, layer),
        SettingsSection::Server => server::server_settings(state, design),
    }
}

/// Sunk into the slab, clear of its edge, so the dialog's rim and highlight run unbroken around it.
fn nav(selected: usize, design: &Design) -> El {
    let theme = &design.theme;
    let tabs = SECTIONS.iter().fold(Tabs::new("settings-sections", "Settings sections"), |tabs, section| tabs.tab(section.id, section.label).glyph(section.glyph));
    let (list, _) = tabs
        .selected(selected)
        .vertical()
        .large()
        .on_select(|state: &mut Kosmos, index, _| {
            if let Some(section) = SECTIONS.get(index) {
                state.shell.settings_section = section.section;
            }
        })
        .build_parts(design);
    let title = text("Settings").font(medium(theme.text.sm)).color(theme.muted_foreground).px(space(3.0)).pt(space(3.0));
    let well = col().w(NAV_WIDTH).gap(space(4.0)).padding(space(2.0)).radius(theme.radius.xl);
    col().padding(space(2.0)).h_full().child(depth::well(well.grow(1.0), theme).child(title).child(list.w_full()))
}

fn panel(section: &Section, content: El, theme: &Theme) -> El {
    let heading = text(section.label).font(tight(weighted(theme.text.subheading, SEMIBOLD))).color(theme.foreground);
    let description = text(section.description).font(theme.text.title).color(theme.muted_foreground).wrap().w_full().mt(space(1.5));
    let page = col().w_full().padding(space(10.0)).child(heading).child(description).child(col().w_full().mt(space(8.0)).child(content));
    // Picking a section is a cut, like any tab: the old page is gone and the new one is there.
    col().key(format!("settings-panel-{}", section.id)).transition(Transition::none()).instant_entrances().grow(1.0).min_w(0.0).h_full().min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(page)
}

fn close_button(design: &Design) -> El {
    Button::icon(&icons::X, "Close")
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::IconSm)
        .key("settings-close")
        .on_press(close)
        .build(design)
        .pin(None, Some(space(2.0)), Some(space(2.0)), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_section_of_the_shell_is_listed_once_in_the_old_order() {
        let listed: Vec<SettingsSection> = SECTIONS.iter().map(|section| section.section).collect();
        assert_eq!(listed, [SettingsSection::Appearance, SettingsSection::Chat, SettingsSection::Agents, SettingsSection::Server]);
        for section in listed {
            assert_eq!(shown_section(section).1.section, section);
        }
    }

    #[test]
    fn closing_forgets_what_was_half_done() {
        let mut state = Kosmos::default();
        state.shell.open_settings(SettingsSection::Server);
        state.features.get_mut::<ServerForm>().refusal = Some("refused".into());
        close(&mut state);
        assert!(!state.shell.settings_open);
        assert!(state.features.get::<ServerForm>().is_some_and(|form| form.refusal.is_none()));
        assert_eq!(state.shell.settings_section, SettingsSection::Server);
    }
}
