//! Starting points: picking one sets both appearances, and any color can be changed after.

use kosmos_contracts::ThemeColors;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePreset {
    pub id: &'static str,
    pub label: &'static str,
    /// `(background, accent)` of each appearance.
    light: (&'static str, &'static str),
    dark: (&'static str, &'static str),
}

impl ThemePreset {
    pub fn light(&self) -> ThemeColors {
        derived(self.light)
    }

    pub fn dark(&self) -> ThemeColors {
        derived(self.dark)
    }
}

fn derived((background, accent): (&str, &str)) -> ThemeColors {
    ThemeColors { background: background.into(), accent: accent.into(), surface: None, text: None, border: None }
}

const fn preset(id: &'static str, label: &'static str, light: (&'static str, &'static str), dark: (&'static str, &'static str)) -> ThemePreset {
    ThemePreset { id, label, light, dark }
}

/// The first is the default appearance's colors.
pub const THEME_PRESETS: &[ThemePreset] = &[
    preset("void", "Void", ("#f9f9fb", "#1c2024"), ("#050506", "#ededef")),
    preset("ocean", "Ocean", ("#f3f7fb", "#0d74ce"), ("#0a111c", "#3b9eff")),
    preset("dusk", "Dusk", ("#f8f6fc", "#6e56cf"), ("#13111b", "#9b8afb")),
    preset("forest", "Forest", ("#f4f8f5", "#218358"), ("#0c1310", "#3dd68c")),
    preset("ember", "Ember", ("#fbf6f3", "#d9480f"), ("#15100d", "#ff7a45")),
    preset("rose", "Rose", ("#fcf5f8", "#c2185b"), ("#170f13", "#f76b9c")),
    preset("dune", "Dune", ("#faf8f2", "#9a5b00"), ("#13110d", "#ffc53d")),
    preset("graphite", "Graphite", ("#f5f5f5", "#2a2a2a"), ("#161616", "#e0e0e0")),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color_space::is_hex_color;
    use kosmos_contracts::default_settings;

    #[test]
    fn the_first_preset_is_the_default_appearance() {
        let appearance = default_settings().appearance;
        assert_eq!((THEME_PRESETS[0].light(), THEME_PRESETS[0].dark()), (appearance.light, appearance.dark));
    }

    #[test]
    fn every_preset_is_made_of_colors_the_server_accepts() {
        for preset in THEME_PRESETS {
            for colors in [preset.light(), preset.dark()] {
                assert!(is_hex_color(&colors.background) && is_hex_color(&colors.accent), "{}", preset.id);
            }
        }
    }
}
