//! The components every screen is built from: rune-kit's behavior, or its headless primitives, in
//! the Kosmos look. Each is a builder that ends in `.build(&design)`, generic over the app's state
//! through its handlers, as rune-kit's are.

pub mod button;
pub mod dialog;
pub mod image_preview;
pub mod disclosure;
pub mod group;
pub mod input;
pub mod menu;
pub mod spinner;
pub mod status_bar;
pub mod tabs;
pub mod title_bar;
pub mod tooltip;

pub use button::{Button, ButtonSize, ButtonVariant};
pub use dialog::{dialog, dialog_backdrop, dialog_footer};
pub use image_preview::image_preview_scrim;
pub use disclosure::{Disclosure, disclosure_button};
pub use group::{group, group_row, row_names};
pub use input::Input;
pub use menu::{menu, radio_item};
pub use spinner::spinner;
pub use status_bar::{STATUS_BAR_HEIGHT, StatusBarItem, status_bar_icon, status_bar_item, status_bar_text};
pub use tabs::Tabs;
pub use title_bar::{TITLE_BAR_HEIGHT, plain_title_bar, title_bar};
pub use tooltip::{tooltip, tooltip_style};
