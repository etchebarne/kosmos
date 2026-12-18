//! What a picture opened over the whole window stands on. The picture itself, its zoom bar and
//! its gestures are rune-kit's `Preview`.

use rune::{El, Transition, el};

use crate::motion;
use crate::theme::Theme;

/// The window behind an opened picture, dimmed well past a dialog's scrim so the picture is all
/// there is to look at. Push it before the preview.
pub fn image_preview_scrim(key: &str, theme: &Theme) -> El {
    el().key(format!("{key}-scrim"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(theme.background)
        .opacity(0.92)
        .transition(Transition::opacity().springs(motion::DIALOG))
        .a11y_hidden()
}
