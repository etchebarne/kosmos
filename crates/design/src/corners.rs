//! Corner radii, in points, scaled from the one radius the user's corners setting picks.

use kosmos_contracts::Corners;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Radii {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
    pub xxl: f32,
}

/// Pills and circles, whatever the corners are.
pub const FULL: f32 = 9999.0;

impl Radii {
    pub fn for_corners(corners: Corners) -> Radii {
        let base = base_radius(corners);
        Radii { xs: 2.0, sm: base * 0.6, md: base * 0.8, lg: base, xl: base * 1.4, xxl: base * 1.8 }
    }
}

fn base_radius(corners: Corners) -> f32 {
    match corners {
        Corners::Sharp => 4.0,
        Corners::Soft => 10.0,
        Corners::Round => 15.2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_grows_with_the_corners() {
        let [sharp, soft, round] = [Corners::Sharp, Corners::Soft, Corners::Round].map(Radii::for_corners);
        assert_eq!((soft.sm, soft.md, soft.lg, soft.xl, soft.xxl), (6.0, 8.0, 10.0, 14.0, 18.0));
        assert!(sharp.lg < soft.lg && soft.lg < round.lg);
        assert_eq!(sharp.xs, round.xs);
    }
}
