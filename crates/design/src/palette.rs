//! The palette one appearance derives from a background and an accent: all twelve neutral steps in
//! OKLCH, their translucent twins, and the accent with the text that stays legible on it.

use kosmos_contracts::{ColorScheme, ThemeColors};

use crate::color_space::{Oklch, hex_to_oklch, oklch_to_hex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Dark,
    Light,
}

impl Mode {
    /// The appearance on screen for a scheme: the one asked for, or the OS's under "system".
    pub fn resolve(scheme: ColorScheme, system_dark: bool) -> Mode {
        match scheme {
            ColorScheme::Dark => Mode::Dark,
            ColorScheme::Light => Mode::Light,
            ColorScheme::System if system_dark => Mode::Dark,
            ColorScheme::System => Mode::Light,
        }
    }

    pub fn is_dark(self) -> bool {
        self == Mode::Dark
    }
}

/// Lightness (OKLCH) of the neutral steps, after Radix's slate. Surfaces (1 to 8) are offsets from
/// the user's background, so they keep its character; solids (9, 10) and text (11, 12) are fixed so
/// they stay readable whatever the background is.
struct Steps {
    surfaces: [f64; 8],
    solids: [f64; 2],
    text: [f64; 2],
}

const DARK: Steps = Steps { surfaces: [0.0, 0.032, 0.072, 0.102, 0.132, 0.167, 0.222, 0.302], solids: [0.56, 0.6], text: [0.78, 0.945] };
const LIGHT: Steps = Steps { surfaces: [0.012, 0.0, -0.025, -0.05, -0.072, -0.095, -0.13, -0.19], solids: [0.6, 0.56], text: [0.5, 0.22] };

/// How strongly each alpha step covers the background, after Radix's slate alpha scale.
const DARK_ALPHAS: [f64; 12] = [0.0, 0.035, 0.075, 0.11, 0.14, 0.18, 0.24, 0.34, 0.43, 0.48, 0.71, 0.93];
const LIGHT_ALPHAS: [f64; 12] = [0.012, 0.025, 0.055, 0.085, 0.115, 0.15, 0.2, 0.3, 0.46, 0.5, 0.61, 0.88];

/// What a theme's colors come to, as `#rrggbb` (`#rrggbbaa` where translucent).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    /// Steps 1 to 12; the last is the user's text color when they set one.
    pub neutral: [String; 12],
    pub neutral_alpha: [String; 12],
    pub hue_solid: String,
    pub hue_contrast: String,
    pub hue_ring: String,
    /// The user's own card and border colors, over what the theme would derive.
    pub card: Option<String>,
    pub border: Option<String>,
}

/// The palette one appearance derives from its colors: every neutral step, the accent and any overrides.
pub fn theme_palette(colors: &ThemeColors, mode: Mode) -> Palette {
    let mut neutral = neutral_scale(&colors.background, mode);
    if let Some(text) = &colors.text {
        neutral[11] = text.clone();
    }
    Palette {
        neutral,
        neutral_alpha: alpha_scale(&colors.background, mode),
        hue_solid: colors.accent.clone(),
        hue_contrast: accent_contrast(&colors.accent),
        hue_ring: format!("{}80", colors.accent),
        card: colors.surface.clone(),
        border: colors.border.clone(),
    }
}

/// Twelve solid steps, with the background itself where the theme paints it (1 dark, 2 light).
pub fn neutral_scale(background: &str, mode: Mode) -> [String; 12] {
    let base = hex_to_oklch(background);
    let steps = if mode.is_dark() { &DARK } else { &LIGHT };
    let mut scale: [String; 12] = std::array::from_fn(|index| match index {
        0..8 => tinted(base, base.l + steps.surfaces[index], base.c),
        8..10 => tinted(base, steps.solids[index - 8], base.c * 0.8),
        _ => tinted(base, steps.text[index - 10], (base.c * 0.3).min(0.015)),
    });
    scale[if mode.is_dark() { 0 } else { 1 }] = background.to_owned();
    scale
}

/// Twelve translucent steps: the theme's text color at rising strength, for fills and borders over anything.
pub fn alpha_scale(background: &str, mode: Mode) -> [String; 12] {
    let base = hex_to_oklch(background);
    let ink = tinted(base, if mode.is_dark() { 1.0 } else { 0.0 }, base.c.min(0.03));
    let alphas = if mode.is_dark() { DARK_ALPHAS } else { LIGHT_ALPHAS };
    alphas.map(|alpha| format!("{ink}{:02x}", (alpha * 255.0).round() as u8))
}

/// Bright accents (white, amber, lime) need dark text to stay legible.
fn accent_contrast(accent: &str) -> String {
    let color = hex_to_oklch(accent);
    if color.l > 0.72 { oklch_to_hex(Oklch { l: 0.18, c: color.c.min(0.03), h: color.h }) } else { "#ffffff".to_owned() }
}

fn tinted(base: Oklch, lightness: f64, chroma: f64) -> String {
    oklch_to_hex(Oklch { l: lightness, c: chroma, h: base.h })
}

/// The color behind the page and the window buttons' color, for the window's own chrome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowColors {
    pub background: String,
    pub symbols: String,
}

pub fn window_colors(colors: &ThemeColors, mode: Mode) -> WindowColors {
    let [.., symbols, _] = neutral_scale(&colors.background, mode);
    WindowColors { background: colors.background.clone(), symbols }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color_space::is_hex_color;

    fn colors(background: &str, accent: &str) -> ThemeColors {
        ThemeColors { background: background.into(), accent: accent.into(), surface: None, text: None, border: None }
    }

    fn lightness(scale: &[String]) -> Vec<f64> {
        scale.iter().map(|hex| hex_to_oklch(hex).l).collect()
    }

    #[test]
    fn puts_the_background_exactly_where_the_theme_paints_it() {
        for (mode, background, step) in [(Mode::Dark, "#050506", 0), (Mode::Dark, "#13111b", 0), (Mode::Light, "#f9f9fb", 1), (Mode::Light, "#faf8f2", 1)] {
            let scale = neutral_scale(background, mode);
            assert_eq!(scale.len(), 12);
            assert_eq!(scale[step], background);
            assert!(scale.iter().all(|hex| is_hex_color(hex)));
        }
    }

    #[test]
    fn runs_from_the_background_toward_the_text_in_a_dark_theme() {
        let lightness = lightness(&neutral_scale("#0a111c", Mode::Dark));
        assert!(lightness.is_sorted(), "{lightness:?}");
    }

    #[test]
    fn runs_from_the_background_toward_the_text_in_a_light_theme() {
        let lightness = lightness(&neutral_scale("#f3f7fb", Mode::Light)[1..]);
        assert!(lightness.is_sorted_by(|a, b| a >= b), "{lightness:?}");
    }

    #[test]
    fn gives_bright_accents_dark_text_and_dark_accents_white_text() {
        assert_ne!(theme_palette(&colors("#050506", "#ffc53d"), Mode::Dark).hue_contrast, "#ffffff");
        assert_ne!(theme_palette(&colors("#050506", "#ededef"), Mode::Dark).hue_contrast, "#ffffff");
        assert_eq!(theme_palette(&colors("#f9f9fb", "#0d74ce"), Mode::Light).hue_contrast, "#ffffff");
    }

    #[test]
    fn applies_overrides_over_what_it_derived_and_only_those_it_was_given() {
        let derived = theme_palette(&colors("#050506", "#3b9eff"), Mode::Dark);
        assert_eq!(derived.card, None);
        let overridden = theme_palette(
            &ThemeColors { surface: Some("#222222".into()), text: Some("#eeeeee".into()), border: Some("#333333".into()), ..colors("#050506", "#3b9eff") },
            Mode::Dark,
        );
        assert_eq!(overridden.card.as_deref(), Some("#222222"));
        assert_eq!(overridden.neutral[11], "#eeeeee");
        assert_eq!(overridden.border.as_deref(), Some("#333333"));
        assert_eq!(overridden.neutral[..11], derived.neutral[..11]);
    }

    #[test]
    fn alpha_steps_are_the_ink_at_rising_strength() {
        for mode in [Mode::Dark, Mode::Light] {
            let scale = alpha_scale("#0a111c", mode);
            let strengths: Vec<&str> = scale.iter().map(|color| &color[7..]).collect();
            assert!(scale.iter().all(|color| color.len() == 9 && color[..7] == scale[0][..7]));
            assert!(strengths.is_sorted(), "{strengths:?}");
        }
        assert_eq!(&alpha_scale("#050506", Mode::Dark)[0][7..], "00");
    }

    #[test]
    fn pure_black_and_white_backgrounds_stay_in_range() {
        for (background, mode) in [("#000000", Mode::Dark), ("#ffffff", Mode::Light), ("#ffffff", Mode::Dark), ("#000000", Mode::Light)] {
            assert!(neutral_scale(background, mode).iter().all(|hex| is_hex_color(hex)));
        }
    }

    #[test]
    fn the_ring_is_the_accent_at_half_strength() {
        assert_eq!(theme_palette(&colors("#050506", "#3b9eff"), Mode::Dark).hue_ring, "#3b9eff80");
    }

    #[test]
    fn window_symbols_are_the_muted_text_step() {
        let chrome = window_colors(&colors("#050506", "#ededef"), Mode::Dark);
        assert_eq!(chrome.background, "#050506");
        assert_eq!(chrome.symbols, neutral_scale("#050506", Mode::Dark)[10]);
    }

    #[test]
    fn the_scheme_wins_over_the_system_unless_it_follows_it() {
        assert_eq!(Mode::resolve(ColorScheme::Dark, false), Mode::Dark);
        assert_eq!(Mode::resolve(ColorScheme::Light, true), Mode::Light);
        assert_eq!(Mode::resolve(ColorScheme::System, true), Mode::Dark);
        assert_eq!(Mode::resolve(ColorScheme::System, false), Mode::Light);
    }
}
