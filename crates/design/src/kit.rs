//! The theme as a `rune_kit::Kit`, so rune-kit's components (selects, menus, dialogs, switches,
//! sliders, markdown, diffs) come out in the Kosmos look without each screen restyling them.
//!
//! Every palette field is named here rather than derived by `Kit::from_palette`: that derives
//! surfaces, text and borders from three seeds by its own rules, and the theme already has an
//! answer for each of them. `Kit::neutral` only lends what the theme has no opinion on.

use rune::{Color, Shadow, TextStyle};
use rune_kit::{
    BySize, ButtonMetrics, DialogMetrics, Elevation, FieldMetrics, IconButtonMetrics, Kit, Motion, Palette, PopupRowMetrics, Radius, StateColors, Type,
};

use crate::depth::{Lighting, raised_shadows, shadowed_ring, well_shadows};
use crate::icons;
use crate::mixing::{black, mix, white};
use crate::motion;
use crate::theme::{Status, Theme};
use crate::typography::{MEDIUM, weighted};

pub fn kit(theme: &Theme) -> Kit {
    let neutral = Kit::neutral(theme.is_dark());
    let mut kit = Kit {
        dark: theme.is_dark(),
        c: palette(theme),
        elevation: elevation(theme),
        glyph: rune_kit::Glyphs {
            check: &icons::CHECK,
            chevron_down: &icons::CHEVRON_DOWN,
            caret_right: &icons::CHEVRON_RIGHT,
            close: &icons::X,
            clear: &icons::X,
            copy: &icons::COPY,
            search: &icons::SEARCH,
            eye: &icons::EYE,
            eye_off: &icons::EYE_OFF,
            ..neutral.glyph
        },
        ty: type_scale(theme),
        radius: Radius { xs: theme.radius.xs, sm: theme.radius.sm, md: theme.radius.md, lg: theme.radius.lg, xl: theme.radius.xl },
        motion: Motion { control: motion::CONTROL, overlay: motion::POPUP, disclosure: motion::DISCLOSURE, ..Motion::default() }
            .hover_motion(motion::hover_curve(), motion::hover_curve()),
        blend_over: Some(theme.background),
        popover_escape: true,
        ..neutral
    };
    kit.metrics.button = Some(button_metrics(theme));
    kit.metrics.icon_button = Some(icon_button_metrics(theme));
    kit.metrics.field = Some(FieldMetrics { height: 32.0, large_height: 36.0, padding_x: 10.0, radius: theme.radius.lg, focus_width: 3.0, focus_offset: 0.0 });
    kit.metrics.dialog = Some(DialogMetrics { radius: theme.radius.xl, title: Some(weighted(theme.text.base, MEDIUM)), ..DialogMetrics::kit(&kit) });
    kit.metrics.popup_row = Some(PopupRowMetrics { height: 28.0, radius: theme.radius.md });
    kit
}

fn palette(theme: &Theme) -> Palette {
    let n = &theme.neutral;
    let a = &theme.neutral_alpha;
    // Raised surfaces get lighter in the dark and stay white in the light, so layers step from the popover.
    let [layer_02, layer_03, layer_04] = if theme.is_dark() { [n[3], n[4], n[5]] } else { [n[2], n[3], n[4]] };
    Palette {
        page: theme.background,
        bg_base: theme.background,
        bg_deep: if theme.is_dark() { n[0] } else { n[2] },
        layer_01: theme.popover,
        layer_02,
        layer_03,
        layer_04,
        bg_inverse: theme.foreground,
        bg_contrast: theme.primary,
        bg_button_neutral: theme.lighting.shade_bottom,
        bg_icon_button_contrast: theme.primary,
        bg_accent: theme.primary,
        submit_highlight: white(0.4),
        submit_hover: white(0.08),
        submit_fg: theme.primary_foreground,
        submit_icon: theme.primary_foreground,
        text_base: theme.foreground,
        text_muted: theme.muted_foreground,
        text_faint: theme.faint_foreground,
        text_inverse: theme.background,
        text_contrast: theme.primary_foreground,
        text_accent: theme.primary,
        icon_base: theme.foreground,
        icon_muted: theme.muted_foreground,
        icon_faint: theme.faint_foreground,
        icon_inverse: theme.background,
        icon_contrast: theme.primary_foreground,
        icon_accent: theme.primary,
        border_muted: a[2],
        border_base: theme.border,
        border_strong: a[6],
        border_focus: theme.ring,
        hover: theme.accent,
        pressed: a[4],
        contrast_hover: white(0.08),
        contrast_pressed: black(0.1),
        scrim: theme.backdrop,
        depth_top: theme.lighting.highlight,
        depth_bottom: theme.lighting.highlight.alpha(0.0),
        white: Color::WHITE,
        black: Color::BLACK,
        knob: theme.knob,
        // A bright accent would swallow a white knob.
        knob_on: theme.primary_foreground,
        success: state(theme, Status::Success, theme.success_foreground, theme.success),
        warning: state(theme, Status::Warning, theme.warning_foreground, theme.warning),
        danger: state(theme, Status::Danger, theme.destructive_foreground, theme.destructive),
        info: state(theme, Status::Info, theme.chip_image, theme.chip_image),
        surface_base: theme.muted,
        surface_weak: theme.card,
        surface_hover: theme.accent,
        surface_raised: theme.popover,
        surface_raised_base: theme.card,
        surface_raised_hover: layer_02,
        surface_float: theme.foreground,
        surface_disabled: theme.muted,
        border_weak: a[2],
        border_hover: theme.input,
        border_active: theme.ring,
        border_disabled: a[2],
        text_strong: theme.foreground,
        text_weak: theme.muted_foreground,
        text_invert_strong: theme.background,
        icon_weaker: theme.faint_foreground,
        std_border: popup_border(theme),
        std_icon: theme.muted_foreground,
        std_icon_invert: theme.background,
        std_icon_strong: theme.foreground,
        std_text: theme.foreground,
    }
}

fn state(theme: &Theme, status: Status, fg: Color, icon: Color) -> StateColors {
    let (bg, border) = theme.status_wash(status);
    StateColors { bg, fg, border, icon }
}

/// rune-kit draws popovers' and menus' edge itself, as `std_border` at half alpha. Given the edge
/// mixed over the popover at twice its strength, that half-alpha line is the edge again; an edge
/// already past half strength stays as it is, since half is all that line can take.
fn popup_border(theme: &Theme) -> Color {
    let edge = theme.lighting.edge;
    if edge.a >= 0.5 { edge.alpha(1.0) } else { mix(theme.popover, edge.alpha(1.0), edge.a * 2.0) }
}

/// rune-kit's other surfaces draw no border of their own, so those elevations carry the edge as a
/// ring; `md`, under popovers, menus and tooltips, which do draw one, only lights and drops.
fn elevation(theme: &Theme) -> Elevation {
    let light = &theme.lighting;
    let raised = |drops: &[Shadow]| shadowed_ring(light.edge, light.highlight, light.rim, drops);
    let mut elevation = Elevation::default().with_input(ringed_well(light));
    elevation.raised = raised(&light.drop_md);
    elevation.floating = raised(&light.drop_lg);
    elevation.overlay = raised(&light.drop_lg);
    elevation.md = raised_shadows(light.highlight, light.rim, &light.drop_lg);
    elevation.button_neutral = raised(&light.drop_sm);
    elevation.button_contrast = shadowed_ring(mix(theme.primary, Color::BLACK, 0.45), white(0.4), white(0.1), &light.drop_sm);
    elevation.elements = light.drop_sm.clone();
    elevation.switch_off = ringed_well(light);
    elevation.switch_on = ringed_well(light);
    elevation.knob = light.drop_sm.clone();
    elevation
}

fn ringed_well(light: &Lighting) -> Vec<Shadow> {
    let edge = Shadow { spread: 1.0, color: light.edge, inset: true, ..Shadow::default() };
    std::iter::once(edge).chain(well_shadows(light)).collect()
}

fn type_scale(theme: &Theme) -> Type {
    let text = &theme.text;
    let medium = |style: TextStyle| weighted(style, MEDIUM);
    Type {
        ui: text.sm,
        ui_medium: medium(text.sm),
        ui_compact: text.sm.lh(18.0),
        small: text.xs,
        small_medium: medium(text.xs),
        body: text.sm,
        body_medium: medium(text.sm),
        text_small: text.label,
        text_small_medium: medium(text.label),
        text_xsmall: text.xs,
        text_xsmall_medium: medium(text.xs),
        mono: text.mono,
    }
}

/// The old button's heights: 24, 28, 32 and 36, with small ones on the tighter radius.
fn button_metrics(theme: &Theme) -> BySize<ButtonMetrics> {
    let sized = |height, padding_x, radius, icon| ButtonMetrics { height, padding_x, radius, icon };
    let radius = &theme.radius;
    BySize {
        mini: sized(24.0, 8.0, radius.md, 12.0),
        small: sized(28.0, 10.0, radius.md, 14.0),
        regular: sized(32.0, 10.0, radius.lg, 16.0),
        large: sized(36.0, 10.0, radius.lg, 16.0),
        extra_large: sized(40.0, 12.0, radius.lg, 16.0),
    }
}

fn icon_button_metrics(theme: &Theme) -> BySize<IconButtonMetrics> {
    let sized = |size, radius, icon| IconButtonMetrics { size, radius, icon };
    let radius = &theme.radius;
    BySize {
        mini: sized(24.0, radius.md, 12.0),
        small: sized(28.0, radius.md, 16.0),
        regular: sized(32.0, radius.lg, 16.0),
        large: sized(36.0, radius.lg, 16.0),
        extra_large: sized(40.0, radius.lg, 18.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::Mode;
    use kosmos_contracts::{Appearance, Corners, InterfaceFont, Surfaces, default_settings};
    use rune::Family;

    fn themed(change: impl FnOnce(&mut Appearance), mode: Mode) -> (Theme, Kit) {
        let mut appearance = default_settings().appearance;
        change(&mut appearance);
        let theme = Theme::of_mode(&appearance, mode);
        let kit = kit(&theme);
        (theme, kit)
    }

    #[test]
    fn the_kit_paints_in_the_themes_colors() {
        for mode in [Mode::Dark, Mode::Light] {
            let (theme, kit) = themed(|_| {}, mode);
            assert_eq!(kit.dark, mode.is_dark());
            assert_eq!((kit.c.page, kit.c.text_base, kit.c.layer_01), (theme.background, theme.foreground, theme.popover));
            assert_eq!((kit.c.bg_contrast, kit.c.text_contrast), (theme.primary, theme.primary_foreground));
            assert_eq!((kit.c.border_base, kit.c.border_focus, kit.c.danger.icon), (theme.border, theme.ring, theme.destructive));
        }
    }

    #[test]
    fn corners_and_font_reach_the_kit() {
        let (theme, sharp) = themed(|appearance| appearance.corners = Corners::Sharp, Mode::Dark);
        assert_eq!((sharp.radius.lg, sharp.metrics.dialog.map(|dialog| dialog.radius)), (4.0, Some(theme.radius.xl)));
        let (_, geist) = themed(|appearance| appearance.font = InterfaceFont::Geist, Mode::Dark);
        assert_eq!(geist.ty.ui.family, Family::Named("Geist"));
        assert_eq!(geist.ty.mono.family, Family::Named("Geist Mono"));
    }

    #[test]
    fn flat_surfaces_lose_the_bevel_and_keep_the_edge() {
        let (theme, flat) = themed(|appearance| appearance.surfaces = Surfaces::Flat, Mode::Dark);
        let ring = flat.elevation.button_neutral.as_slice();
        assert!(matches!(ring, [edge] if edge.inset && edge.spread == 1.0 && edge.color == theme.border), "{ring:?}");
        assert!(flat.elevation.floating.iter().any(|shadow| !shadow.inset && shadow.blur > 0.0));
    }

    #[test]
    fn popups_draw_one_edge_not_two() {
        for mode in [Mode::Dark, Mode::Light] {
            let (theme, kit) = themed(|_| {}, mode);
            assert!(kit.elevation.md.iter().all(|shadow| !shadow.inset || shadow.color != theme.lighting.edge), "{mode:?}");
            assert_eq!(kit.c.std_border.a, 1.0);
        }
    }

    #[test]
    fn textured_elevations_ring_then_light_then_drop() {
        let (theme, kit) = themed(|_| {}, Mode::Dark);
        let layers = &kit.elevation.button_neutral;
        assert!(layers[0].inset && layers[0].spread == 1.0 && layers[0].color == theme.lighting.edge);
        assert!(layers.last().is_some_and(|drop| !drop.inset && drop.blur > 0.0));
    }
}
