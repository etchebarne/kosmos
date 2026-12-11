//! Conversions between `#rrggbb` and OKLCH, for deriving palettes: equal steps in its lightness
//! look equal. sRGB only; anything out of gamut is pulled back in by reducing chroma, which keeps
//! the lightness and hue the user asked for.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oklch {
    /// 0 to 1
    pub l: f64,
    /// 0 to about 0.37
    pub c: f64,
    /// degrees, 0 to 360
    pub h: f64,
}

type Rgb = [f64; 3];

/// Settings reach the client already validated, so anything else is treated as black.
const FALLBACK: Rgb = [0.0, 0.0, 0.0];

pub fn is_hex_color(value: &str) -> bool {
    hex_to_rgb(value).is_some()
}

pub fn hex_to_rgb(hex: &str) -> Option<Rgb> {
    let digits = hex.strip_prefix('#').filter(|digits| digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()))?;
    let value = u32::from_str_radix(digits, 16).ok()?;
    Some([16, 8, 0].map(|shift| f64::from((value >> shift) & 255) / 255.0))
}

pub fn rgb_to_hex(rgb: Rgb) -> String {
    let [r, g, b] = rgb.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn hex_to_oklch(hex: &str) -> Oklch {
    let [r, g, b] = hex_to_rgb(hex).unwrap_or(FALLBACK).map(to_linear);
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
    let b = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
    let chroma = a.hypot(b);
    let hue = if chroma < 1e-6 { 0.0 } else { b.atan2(a).to_degrees() };
    Oklch { l: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, c: chroma, h: (hue + 360.0) % 360.0 }
}

/// The closest sRGB color with this lightness and hue; chroma gives way first.
pub fn oklch_to_hex(color: Oklch) -> String {
    let target = Oklch { l: color.l.clamp(0.0, 1.0), ..color };
    linear_to_hex(oklch_to_linear(Oklch { c: chroma_in_gamut(target), ..target }))
}

fn chroma_in_gamut(target: Oklch) -> f64 {
    if in_gamut(oklch_to_linear(target)) {
        return target.c;
    }
    let (mut low, mut high) = (0.0, target.c);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if in_gamut(oklch_to_linear(Oklch { c: middle, ..target })) { low = middle } else { high = middle }
    }
    low
}

fn oklch_to_linear(Oklch { l, c, h }: Oklch) -> Rgb {
    let a = c * h.to_radians().cos();
    let b = c * h.to_radians().sin();
    let lp = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let mp = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let sp = (l - 0.0894841775 * a - 1.291485548 * b).powi(3);
    [
        4.0767416621 * lp - 3.3077115913 * mp + 0.2309699292 * sp,
        -1.2684380046 * lp + 2.6097574011 * mp - 0.3413193965 * sp,
        -0.0041960863 * lp - 0.7034186147 * mp + 1.707614701 * sp,
    ]
}

fn in_gamut(rgb: Rgb) -> bool {
    rgb.iter().all(|channel| (-1e-4..=1.0 + 1e-4).contains(channel))
}

fn linear_to_hex(rgb: Rgb) -> String {
    rgb_to_hex(rgb.map(from_linear))
}

fn to_linear(channel: f64) -> f64 {
    if channel <= 0.04045 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
}

fn from_linear(channel: f64) -> f64 {
    let value = channel.clamp(0.0, 1.0);
    if value <= 0.0031308 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colors_survive_oklch() {
        for hex in ["#000000", "#ffffff", "#050506", "#3b9eff", "#ff7a45", "#9a5b00"] {
            assert_eq!(oklch_to_hex(hex_to_oklch(hex)), hex);
        }
    }

    #[test]
    fn pulls_colors_outside_srgb_back_in_by_chroma_keeping_them_valid() {
        assert!(is_hex_color(&oklch_to_hex(Oklch { l: 0.6, c: 0.37, h: 150.0 })));
        assert!(is_hex_color(&oklch_to_hex(Oklch { l: 1.4, c: 0.2, h: 30.0 })));
    }

    #[test]
    fn keeps_the_hue_and_lightness_of_a_color_it_pulls_in() {
        let asked = Oklch { l: 0.6, c: 0.37, h: 150.0 };
        let got = hex_to_oklch(&oklch_to_hex(asked));
        assert!(got.c < asked.c);
        assert!((got.l - asked.l).abs() < 0.01 && (got.h - asked.h).abs() < 2.0, "{got:?}");
    }

    #[test]
    fn only_six_digit_hex_is_a_color() {
        for value in ["", "#fff", "050506", "#05050g", "#0505060", "#ＦＦＦＦＦＦ"] {
            assert!(!is_hex_color(value), "{value}");
        }
        assert!(is_hex_color("#AbCdEf"));
    }

    #[test]
    fn a_color_that_is_not_hex_reads_as_black() {
        assert_eq!(oklch_to_hex(hex_to_oklch("rebeccapurple")), "#000000");
    }
}
