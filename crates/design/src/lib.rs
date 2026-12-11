//! The Kosmos design system for Rune, in layers that only ever point downward: the palette derived
//! from the user's colors, the semantic [`Theme`] over it, the depth, tone and identity languages
//! that paint with the theme, and the components every screen is built from.
//!
//! A view gets everything from one [`Design`]:
//!
//! ```
//! # use kosmos_design::{Design, depth};
//! # use rune::{El, col, text};
//! # fn card(appearance: &kosmos_contracts::Appearance, system_dark: bool) -> El {
//! let design = Design::current(appearance, system_dark);
//! let theme = &design.theme;
//! depth::surface(col().radius(theme.radius.xl), theme).child(text("Usage").font(theme.text.sm).color(theme.foreground))
//! # }
//! ```

pub mod agent_logos;
pub mod brand;
pub mod color_space;
pub mod components;
pub mod conversation;
pub mod corners;
pub mod depth;
pub mod design;
pub mod fonts;
pub mod icons;
pub mod identity;
pub mod kit;
pub mod mixing;
pub mod motion;
pub mod palette;
pub mod radix;
pub mod spacing;
pub mod theme;
pub mod theme_presets;
pub mod tone;
pub mod typography;

pub use design::Design;
pub use palette::Mode;
pub use theme::Theme;
pub use theme_presets::{THEME_PRESETS, ThemePreset};
