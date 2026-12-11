//! The bundled fonts: Outfit, Inter and Geist for the interface, Geist Mono for code. All are
//! under the SIL Open Font License (`assets/fonts/*-LICENSE.txt`), so the app needs no network to render.

use kosmos_contracts::InterfaceFont;
use rune::Family;

/// Every bundled face, for `AppSpec::fonts`. Variable fonts, so each covers every weight.
pub const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/Outfit-Variable.ttf"),
    include_bytes!("../assets/fonts/Inter-Variable.ttf"),
    include_bytes!("../assets/fonts/Geist-Variable.ttf"),
    include_bytes!("../assets/fonts/GeistMono-Variable.ttf"),
];

/// Code and terminals stay in this whatever the interface font is.
pub const MONO: &str = "Geist Mono";

const SYSTEM: &str = "system-ui, sans-serif";

/// The family behind an interface font setting, as Rune names it.
pub fn family_name(font: InterfaceFont) -> &'static str {
    match font {
        InterfaceFont::Outfit => "Outfit",
        InterfaceFont::Inter => "Inter",
        InterfaceFont::Geist => "Geist",
        InterfaceFont::System => SYSTEM,
    }
}

/// `(sans, mono)` for `AppSpec::families` and `Tx::set_font_families`.
pub fn families(font: InterfaceFont) -> (&'static str, &'static str) {
    (family_name(font), MONO)
}

/// Named rather than the sans slot, so a preview can set text in a font the window isn't using.
pub fn interface_family(font: InterfaceFont) -> Family {
    Family::Named(family_name(font))
}

pub const MONO_FAMILY: Family = Family::Named(MONO);
