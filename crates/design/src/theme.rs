//! Semantic tokens: what each color is for, resolved for one appearance from the user's settings.
//! Every value comes from the derived palette or a Radix scale; light and dark only differ where
//! surfaces stack the other way.

use kosmos_contracts::{Appearance, Corners, InterfaceFont, Surfaces, ThemeColors};
use rune::Color;

use crate::corners::Radii;
use crate::depth::{Lighting, LightingSource};
use crate::identity::{self, Identity};
use crate::mixing::{black, fade, from_hex};
use crate::palette::{Mode, theme_palette};
use crate::radix;
use crate::typography::TypeScale;

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub mode: Mode,
    pub font: InterfaceFont,
    pub corners: Corners,
    pub surfaces: Surfaces,

    /// The derived neutral steps, 1 to 12 at indexes 0 to 11. Screens use the roles below; these
    /// are for what has no role, such as a scrollbar thumb.
    pub neutral: [Color; 12],
    pub neutral_alpha: [Color; 12],

    pub background: Color,
    pub foreground: Color,
    pub card: Color,
    pub card_foreground: Color,
    pub popover: Color,
    pub popover_foreground: Color,
    /// The theme's accent.
    pub primary: Color,
    pub primary_foreground: Color,
    pub secondary: Color,
    pub secondary_foreground: Color,
    pub muted: Color,
    pub muted_foreground: Color,
    /// Hints and empty states: a step quieter than muted.
    pub faint_foreground: Color,
    /// The hover and highlight fill, not the brand color.
    pub accent: Color,
    pub accent_foreground: Color,

    pub destructive: Color,
    /// `*_foreground` on status colors is their text on a neutral surface; `_contrast` is text on the fill.
    pub destructive_foreground: Color,
    pub destructive_contrast: Color,
    pub success: Color,
    pub success_foreground: Color,
    pub warning: Color,
    pub warning_foreground: Color,
    pub idle: Color,

    pub border: Color,
    pub input: Color,
    pub ring: Color,
    /// The sliding part of a switch, lit whatever surface it sits on.
    pub knob: Color,
    /// The dimming behind a modal.
    pub backdrop: Color,

    /// Attachments named in a prompt, as colored words: images and other files apart at a glance.
    pub chip_image: Color,
    pub chip_file: Color,
    pub chart: [Color; 5],
    /// What a diff's added and removed lines sit on.
    pub diff_added: Color,
    pub diff_removed: Color,

    pub identity: [Identity; identity::COUNT],
    pub lighting: Lighting,
    pub radius: Radii,
    pub text: TypeScale,
}

impl Theme {
    /// The theme on screen: the appearance's colors for its scheme, or for the OS's under "system".
    pub fn resolve(appearance: &Appearance, system_dark: bool) -> Theme {
        let mode = Mode::resolve(appearance.scheme, system_dark);
        Theme::of_mode(appearance, mode)
    }

    /// One appearance of the user's theme whatever the scheme shows, for previews.
    pub fn of_mode(appearance: &Appearance, mode: Mode) -> Theme {
        let colors = if mode.is_dark() { &appearance.dark } else { &appearance.light };
        Theme::from_colors(colors, mode, appearance.font, appearance.corners, appearance.surfaces)
    }

    pub fn from_colors(colors: &ThemeColors, mode: Mode, font: InterfaceFont, corners: Corners, surfaces: Surfaces) -> Theme {
        let palette = theme_palette(colors, mode);
        let dark = mode.is_dark();
        let neutral = palette.neutral.each_ref().map(|hex| from_hex(hex));
        let neutral_alpha = palette.neutral_alpha.each_ref().map(|hex| from_hex(hex));
        let status = |scale: &radix::Scale, step| from_hex(scale.step(dark, step));
        let border = override_or(&palette.border, neutral_alpha[4]);
        let (destructive, success, warning) = (status(&radix::RED, 9), status(&radix::JADE, 9), status(&radix::AMBER, 9));
        Theme {
            mode,
            font,
            corners,
            surfaces,
            background: neutral[if dark { 0 } else { 1 }],
            foreground: neutral[11],
            card: override_or(&palette.card, neutral[if dark { 1 } else { 0 }]),
            card_foreground: neutral[11],
            popover: neutral[if dark { 2 } else { 0 }],
            popover_foreground: neutral[11],
            primary: from_hex(&palette.hue_solid),
            primary_foreground: from_hex(&palette.hue_contrast),
            secondary: neutral[2],
            secondary_foreground: neutral[11],
            muted: neutral[2],
            muted_foreground: neutral[10],
            faint_foreground: neutral[8],
            accent: neutral_alpha[3],
            accent_foreground: neutral[11],
            destructive,
            destructive_foreground: status(&radix::RED, 11),
            destructive_contrast: Color::WHITE,
            success,
            success_foreground: status(&radix::JADE, 11),
            warning,
            warning_foreground: status(&radix::AMBER, 11),
            idle: neutral[7],
            border,
            input: neutral_alpha[5],
            ring: from_hex(&palette.hue_ring),
            knob: Color::WHITE,
            // Over a dark window a light dimming disappears; it needs more to set the dialog apart.
            backdrop: black(if dark { 0.35 } else { 0.1 }),
            chip_image: status(&radix::BLUE, 11),
            chip_file: status(&radix::TEAL, 11),
            chart: [neutral[10], success, warning, destructive, neutral[8]],
            diff_added: fade(success, 0.14),
            diff_removed: fade(destructive, 0.14),
            identity: identity::identities(dark),
            lighting: Lighting::new(&LightingSource { neutral: &neutral, neutral_alpha: &neutral_alpha, border }, mode, surfaces),
            radius: Radii::for_corners(corners),
            text: TypeScale::for_font(font),
            neutral,
            neutral_alpha,
        }
    }

    pub fn is_dark(&self) -> bool {
        self.mode.is_dark()
    }

    pub fn is_flat(&self) -> bool {
        self.surfaces == Surfaces::Flat
    }

    /// The halo around what has keyboard focus: the ring color at half strength.
    pub fn focus_halo(&self) -> Color {
        fade(self.ring, 0.5)
    }

    /// A status hue's quiet fill and line, to sit a message on: Radix steps 3 and 7.
    pub fn status_wash(&self, status: Status) -> (Color, Color) {
        let scale = status.scale();
        (from_hex(scale.step(self.is_dark(), 3)), from_hex(scale.step(self.is_dark(), 7)))
    }

    /// The identity hue for anything numbered, wrapping round the eight.
    pub fn identity_for(&self, index: usize) -> Identity {
        self.identity[index % identity::COUNT]
    }
}

fn override_or(own: &Option<String>, derived: Color) -> Color {
    own.as_deref().map_or(derived, from_hex)
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Success,
    Warning,
    Danger,
    Info,
}

impl Status {
    pub(crate) fn scale(self) -> &'static radix::Scale {
        match self {
            Status::Success => &radix::JADE,
            Status::Warning => &radix::AMBER,
            Status::Danger => &radix::RED,
            Status::Info => &radix::BLUE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kosmos_contracts::{ColorScheme, default_settings};

    fn appearance() -> Appearance {
        default_settings().appearance
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (a.luminance(), b.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn the_scheme_picks_the_appearance_and_system_follows_the_os() {
        let system = Appearance { scheme: ColorScheme::System, ..appearance() };
        assert_eq!(Theme::resolve(&appearance(), false).mode, Mode::Dark);
        assert_eq!(Theme::resolve(&system, false).mode, Mode::Light);
        assert_eq!(Theme::resolve(&system, true).background, from_hex("#050506"));
        assert_eq!(Theme::resolve(&system, false).background, from_hex("#f9f9fb"));
    }

    #[test]
    fn surfaces_stack_lighter_in_the_dark_and_whiter_in_the_light() {
        let dark = Theme::of_mode(&appearance(), Mode::Dark);
        assert!(dark.background.luminance() < dark.card.luminance() && dark.card.luminance() < dark.popover.luminance());
        let light = Theme::of_mode(&appearance(), Mode::Light);
        assert!(light.card.luminance() > light.background.luminance());
        assert_eq!(light.card, light.popover);
    }

    #[test]
    fn text_stays_readable_on_every_surface_of_every_preset() {
        for preset in crate::theme_presets::THEME_PRESETS {
            for (colors, mode) in [(preset.dark(), Mode::Dark), (preset.light(), Mode::Light)] {
                let theme = Theme::from_colors(&colors, mode, InterfaceFont::Outfit, Corners::Soft, Surfaces::Textured);
                for surface in [theme.background, theme.card, theme.popover, theme.muted] {
                    assert!(contrast(theme.foreground, surface) >= 7.0, "{} {mode:?} foreground", preset.id);
                    assert!(contrast(theme.muted_foreground, surface) >= 4.5, "{} {mode:?} muted", preset.id);
                }
                // Mid-bright accents (Ocean's, Ember's) keep white text, as the palette always has.
                assert!(contrast(theme.primary_foreground, theme.primary) >= 2.5, "{} {mode:?} primary", preset.id);
            }
        }
    }

    #[test]
    fn the_users_own_colors_replace_only_what_they_name() {
        let derived = Theme::of_mode(&appearance(), Mode::Dark);
        let colors = ThemeColors { surface: Some("#222222".into()), text: Some("#eeeeee".into()), border: Some("#333333".into()), ..appearance().dark };
        let own = Theme::from_colors(&colors, Mode::Dark, InterfaceFont::Outfit, Corners::Soft, Surfaces::Textured);
        assert_eq!((own.card, own.foreground, own.border), (from_hex("#222222"), from_hex("#eeeeee"), from_hex("#333333")));
        assert_eq!(own.card_foreground, own.foreground);
        assert_eq!((own.popover, own.muted_foreground, own.input), (derived.popover, derived.muted_foreground, derived.input));
    }

    #[test]
    fn flat_surfaces_draw_their_edge_in_the_border_color() {
        let flat = Theme::of_mode(&Appearance { surfaces: Surfaces::Flat, ..appearance() }, Mode::Dark);
        assert_eq!(flat.lighting.edge, flat.border);
        assert!(flat.is_flat());
    }

    #[test]
    fn identity_hues_wrap_round() {
        let theme = Theme::of_mode(&appearance(), Mode::Light);
        assert_eq!(theme.identity_for(9), theme.identity[1]);
    }
}
