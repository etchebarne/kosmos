//! Dialogs: rune-kit's `Dialog` (focus trap, Escape, scrim, close button) set up the Kosmos way.
//! The kit already gives its panel the overlay depth, the popover fill and the backdrop.

use rune::{El, Transition, el, row};
use rune_kit::{Dialog, IconButtonVariant};

use crate::design::Design;
use crate::mixing::fade;
use crate::motion;
use crate::spacing::space;

/// The widest a dialog gets before its content wraps.
const WIDTH: f32 = 384.0;

/// How much the window behind a dialog blurs: the web's `backdrop-blur-xs`.
const BACKDROP_BLUR: f32 = 4.0;

/// A dialog as tall as its content, with a ghost close button and a quiet footer band. Add
/// `.open(..)`, `.description(..)`, `.child(..)`, `.footer(dialog_footer(..))` and `.on_close(..)`,
/// then `.build(&design.kit, layer)`.
pub fn dialog(key: impl Into<String>, title: impl Into<String>, design: &Design) -> Dialog {
    Dialog::new(key, title)
        .width(WIDTH)
        .fit()
        .body_padded(true)
        .close_label("Close")
        .close_variant(IconButtonVariant::Ghost)
        .footer_fill(fade(design.theme.muted, 0.5))
}

/// A dialog's actions, at its trailing edge.
pub fn dialog_footer(actions: impl IntoIterator<Item = El>) -> El {
    row().w_full().justify_end().gap(space(2.0)).children(actions)
}

/// The window behind an open dialog, blurred so the dialog stands apart from it. Push it before
/// the dialog's `.build(..)`: the kit's scrim dims on top, and presses still go to that scrim.
pub fn dialog_backdrop(key: &str) -> El {
    el().key(format!("{key}-backdrop"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .backdrop_blur(BACKDROP_BLUR)
        .transition(Transition::opacity().springs(motion::DIALOG))
        .a11y_hidden()
}
