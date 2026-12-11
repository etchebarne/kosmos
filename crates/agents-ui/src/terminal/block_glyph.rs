//! Unicode's block elements (U+2580 to U+259F) as rectangles. Drawn as shapes instead of from the
//! font, they fill their cell exactly, so a QR code or a progress bar has no seams between cells.

/// The filled parts of a cell, each `[x, y, width, height]` as fractions of the cell, and how
/// strongly they are inked (the shades ░ ▒ ▓ are a full cell at part strength).
#[derive(Debug, Clone, PartialEq)]
pub struct BlockGlyph {
    pub parts: Vec<[f32; 4]>,
    pub strength: f32,
}

const FULL: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
const UPPER_LEFT: u8 = 1;
const UPPER_RIGHT: u8 = 2;
const LOWER_LEFT: u8 = 4;
const LOWER_RIGHT: u8 = 8;

pub fn block_glyph(char: char) -> Option<BlockGlyph> {
    let eighths = |count: u32| count as f32 / 8.0;
    let solid = |part: [f32; 4]| BlockGlyph { parts: vec![part], strength: 1.0 };
    let code = char as u32;
    Some(match code {
        0x2580 => solid([0.0, 0.0, 1.0, 0.5]),
        0x2581..=0x2588 => solid(lower(eighths(code - 0x2580))),
        0x2589..=0x258F => solid([0.0, 0.0, eighths(0x2590 - code), 1.0]),
        0x2590 => solid([0.5, 0.0, 0.5, 1.0]),
        0x2591..=0x2593 => BlockGlyph { parts: vec![FULL], strength: (code - 0x2590) as f32 * 0.25 },
        0x2594 => solid([0.0, 0.0, 1.0, eighths(1)]),
        0x2595 => solid([eighths(7), 0.0, eighths(1), 1.0]),
        0x2596..=0x259F => BlockGlyph { parts: quadrants(QUADRANTS[(code - 0x2596) as usize]), strength: 1.0 },
        _ => return None,
    })
}

fn lower(height: f32) -> [f32; 4] {
    [0.0, 1.0 - height, 1.0, height]
}

/// Which quadrants U+2596 to U+259F fill, in code point order.
const QUADRANTS: [u8; 10] = [
    LOWER_LEFT,
    LOWER_RIGHT,
    UPPER_LEFT,
    UPPER_LEFT | LOWER_LEFT | LOWER_RIGHT,
    UPPER_LEFT | LOWER_RIGHT,
    UPPER_LEFT | UPPER_RIGHT | LOWER_LEFT,
    UPPER_LEFT | UPPER_RIGHT | LOWER_RIGHT,
    UPPER_RIGHT,
    UPPER_RIGHT | LOWER_LEFT,
    UPPER_RIGHT | LOWER_LEFT | LOWER_RIGHT,
];

fn quadrants(filled: u8) -> Vec<[f32; 4]> {
    let corners = [(UPPER_LEFT, [0.0, 0.0]), (UPPER_RIGHT, [0.5, 0.0]), (LOWER_LEFT, [0.0, 0.5]), (LOWER_RIGHT, [0.5, 0.5])];
    corners.into_iter().filter(|(quadrant, _)| filled & quadrant != 0).map(|(_, [x, y])| [x, y, 0.5, 0.5]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(char: char) -> Vec<[f32; 4]> {
        block_glyph(char).expect("a block element").parts
    }

    #[test]
    fn halves_and_the_full_block_cover_their_part_of_the_cell() {
        assert_eq!(parts('▀'), [[0.0, 0.0, 1.0, 0.5]]);
        assert_eq!(parts('▄'), [[0.0, 0.5, 1.0, 0.5]]);
        assert_eq!(parts('█'), [FULL]);
        assert_eq!(parts('▌'), [[0.0, 0.0, 0.5, 1.0]]);
        assert_eq!(parts('▐'), [[0.5, 0.0, 0.5, 1.0]]);
    }

    #[test]
    fn eighths_grow_from_the_bottom_and_from_the_left() {
        assert_eq!(parts('▁'), [[0.0, 0.875, 1.0, 0.125]]);
        assert_eq!(parts('▇'), [[0.0, 0.125, 1.0, 0.875]]);
        assert_eq!(parts('▉'), [[0.0, 0.0, 0.875, 1.0]]);
        assert_eq!(parts('▏'), [[0.0, 0.0, 0.125, 1.0]]);
    }

    #[test]
    fn shades_are_a_full_cell_at_part_strength() {
        let strengths = ['░', '▒', '▓'].map(|shade| block_glyph(shade).map(|glyph| (glyph.parts, glyph.strength)));
        assert_eq!(strengths, [Some((vec![FULL], 0.25)), Some((vec![FULL], 0.5)), Some((vec![FULL], 0.75))]);
    }

    #[test]
    fn quadrants_fill_the_corners_their_name_says() {
        assert_eq!(parts('▖'), [[0.0, 0.5, 0.5, 0.5]]);
        assert_eq!(parts('▝'), [[0.5, 0.0, 0.5, 0.5]]);
        assert_eq!(parts('▚'), [[0.0, 0.0, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]]);
        assert_eq!(parts('▟').len(), 3);
    }

    #[test]
    fn nothing_outside_the_block_elements_is_drawn_as_one() {
        assert_eq!(block_glyph('─'), None);
        assert_eq!(block_glyph('a'), None);
        assert_eq!(block_glyph('\u{25A0}'), None);
    }
}
