//! A row of text options in a sunken track; the picked one is a raised key.

use kosmos_app::Kosmos;
use kosmos_contracts::InterfaceFont;
use kosmos_design::motion::eased_hover;
use kosmos_design::spacing::{ICON, space};
use kosmos_design::typography::medium;
use kosmos_design::{Design, Theme, depth, fonts};
use rune::{El, Icon, TextStyle, Tx, icon, row, text};
use rune_kit::headless::{Segmented, SegmentedItem, SegmentedItemState};

#[derive(Clone, Copy)]
pub struct Choice<Value> {
    pub value: Value,
    pub label: &'static str,
    glyph: Option<&'static Icon>,
    font: Option<InterfaceFont>,
}

impl<Value> Choice<Value> {
    pub const fn new(value: Value, label: &'static str) -> Self {
        Choice { value, label, glyph: None, font: None }
    }

    pub const fn with_glyph(value: Value, label: &'static str, glyph: &'static Icon) -> Self {
        Choice { value, label, glyph: Some(glyph), font: None }
    }

    /// Sets the label in `font`, so a font is chosen by how it looks.
    pub const fn set_in(value: Value, label: &'static str, font: InterfaceFont) -> Self {
        Choice { value, label, glyph: None, font: Some(font) }
    }
}

/// How one segment is drawn, apart from its state.
#[derive(Clone, Copy)]
struct Face {
    glyph: Option<&'static Icon>,
    font: Option<InterfaceFont>,
}

/// `label` names the group for screen readers; `changed` hears the value picked.
pub fn segmented_choices<Value: Copy + PartialEq + 'static>(
    key: &str,
    label: &str,
    choices: &[Choice<Value>],
    value: Value,
    design: &Design,
    changed: impl Fn(&mut Kosmos, Value, &mut Tx) + 'static,
) -> El {
    let theme = design.theme.clone();
    let faces: Vec<Face> = choices.iter().map(|choice| Face { glyph: choice.glyph, font: choice.font }).collect();
    let values: Vec<Value> = choices.iter().map(|choice| choice.value).collect();
    let track = depth::well(row().gap(space(0.5)).padding(space(0.5)).radius(theme.radius.lg).self_start(), &theme);
    Segmented::new(key)
        .label(label)
        .selected_opt(choices.iter().position(|choice| choice.value == value))
        .items(choices.iter().enumerate().map(|(index, choice)| SegmentedItem::new(index.to_string(), choice.label)))
        .container(track)
        .render_item(move |state| segment(&state, faces[state.index], &theme))
        .on_select_tx(move |state: &mut Kosmos, index, _, tx| {
            if let Some(picked) = values.get(index) {
                changed(state, *picked, tx);
            }
        })
        .build()
}

fn segment(state: &SegmentedItemState<'_>, face: Face, theme: &Theme) -> El {
    let boxed = row().h(space(8.0)).center_y().gap(space(2.0)).px(space(3.5)).radius(theme.radius.md).focus_ring(3.0, 0.0, theme.focus_halo());
    let faced = if state.selected { depth::control(boxed, theme) } else { eased_hover(boxed.hover_group()) };
    let glyph = face.glyph.map(|glyph| ink(icon(glyph, ICON), state.selected, theme));
    faced.children(glyph).child(ink(text(state.label).font(label_style(face.font, theme)), state.selected, theme))
}

fn label_style(font: Option<InterfaceFont>, theme: &Theme) -> TextStyle {
    let style = medium(theme.text.sm);
    font.map_or(style, |font| style.family(fonts::interface_family(font)))
}

/// Quiet until picked, brightening while the pointer is on its segment.
fn ink(e: El, selected: bool, theme: &Theme) -> El {
    if selected { e.color(theme.foreground) } else { e.color(theme.muted_foreground).group_color(theme.foreground) }
}
