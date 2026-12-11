//! The theme and the kit built from it, together: what a view asks for once and paints with.

use std::cell::RefCell;
use std::rc::Rc;

use kosmos_contracts::Appearance;
use rune_kit::Kit;

use crate::kit::kit;
use crate::theme::Theme;

#[derive(Debug, Clone)]
pub struct Design {
    pub theme: Theme,
    /// For rune-kit's own components: `Select::new(..).build(&design.kit, layer)`.
    pub kit: Kit,
    /// The kit as an [`Input`](crate::components::Input) needs it: rune-kit sets a placeholder
    /// in its faint text, the theme in its muted one.
    pub(crate) field_kit: Kit,
}

impl Design {
    pub fn new(theme: Theme) -> Design {
        let kit = kit(&theme);
        let field_kit = Kit { c: rune_kit::Palette { text_faint: theme.muted_foreground, ..kit.c }, ..kit.clone() };
        Design { kit, field_kit, theme }
    }

    /// The design for the user's appearance, given whether the OS is dark (`cx.system_dark()`).
    /// Deriving it costs a palette and a kit, so the last one is kept: a view can ask every frame.
    pub fn current(appearance: &Appearance, system_dark: bool) -> Rc<Design> {
        thread_local! {
            static LAST: RefCell<Option<(Appearance, bool, Rc<Design>)>> = const { RefCell::new(None) };
        }
        LAST.with_borrow_mut(|last| match last {
            Some((seen, dark, design)) if seen == appearance && *dark == system_dark => Rc::clone(design),
            _ => {
                let design = Rc::new(Design::new(Theme::resolve(appearance, system_dark)));
                *last = Some((appearance.clone(), system_dark, Rc::clone(&design)));
                design
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kosmos_contracts::{ColorScheme, default_settings};

    #[test]
    fn the_same_appearance_is_derived_once() {
        let appearance = Appearance { scheme: ColorScheme::System, ..default_settings().appearance };
        let first = Design::current(&appearance, true);
        assert!(Rc::ptr_eq(&first, &Design::current(&appearance, true)));
        let light = Design::current(&appearance, false);
        assert!(!Rc::ptr_eq(&first, &light) && !light.theme.is_dark() && !light.kit.dark);
    }
}
