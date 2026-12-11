//! Themes as pictures: each preset's light and dark versions side by side, drawn in its own palette.

use kosmos_app::Kosmos;
use kosmos_contracts::{Appearance, AppearancePatch, ThemeColors};
use kosmos_design::mixing::fade;
use kosmos_design::motion::eased_hover;
use kosmos_design::spacing::space;
use kosmos_design::typography::medium;
use kosmos_design::{Design, Mode, THEME_PRESETS, Theme, ThemePreset};
use rune::{Color, El, col, el, row, text};
use rune_kit::headless::{RadioGroup, RadioItem, RadioItemState};

/// The narrowest a theme's card gets before the grid drops a column.
const CARD_MIN_WIDTH: f32 = 160.0;
const PREVIEW_HEIGHT: f32 = 96.0;

/// The preset whose colors both appearances have, untouched; None once any color is the user's own.
pub fn matching_preset(appearance: &Appearance) -> Option<&'static ThemePreset> {
    THEME_PRESETS.iter().find(|preset| preset.light() == appearance.light && preset.dark() == appearance.dark)
}

pub fn theme_choices(appearance: &Appearance, design: &Design) -> El {
    let theme = design.theme.clone();
    let picked = matching_preset(appearance).map(|preset| preset.id);
    RadioGroup::new("settings-theme")
        .label("Theme")
        .selected_id(picked)
        .items(THEME_PRESETS.iter().map(|preset| RadioItem::new(preset.id, preset.label)))
        .container(el().w_full().auto_fill_columns(CARD_MIN_WIDTH).gap(space(3.0)))
        .render_item(move |state| card(&state, &theme))
        .on_select_tx(|state: &mut Kosmos, index, _, tx| {
            if let Some(preset) = THEME_PRESETS.get(index) {
                super::change(state, tx, AppearancePatch { light: Some(preset.light()), dark: Some(preset.dark()), ..AppearancePatch::default() });
            }
        })
        .build()
}

fn card(state: &RadioItemState<'_>, theme: &Theme) -> El {
    let edge = if state.checked { theme.primary } else { Color::TRANSPARENT };
    let name = text(state.label).font(medium(theme.text.sm)).px(space(1.0)).pb(space(0.5));
    let named = if state.checked { name.color(theme.foreground) } else { name.color(theme.muted_foreground).group_color(theme.foreground) };
    // The edge is drawn inside the box, so the padding makes room for it.
    eased_hover(col().hover_group().gap(space(2.0)).padding(space(1.0) + 2.0).radius(theme.radius.xl).border(2.0, edge))
        .focus_ring(3.0, 0.0, theme.focus_halo())
        .children(THEME_PRESETS.get(state.index).map(|preset| preview(preset, theme)))
        .child(named)
}

fn preview(preset: &ThemePreset, theme: &Theme) -> El {
    row()
        .w_full()
        .h(PREVIEW_HEIGHT)
        .radius(theme.radius.lg)
        .clip_rounded(theme.radius.lg)
        .a11y_hidden()
        .child(mini_window(&preset.light(), Mode::Light, theme))
        .child(mini_window(&preset.dark(), Mode::Dark, theme))
        // Over the two halves, which would otherwise paint across an edge drawn by their parent.
        .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(theme.radius.lg).border(1.0, theme.border))
}

/// A window in miniature: two lines of text and a button, in the preset's own derived palette.
fn mini_window(colors: &ThemeColors, mode: Mode, shown: &Theme) -> El {
    let own = Theme::from_colors(colors, mode, shown.font, shown.corners, shown.surfaces);
    let line = |share: f32, ink: Color| el().h(space(1.5)).w_frac(share).radius(space(1.5)).fill(ink);
    col()
        .grow(1.0)
        .h_full()
        .gap(space(1.5))
        .padding(space(2.0))
        .fill(own.background)
        .child(line(0.75, own.foreground))
        .child(line(0.5, fade(own.muted_foreground, 0.6)))
        .child(el().grow(1.0))
        .child(el().size(space(8.0), space(3.5)).self_end().radius(own.radius.sm).fill(own.primary))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kosmos_contracts::default_settings;

    #[test]
    fn the_default_appearance_is_the_first_preset() {
        assert_eq!(matching_preset(&default_settings().appearance).map(|preset| preset.id), Some("void"));
    }

    #[test]
    fn a_preset_matches_only_while_both_appearances_are_untouched() {
        let ocean = &THEME_PRESETS[1];
        let mut appearance = Appearance { light: ocean.light(), dark: ocean.dark(), ..default_settings().appearance };
        assert_eq!(matching_preset(&appearance).map(|preset| preset.id), Some("ocean"));
        appearance.dark.surface = Some("#101820".into());
        assert_eq!(matching_preset(&appearance), None);
    }
}
