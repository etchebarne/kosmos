//! How Kosmos looks: mode, theme, colors, font, corners and surfaces. Changes apply as they are picked.

mod color_field;
mod colors;
mod presets;

use kosmos_app::Kosmos;
use kosmos_app::stores::settings;
use kosmos_contracts::{Appearance, AppearancePatch, ColorScheme, Corners, InterfaceFont, SettingsPatch, Surfaces};
use kosmos_design::components::{group, group_row};
use kosmos_design::{Design, icons};
use rune::{Cx, El, Tx, col};

use crate::choice_group::{Choice, segmented_choices};
use crate::page::{page, titled};
use crate::window_appearance::apply_appearance;

pub use colors::{ColorRole, ColorsEditor, show_colors};

const SCHEMES: [Choice<ColorScheme>; 3] = [
    Choice::with_glyph(ColorScheme::System, "System", &icons::MONITOR),
    Choice::with_glyph(ColorScheme::Light, "Light", &icons::SUN),
    Choice::with_glyph(ColorScheme::Dark, "Dark", &icons::MOON),
];

const FONTS: [Choice<InterfaceFont>; 4] = [
    Choice::set_in(InterfaceFont::Outfit, "Outfit", InterfaceFont::Outfit),
    Choice::set_in(InterfaceFont::Inter, "Inter", InterfaceFont::Inter),
    Choice::set_in(InterfaceFont::Geist, "Geist", InterfaceFont::Geist),
    Choice::set_in(InterfaceFont::System, "System", InterfaceFont::System),
];

const CORNERS: [Choice<Corners>; 3] = [Choice::new(Corners::Sharp, "Sharp"), Choice::new(Corners::Soft, "Soft"), Choice::new(Corners::Round, "Round")];

const SURFACES: [Choice<Surfaces>; 2] = [Choice::new(Surfaces::Textured, "Textured"), Choice::new(Surfaces::Flat, "Flat")];

pub fn appearance_settings(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    let Some(appearance) = state.settings.settings.as_ref().map(|settings| &settings.appearance) else { return col() };
    let theme = &design.theme;
    let interface = group(
        [
            group_row("Mode", None, scheme_choices(appearance, design), theme),
            group_row("Font", None, font_choices(appearance, design), theme),
            group_row("Corners", None, corner_choices(appearance, design), theme),
            group_row("Surfaces", None, surface_choices(appearance, design), theme),
        ],
        theme,
    );
    page([
        interface,
        titled("Theme", None, [presets::theme_choices(appearance, design)], theme),
        colors::colors_editor(state, appearance, cx.system_dark(), design, layer),
    ])
}

/// Shows an appearance change at once, in the page and in the window around it.
pub(crate) fn change(state: &mut Kosmos, tx: &mut Tx, patch: AppearancePatch) {
    settings::update(state, tx, SettingsPatch { appearance: Some(patch), ..SettingsPatch::default() });
    apply_appearance(state, tx);
}

fn scheme_choices(appearance: &Appearance, design: &Design) -> El {
    segmented_choices("settings-scheme", "Mode", &SCHEMES, appearance.scheme, design, |state, scheme, tx| {
        colors::reset(state);
        change(state, tx, AppearancePatch { scheme: Some(scheme), ..AppearancePatch::default() });
    })
}

fn font_choices(appearance: &Appearance, design: &Design) -> El {
    segmented_choices("settings-font", "Font", &FONTS, appearance.font, design, |state, font, tx| {
        change(state, tx, AppearancePatch { font: Some(font), ..AppearancePatch::default() });
    })
}

fn corner_choices(appearance: &Appearance, design: &Design) -> El {
    segmented_choices("settings-corners", "Corners", &CORNERS, appearance.corners, design, |state, corners, tx| {
        change(state, tx, AppearancePatch { corners: Some(corners), ..AppearancePatch::default() });
    })
}

fn surface_choices(appearance: &Appearance, design: &Design) -> El {
    segmented_choices("settings-surfaces", "Surfaces", &SURFACES, appearance.surfaces, design, |state, surfaces, tx| {
        change(state, tx, AppearancePatch { surfaces: Some(surfaces), ..AppearancePatch::default() });
    })
}
