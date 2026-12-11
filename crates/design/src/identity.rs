//! Identity: a hue that tells one thing from another, such as a workspace's monogram. Each is a
//! wash to sit on and an ink to write in, from the palette.

use rune::{Color, El};

use crate::mixing::from_hex;
use crate::radix::{self, Scale};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Identity {
    pub wash: Color,
    pub ink: Color,
}

/// `identity-1` … `identity-8`, in order.
const HUES: [&Scale; 8] = [&radix::ORANGE, &radix::PURPLE, &radix::BLUE, &radix::TEAL, &radix::GRASS, &radix::PINK, &radix::INDIGO, &radix::GOLD];

pub const COUNT: usize = HUES.len();

pub fn identities(dark: bool) -> [Identity; COUNT] {
    HUES.map(|scale| Identity { wash: from_hex(scale.step(dark, 4)), ink: from_hex(scale.step(dark, 11)) })
}

impl Identity {
    /// Sits `e` on the wash. Text and icons in it take [`Identity::ink`] themselves: color doesn't inherit.
    pub fn washed(self, e: El) -> El {
        e.fill(self.wash)
    }
}
