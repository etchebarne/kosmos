//! Mixing colors the way the theme's CSS did, `color-mix(in oklab, …)`, and reading its hex strings.

use rune::Color;

/// A palette color as Rune paints it. The palette only ever makes valid hex.
pub fn from_hex(hex: &str) -> Color {
    rune::color::hex(hex).unwrap_or(Color::BLACK)
}

/// `color-mix(in oklab, base, other share)`: `share` of the way from `base` to `other`.
pub fn mix(base: Color, other: Color, share: f32) -> Color {
    let (from, to) = (premultiplied(base), premultiplied(other));
    straight(std::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * share))
}

/// `color-mix(in oklab, color share, transparent)`: the color at that share of its strength.
pub fn fade(color: Color, share: f32) -> Color {
    color.alpha(color.a * share)
}

/// Black and white at a strength, after Radix's `black-a*` and `white-a*`.
pub fn black(alpha: f32) -> Color {
    Color::BLACK.alpha(alpha)
}

pub fn white(alpha: f32) -> Color {
    Color::WHITE.alpha(alpha)
}

/// OKLab with its color channels scaled by alpha, so mixing toward a translucent color doesn't darken.
fn premultiplied(color: Color) -> [f32; 4] {
    let [l, a, b, alpha] = color.to_oklab();
    [l * alpha, a * alpha, b * alpha, alpha]
}

fn straight([l, a, b, alpha]: [f32; 4]) -> Color {
    if alpha <= f32::EPSILON {
        return Color::TRANSPARENT;
    }
    Color::from_oklab([l / alpha, a / alpha, b / alpha, alpha])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Color, b: Color) -> bool {
        [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a].iter().all(|delta| delta.abs() < 1e-3)
    }

    #[test]
    fn mixing_runs_from_one_color_to_the_other() {
        let (red, blue) = (from_hex("#e5484d"), from_hex("#0090ff"));
        assert!(close(mix(red, blue, 0.0), red));
        assert!(close(mix(red, blue, 1.0), blue));
        let middle = mix(red, blue, 0.5).to_oklab()[0];
        assert!(middle > red.to_oklab()[0].min(blue.to_oklab()[0]) && middle < red.to_oklab()[0].max(blue.to_oklab()[0]));
    }

    #[test]
    fn mixing_toward_transparent_keeps_the_color_and_loses_strength() {
        let red = from_hex("#e5484d");
        let faded = mix(red, Color::TRANSPARENT, 0.5);
        assert!(close(faded, red.alpha(0.5)), "{faded:?}");
        assert!(close(fade(red, 0.14), red.alpha(0.14)));
    }

    #[test]
    fn hex_with_alpha_keeps_its_strength() {
        assert!((from_hex("#ffffff80").a - 128.0 / 255.0).abs() < 1e-6);
    }
}
