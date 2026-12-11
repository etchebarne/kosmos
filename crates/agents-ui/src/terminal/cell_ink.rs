//! What a terminal cell's attributes come to in the theme: the colour of its glyph, how the
//! glyph is set, and what fills the cell behind it.

use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::{Color as CellColor, NamedColor};
use rune::Color;
use rune_kit::{AnsiColor, AnsiPalette};

/// How far a dim glyph goes toward what is behind it, as xterm's half-strength text.
const DIM: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ink {
    pub color: Color,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

/// The cell's ink and, where it differs from the terminal's own background, its fill.
pub fn cell_ink(cell: &Cell, palette: &AnsiPalette) -> (Ink, Option<Color>) {
    let flags = cell.flags;
    let bold = flags.contains(Flags::BOLD);
    let (glyph, fill) = (foreground(cell.fg, bold, palette), background(cell.bg, palette));
    let (glyph, fill) = if flags.contains(Flags::INVERSE) { (fill.unwrap_or(palette.default_bg), Some(glyph)) } else { (glyph, fill) };
    let color = if flags.contains(Flags::DIM) { glyph.mix(fill.unwrap_or(palette.default_bg), DIM) } else { glyph };
    let ink = Ink { color, bold, italic: flags.contains(Flags::ITALIC), underline: flags.intersects(Flags::ALL_UNDERLINES), strike: flags.contains(Flags::STRIKEOUT) };
    (ink, fill)
}

fn foreground(color: CellColor, bold: bool, palette: &AnsiPalette) -> Color {
    match color {
        // Bold text in one of the eight base colours is drawn in its bright twin, as xterm does.
        CellColor::Named(named) if bold && (named as usize) < 8 => palette.resolve_index(named as u8 + 8),
        other => resolve(other, palette).unwrap_or(palette.default_bg),
    }
}

fn background(color: CellColor, palette: &AnsiPalette) -> Option<Color> {
    resolve(color, palette)
}

/// The theme's colour for a cell colour; none for the terminal's own background.
fn resolve(color: CellColor, palette: &AnsiPalette) -> Option<Color> {
    match color {
        CellColor::Named(named) => resolve_named(named, palette),
        CellColor::Indexed(index) => Some(palette.resolve_index(index)),
        CellColor::Spec(rgb) => Some(palette.resolve(AnsiColor::Rgb(rgb.r, rgb.g, rgb.b))),
    }
}

fn resolve_named(named: NamedColor, palette: &AnsiPalette) -> Option<Color> {
    let dimmed = |color: Color| color.mix(palette.default_bg, DIM);
    let index = named as usize;
    match named {
        NamedColor::Background => None,
        NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::Cursor => Some(palette.default_fg),
        NamedColor::DimForeground => Some(dimmed(palette.default_fg)),
        _ if index < 16 => Some(palette.colors[index]),
        _ => Some(dimmed(palette.colors[index.saturating_sub(NamedColor::DimBlack as usize).min(7)])),
    }
}

/// A cell colour as a number, for telling whether a row changed.
pub fn color_code(color: CellColor) -> u32 {
    match color {
        CellColor::Named(named) => named as u32,
        CellColor::Indexed(index) => 0x1_0000 | u32::from(index),
        CellColor::Spec(rgb) => 0x100_0000 | u32::from(rgb.r) << 16 | u32::from(rgb.g) << 8 | u32::from(rgb.b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::emulator::{Emulator, GridSize};

    fn palette() -> AnsiPalette {
        AnsiPalette::neutral(true)
    }

    /// The ink and fill of the first cell after `output` is drawn.
    fn first(output: &str) -> (Ink, Option<Color>) {
        let mut emulator = Emulator::new(GridSize { cols: 8, rows: 2 });
        emulator.write(output);
        let cell = emulator.row(0).next().expect("a first cell").clone();
        cell_ink(&cell, &palette())
    }

    #[test]
    fn plain_text_is_the_default_ink_on_no_fill() {
        let (ink, fill) = first("x");
        assert_eq!((ink.color, fill), (palette().default_fg, None));
        assert!(!ink.bold && !ink.italic && !ink.underline && !ink.strike);
    }

    #[test]
    fn the_sixteen_colours_come_from_the_palette() {
        assert_eq!(first("\x1b[32mx").0.color, palette().colors[2]);
        assert_eq!(first("\x1b[92mx").0.color, palette().colors[10]);
        assert_eq!(first("\x1b[44mx").1, Some(palette().colors[4]));
    }

    #[test]
    fn bold_base_colours_brighten() {
        let (ink, _) = first("\x1b[1;31mx");
        assert!(ink.bold);
        assert_eq!(ink.color, palette().colors[9]);
        assert_eq!(first("\x1b[1mx").0.color, palette().default_fg, "the default ink only gets heavier");
    }

    #[test]
    fn the_extended_and_true_colours_are_their_own() {
        assert_eq!(first("\x1b[38;5;208mx").0.color, palette().resolve_index(208));
        assert_eq!(first("\x1b[38;2;10;20;30mx").0.color, palette().resolve(AnsiColor::Rgb(10, 20, 30)));
        assert_eq!(first("\x1b[48;2;10;20;30mx").1, Some(palette().resolve(AnsiColor::Rgb(10, 20, 30))));
    }

    #[test]
    fn inverse_swaps_the_ink_with_what_is_behind_it() {
        let (ink, fill) = first("\x1b[7mx");
        assert_eq!((ink.color, fill), (palette().default_bg, Some(palette().default_fg)));
        let (ink, fill) = first("\x1b[7;31;44mx");
        assert_eq!((ink.color, fill), (palette().colors[4], Some(palette().colors[1])));
    }

    #[test]
    fn dim_text_goes_halfway_to_its_background() {
        let (ink, _) = first("\x1b[2mx");
        assert_eq!(ink.color, palette().default_fg.mix(palette().default_bg, DIM));
    }

    #[test]
    fn the_set_of_the_glyph_follows_its_attributes() {
        let (ink, _) = first("\x1b[3;4;9mx");
        assert!(ink.italic && ink.underline && ink.strike && !ink.bold);
        assert!(first("\x1b[4:3mx").0.underline, "a curly underline is still an underline");
    }

    #[test]
    fn different_colours_have_different_codes() {
        use alacritty_terminal::vte::ansi::Rgb;
        let codes = [CellColor::Named(NamedColor::Red), CellColor::Indexed(1), CellColor::Spec(Rgb { r: 0, g: 0, b: 1 }), CellColor::Named(NamedColor::Background)];
        let coded: std::collections::BTreeSet<u32> = codes.into_iter().map(color_code).collect();
        assert_eq!(coded.len(), 4);
    }
}
