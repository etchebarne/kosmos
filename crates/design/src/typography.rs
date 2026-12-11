//! The type scale: sizes by role, in the user's interface font, and Geist Mono for code.

use kosmos_contracts::InterfaceFont;
use rune::TextStyle;

use crate::fonts::{MONO_FAMILY, interface_family};

pub const REGULAR: f32 = 400.0;
pub const MEDIUM: f32 = 500.0;
pub const SEMIBOLD: f32 = 600.0;

/// A unit trailing a number (`42%`), sized to whatever number it follows.
pub const UNIT_SCALE: f32 = 0.82;

/// Sizes over line heights, in points. Every style is regular weight; [`weighted`] changes that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeScale {
    /// 11 / 16.5
    pub caption: TextStyle,
    /// 12 / 16
    pub xs: TextStyle,
    /// 13 / 19.5
    pub label: TextStyle,
    /// 14 / 20: the interface's body size.
    pub sm: TextStyle,
    /// 15 / 22.5
    pub title: TextStyle,
    /// 16 / 24
    pub base: TextStyle,
    /// 20 / 28
    pub xl: TextStyle,
    /// 24 / 32: the heading of a dialog's section.
    pub subheading: TextStyle,
    /// 26 / 39
    pub heading: TextStyle,
    /// 52 / 78
    pub display: TextStyle,
    /// 13 / 19.5, in Geist Mono.
    pub mono: TextStyle,
}

/// A terminal's cells: Geist Mono at the old terminal's 12 points, on lines that leave no gap
/// between one row's block characters and the next's.
pub const TERMINAL: TextStyle = TextStyle::new(12.0, REGULAR).family(MONO_FAMILY).lh(15.0);

impl TypeScale {
    pub fn for_font(font: InterfaceFont) -> TypeScale {
        let sized = |size: f32, line: f32| TextStyle::new(size, REGULAR).family(interface_family(font)).lh(line);
        TypeScale {
            caption: sized(11.0, 16.5),
            xs: sized(12.0, 16.0),
            label: sized(13.0, 19.5),
            sm: sized(14.0, 20.0),
            title: sized(15.0, 22.5),
            base: sized(16.0, 24.0),
            xl: sized(20.0, 28.0),
            subheading: sized(24.0, 32.0),
            heading: sized(26.0, 39.0),
            display: sized(52.0, 78.0),
            mono: TextStyle::new(13.0, REGULAR).family(MONO_FAMILY).lh(19.5),
        }
    }
}

pub const fn weighted(style: TextStyle, weight: f32) -> TextStyle {
    TextStyle { weight, ..style }
}

pub const fn medium(style: TextStyle) -> TextStyle {
    weighted(style, MEDIUM)
}

/// Headings set a little closer, as `tracking-tight` did: a fortieth of an em.
pub fn tight(style: TextStyle) -> TextStyle {
    TextStyle { tracking: -style.size / 40.0, ..style }
}

/// `style` in the mono face, for a command or a path among interface text.
pub const fn mono(style: TextStyle) -> TextStyle {
    style.family(MONO_FAMILY)
}

/// The style of a unit set after a number in `number`'s style.
pub fn unit(number: TextStyle) -> TextStyle {
    TextStyle { size: number.size * UNIT_SCALE, ..number }
}

/// Digits of one width, so a number that changes doesn't move what follows it.
pub const fn tabular(style: TextStyle) -> TextStyle {
    style.features("'tnum' 1")
}
