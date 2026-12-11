//! Depth: how surfaces sit in space. Light comes from above, so raised things catch a highlight on
//! their top edge and drop a shadow below; recessed things are shaded on top instead. Each layer is
//! a dark outer edge plus a faint inner rim, which reads as a bevel without nesting elements.
//!
//! Flat surfaces are the same functions over a [`Lighting`] with no rim, highlight, gradient or
//! small shadows; overlays keep their shadow so they still lift off.

use kosmos_contracts::Surfaces;
use rune::{Color, El, Shadow};

use crate::mixing::{black, fade, mix, white};
use crate::palette::Mode;
use crate::theme::Theme;

/// Where the light falls for one appearance. Shadows are listed as CSS lists them, nearest first.
#[derive(Debug, Clone, PartialEq)]
pub struct Lighting {
    /// The dark line around a surface.
    pub edge: Color,
    /// The faint line just inside it.
    pub rim: Color,
    /// The lit top edge of a raised surface.
    pub highlight: Color,
    pub shade_top: Color,
    pub shade_bottom: Color,
    /// The floor of a well.
    pub recess: Color,
    pub drop_sm: Vec<Shadow>,
    pub drop_md: Vec<Shadow>,
    pub drop_lg: Vec<Shadow>,
    pub sunken: Vec<Shadow>,
}

/// The neutral steps and border a [`Lighting`] is cut from.
pub struct LightingSource<'a> {
    pub neutral: &'a [Color; 12],
    pub neutral_alpha: &'a [Color; 12],
    pub border: Color,
}

impl Lighting {
    pub fn new(source: &LightingSource, mode: Mode, surfaces: Surfaces) -> Lighting {
        let textured = if mode.is_dark() { dark(source) } else { light(source) };
        match surfaces {
            Surfaces::Textured => textured,
            Surfaces::Flat => flattened(textured, source),
        }
    }
}

fn light(source: &LightingSource) -> Lighting {
    Lighting {
        edge: source.neutral_alpha[6],
        rim: white(0.8),
        highlight: Color::WHITE,
        shade_top: source.neutral[0],
        shade_bottom: source.neutral[2],
        recess: source.neutral_alpha[1],
        drop_sm: vec![drop(1.0, 2.0, 0.15)],
        drop_md: vec![drop(1.0, 2.0, 0.15), drop(4.0, 12.0, 0.1)],
        drop_lg: vec![drop(2.0, 4.0, 0.15), drop(12.0, 32.0, 0.2)],
        sunken: vec![inset(0.0, 1.0, 2.0, 0.0, black(0.15))],
    }
}

fn dark(source: &LightingSource) -> Lighting {
    Lighting {
        edge: black(0.9),
        rim: white(0.15),
        highlight: white(0.3),
        shade_top: source.neutral[3],
        shade_bottom: source.neutral[2],
        recess: black(0.3),
        drop_sm: vec![drop(1.0, 2.0, 0.4)],
        drop_md: vec![drop(1.0, 2.0, 0.4), drop(6.0, 16.0, 0.3)],
        drop_lg: vec![drop(2.0, 4.0, 0.5), drop(16.0, 40.0, 0.6)],
        sunken: vec![inset(0.0, 1.0, 3.0, 0.0, black(0.6))],
    }
}

fn flattened(textured: Lighting, source: &LightingSource) -> Lighting {
    Lighting {
        edge: source.border,
        rim: Color::TRANSPARENT,
        highlight: Color::TRANSPARENT,
        shade_top: source.neutral[2],
        shade_bottom: source.neutral[2],
        recess: source.neutral_alpha[1],
        drop_sm: Vec::new(),
        drop_md: Vec::new(),
        sunken: Vec::new(),
        drop_lg: textured.drop_lg,
    }
}

fn drop(y: f32, blur: f32, strength: f32) -> Shadow {
    Shadow { y, blur, color: black(strength), ..Shadow::default() }
}

fn inset(x: f32, y: f32, blur: f32, spread: f32, color: Color) -> Shadow {
    Shadow { x, y, blur, spread, color, inset: true }
}

/// Neutral buttons and toggles: a lit, bevelled key that flattens when pressed.
pub fn control(e: El, theme: &Theme) -> El {
    let light = &theme.lighting;
    let raised = bevelled(e, light.highlight, light.rim, &light.drop_sm);
    raised
        .border(1.0, light.edge)
        .fill(light.shade_bottom)
        .gradient(light.shade_top, light.shade_bottom)
        .hover(fade(theme.foreground, 0.05))
        .press_fill(light.shade_bottom)
}

/// Colored buttons, in the primary color.
pub fn tinted(e: El, theme: &Theme) -> El {
    tinted_with(e, theme, theme.primary)
}

/// Colored buttons in a hue of their own, such as destructive ones.
pub fn tinted_with(e: El, theme: &Theme, tint: Color) -> El {
    // The inner rim pairs with a darker edge; beside an edge in the face's own color it would
    // read as a second, lighter border.
    let rim = if theme.is_dark() { Color::TRANSPARENT } else { white(0.1) };
    let raised = bevelled(e, white(0.4), rim, &theme.lighting.drop_sm);
    raised
        .border(1.0, tinted_edge(tint, theme))
        .fill(tint)
        .gradient(mix(tint, Color::WHITE, 0.16), tint)
        .hover(white(0.08))
        .press_fill(mix(tint, Color::BLACK, 0.1))
}

/// A colored button's edge. On a light canvas, its own hue darkened, a bevel's shaded rim. On a
/// dark one, any darker ring lands between a light face and the canvas and frays the outline
/// into a grey or ragged ring, so the face's own color carries the edge there.
fn tinted_edge(tint: Color, theme: &Theme) -> Color {
    if theme.is_dark() { tint } else { mix(tint, Color::BLACK, 0.45) }
}

/// Cards and panels: a bevelled slab resting on the canvas.
pub fn surface(e: El, theme: &Theme) -> El {
    let light = &theme.lighting;
    bevelled(e, light.highlight, light.rim, &light.drop_md)
        .border(1.0, light.edge)
        .fill(theme.card)
        .gradient(theme.card, mix(theme.card, theme.background, 0.6))
}

/// Menus, popovers and dialogs: the same slab, lifted higher.
pub fn overlay(e: El, theme: &Theme) -> El {
    let light = &theme.lighting;
    bevelled(e, light.highlight, light.rim, &light.drop_lg).border(1.0, light.edge).fill(theme.popover)
}

/// Inputs, tracks and wells: cut into the surface, with a lit lip below.
pub fn well(e: El, theme: &Theme) -> El {
    let light = &theme.lighting;
    shadowed(e, &well_shadows(light)).border(1.0, light.edge).fill(light.recess)
}

/// Text-only buttons: flat at rest, a faint fill under the pointer, sunk while pressed.
pub fn ghost(e: El, theme: &Theme) -> El {
    e.hover_fill(theme.accent).press_fill(theme.lighting.recess)
}

/// The shadow stack of a raised surface: a lit top edge, an inner rim, and what it drops.
pub fn raised_shadows(highlight: Color, rim: Color, drops: &[Shadow]) -> Vec<Shadow> {
    let lit = [inset(0.0, 1.0, 0.0, 0.0, highlight), inset(0.0, 0.0, 0.0, 1.0, rim)];
    lit.into_iter().chain(drops.iter().copied()).filter(visible).collect()
}

/// A raised surface's stack for an element that takes no border: the edge as an inner ring, with
/// the rim and the lit top edge a point further in so they still show beside it.
pub fn shadowed_ring(edge: Color, highlight: Color, rim: Color, drops: &[Shadow]) -> Vec<Shadow> {
    let lit = [inset(0.0, 0.0, 0.0, 1.0, edge), inset(0.0, 2.0, 0.0, 0.0, highlight), inset(0.0, 0.0, 0.0, 2.0, rim)];
    lit.into_iter().chain(drops.iter().copied()).filter(visible).collect()
}

pub fn well_shadows(light: &Lighting) -> Vec<Shadow> {
    let lip = Shadow { y: 1.0, color: light.rim, ..Shadow::default() };
    light.sunken.iter().copied().chain([lip]).filter(visible).collect()
}

fn bevelled(e: El, highlight: Color, rim: Color, drops: &[Shadow]) -> El {
    shadowed(e, &raised_shadows(highlight, rim, drops))
}

/// Rune paints later shadows over earlier ones; CSS lists the topmost first.
pub fn shadowed(e: El, layers: &[Shadow]) -> El {
    layers.iter().rev().fold(e, |e, layer| e.box_shadow(*layer))
}

fn visible(shadow: &Shadow) -> bool {
    shadow.color.a > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mixing::from_hex;

    fn lighting(mode: Mode, surfaces: Surfaces) -> Lighting {
        let neutral = std::array::from_fn(|step| from_hex(&format!("#{0:02x}{0:02x}{0:02x}", step * 20)));
        let neutral_alpha = std::array::from_fn(|step| white(step as f32 / 12.0));
        Lighting::new(&LightingSource { neutral: &neutral, neutral_alpha: &neutral_alpha, border: neutral_alpha[4] }, mode, surfaces)
    }

    #[test]
    fn flat_surfaces_keep_only_the_overlay_shadow() {
        for mode in [Mode::Dark, Mode::Light] {
            let (flat, textured) = (lighting(mode, Surfaces::Flat), lighting(mode, Surfaces::Textured));
            assert!(flat.drop_sm.is_empty() && flat.drop_md.is_empty() && flat.sunken.is_empty());
            assert_eq!(flat.drop_lg, textured.drop_lg);
            assert_eq!(flat.shade_top, flat.shade_bottom);
            assert!(raised_shadows(flat.highlight, flat.rim, &flat.drop_sm).is_empty());
            assert!(well_shadows(&flat).is_empty());
        }
    }

    #[test]
    fn a_raised_surface_is_lit_on_top_then_rimmed_then_dropped() {
        let light = lighting(Mode::Dark, Surfaces::Textured);
        let stack = raised_shadows(light.highlight, light.rim, &light.drop_md);
        assert_eq!(stack.len(), 4);
        assert!(stack[0].inset && stack[0].y == 1.0 && stack[0].spread == 0.0);
        assert!(stack[1].inset && stack[1].spread == 1.0);
        assert!(stack[2..].iter().all(|shadow| !shadow.inset && shadow.blur > 0.0));
    }

    #[test]
    fn a_well_is_shaded_on_top_with_a_lit_lip_below() {
        let stack = well_shadows(&lighting(Mode::Light, Surfaces::Textured));
        assert!(stack[0].inset);
        assert!(!stack[1].inset && stack[1].y == 1.0 && stack[1].blur == 0.0);
    }
}
