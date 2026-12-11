//! Tooltips: rune-kit's `Tooltip` in the inverse of the surface it floats over. What names an
//! icon-only control for everyone belongs here or in an accessible label, never a native title.

use rune::El;
use rune_kit::{Tooltip, TooltipAppearance, TooltipStyle};

use crate::design::Design;
use crate::motion::POPUP;
use crate::spacing::space;

/// The widest a tooltip gets before its text wraps.
const MAX_WIDTH: f32 = 320.0;

pub fn tooltip_style(design: &Design) -> TooltipStyle {
    let theme = &design.theme;
    TooltipStyle::from_kit(&design.kit, TooltipAppearance::Compact)
        .fill(theme.foreground)
        .ink(theme.background)
        .font(theme.text.xs)
        .radius(theme.radius.md)
        .padding(space(3.0), space(1.5))
        .max_width(MAX_WIDTH)
        .shadows([])
        .motion(POPUP)
}

/// `trigger`, with `label` shown beside it while the pointer rests on it or it has focus.
pub fn tooltip(key: impl Into<String>, trigger: El, label: impl Into<String>, design: &Design, layer: &mut Vec<El>) -> El {
    Tooltip::new(key).trigger(trigger).label(label).render(&tooltip_style(design), layer)
}
