//! A labelled swatch that opens a color picker.

use kosmos_app::Kosmos;
use kosmos_contracts::ThemeColors;
use kosmos_design::components::{Button, ButtonSize, ButtonVariant};
use kosmos_design::mixing::from_hex;
use kosmos_design::spacing::space;
use kosmos_design::{Design, Mode, Theme, depth, fonts, icons};
use rune::{El, TextEdit, Tx, col, el, row, text};
use rune_kit::{ColorPicker, Hsv, Placement, Popover, headless};

use super::colors::{ColorRole, ColorsEditor, close_picker, derive_again, pick, toggle_picker};
use crate::field::field_label;

const PICKER_WIDTH: f32 = 240.0;
const PICKER_HEIGHT: f32 = 144.0;
/// Wide enough for a hex code, so the swatch doesn't move between "Auto" and a color.
const VALUE_WIDTH: f32 = 64.0;

/// `open` is the picker's color and hex field while this role's picker is showing.
pub fn color_field(role: ColorRole, colors: &ThemeColors, mode: Mode, open: Option<(Hsv, &TextEdit)>, design: &Design, layer: &mut Vec<El>) -> El {
    let theme = &design.theme;
    let key = format!("settings-color-{}", role.label().to_lowercase());
    let trigger = swatch_button(role, colors, mode, open.is_some(), &key, theme);
    let popover = Popover::new(key.clone())
        .trigger(trigger)
        .open(open.is_some())
        .placement(Placement::BottomEnd)
        .gutter(space(1.5))
        .padding(space(3.0))
        .label(role.label())
        .on_close(close_picker);
    let popover = match open {
        Some((hsv, hex)) => popover.child(picker(hsv, hex, mode, design)),
        None => popover,
    };
    let controls = row().center_y().gap(space(1.5)).children(reset_button(role, colors, mode, &key, design)).child(popover.build(&design.kit, layer));
    row().w_full().center_y().justify_between().gap(space(4.0)).py(space(2.5)).child(names(role, theme)).child(controls)
}

fn names(role: ColorRole, theme: &Theme) -> El {
    let description = role.description().map(|description| text(description).font(theme.text.sm).color(theme.muted_foreground));
    col().min_w(0.0).shrink().child(field_label(role.label(), theme)).children(description)
}

/// Offered only for a color the user set that can go back to being derived.
fn reset_button(role: ColorRole, colors: &ThemeColors, mode: Mode, key: &str, design: &Design) -> Option<El> {
    (role.derivable() && role.value(colors).is_some()).then(|| {
        Button::icon(&icons::ROTATE_CCW, format!("Derive {} again", role.label().to_lowercase()))
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::IconSm)
            .key(format!("{key}-reset"))
            .on_press(move |state: &mut Kosmos, tx: &mut Tx| derive_again(state, tx, role, mode))
            .build(design)
    })
}

fn swatch_button(role: ColorRole, colors: &ThemeColors, mode: Mode, open: bool, key: &str, theme: &Theme) -> El {
    let shown = role.shown(colors, mode);
    let value = role.value(colors);
    let name = format!("{}: {}", role.label(), value.unwrap_or("derived"));
    // The swatch shows the user's own color, which is data rather than styling.
    let swatch = el().size(space(6.0), space(6.0)).radius(theme.radius.md).fill(from_hex(&shown)).border(1.0, theme.input).a11y_hidden();
    let code = match value {
        Some(hex) => text(hex.to_uppercase()).font(theme.text.xs.family(fonts::MONO_FAMILY)).color(theme.foreground),
        None => text("Auto").font(theme.text.sm).color(theme.muted_foreground),
    };
    let face = row().key(format!("{key}-swatch")).h(space(8.0)).center_y().gap(space(2.0)).pl(space(1.0)).pr(space(2.5)).radius(theme.radius.lg);
    let well = depth::well(face, theme).focus_ring(3.0, 0.0, theme.focus_halo()).child(swatch).child(code.w(VALUE_WIDTH));
    headless::Button::new(well).label(name).expanded(open).on_press(move |state: &mut Kosmos| toggle_picker(state, role, mode)).build()
}

/// Saturation and brightness on a square, hue on a strip, and the hex code.
fn picker(hsv: Hsv, hex: &TextEdit, mode: Mode, design: &Design) -> El {
    ColorPicker::new(hsv)
        .size(PICKER_WIDTH, PICKER_HEIGHT)
        .hex_field(hex, |state: &mut Kosmos| &mut state.features.get_mut::<ColorsEditor>().hex)
        .on_change(move |state: &mut Kosmos, hsv, tx| pick(state, tx, hsv, mode))
        .build(&design.kit)
}
