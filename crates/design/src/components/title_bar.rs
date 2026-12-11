//! The window's title bar, drawn by the app so it matches it. The OS keeps its window buttons over
//! it, and Rune says where (`Cx::chrome_insets`); the bar moves the window wherever nothing in it
//! takes the press.

use rune::{ChromeInsets, El, text};
use rune_kit::shell::WindowTitlebar;

use crate::design::Design;
use crate::spacing::space;
use crate::typography::medium;

/// How tall the title bar is where the platform leaves the height to the app.
pub const TITLE_BAR_HEIGHT: f32 = space(10.0);

/// The bar to fill: `.leading(..)`, `.center(..)`, `.trailing(..)`, then `.build(&design.kit)`.
pub fn title_bar(key: &str, insets: ChromeInsets, design: &Design) -> WindowTitlebar {
    let bar = WindowTitlebar::from_insets(insets).key(key).fill(design.theme.background);
    if insets.height > 0.0 { bar } else { bar.height(TITLE_BAR_HEIGHT) }
}

/// The bar of a screen with nothing of its own to put there: the app's name, quietly.
pub fn plain_title_bar(insets: ChromeInsets, design: &Design) -> El {
    let theme = &design.theme;
    let name = text("Kosmos").font(medium(theme.text.xs)).color(theme.muted_foreground).nowrap();
    title_bar("title-bar", insets, design).center(name).build(&design.kit)
}
