//! The window's zoom, as a browser's page zoom: Ctrl + and Ctrl − step through the same levels.
//! Kept on this machine, not the server, since it is about this screen.

use std::path::Path;

use crate::{Kosmos, local_copy};

const LOCAL_COPY: &str = "zoom";

/// Chromium's zoom levels, from half to three times the size.
const LEVELS: [f32; 13] = [0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
const UNZOOMED: f32 = 1.0;

/// Levels this close count as the same, so a factor read back from disk still finds its step.
const SAME: f32 = 0.005;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomStore {
    /// How many times the normal size the window draws at.
    pub factor: f32,
}

impl Default for ZoomStore {
    fn default() -> Self {
        ZoomStore { factor: UNZOOMED }
    }
}

/// The next level up from `factor`, or the largest when there is none.
fn larger(factor: f32) -> f32 {
    LEVELS.into_iter().find(|level| *level > factor + SAME).unwrap_or(LEVELS[LEVELS.len() - 1])
}

/// The next level down from `factor`, or the smallest when there is none.
fn smaller(factor: f32) -> f32 {
    LEVELS.into_iter().rev().find(|level| *level < factor - SAME).unwrap_or(LEVELS[0])
}

/// A factor from disk, if it is one this window could have set.
fn usable(factor: f32) -> Option<f32> {
    (factor.is_finite() && (LEVELS[0]..=LEVELS[LEVELS.len() - 1]).contains(&factor)).then_some(factor)
}

pub(crate) fn remembered(data_dir: &Path) -> ZoomStore {
    let factor = local_copy::read::<f32>(data_dir, LOCAL_COPY).and_then(usable).unwrap_or(UNZOOMED);
    ZoomStore { factor }
}

fn set(state: &mut Kosmos, factor: f32) {
    state.zoom.factor = factor;
    if let Some(data_dir) = &state.data_dir {
        local_copy::keep(data_dir, LOCAL_COPY, &factor);
    }
}

pub fn zoom_in(state: &mut Kosmos) {
    set(state, larger(state.zoom.factor));
}

pub fn zoom_out(state: &mut Kosmos) {
    set(state, smaller(state.zoom.factor));
}

pub fn reset(state: &mut Kosmos) {
    set(state, UNZOOMED);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_through_the_levels_and_stops_at_either_end() {
        assert_eq!(larger(1.0), 1.1);
        assert_eq!(smaller(1.0), 0.9);
        assert_eq!(larger(3.0), 3.0);
        assert_eq!(smaller(0.5), 0.5);
    }

    #[test]
    fn a_factor_between_levels_steps_to_the_nearest_one_that_way() {
        assert_eq!(larger(1.2), 1.25);
        assert_eq!(smaller(1.2), 1.1);
        assert_eq!(larger(0.6699), 0.75);
    }

    #[test]
    fn only_a_factor_the_window_could_set_is_read_back() {
        assert_eq!(usable(1.25), Some(1.25));
        assert_eq!(usable(f32::NAN), None);
        assert_eq!(usable(0.1), None);
        assert_eq!(usable(9.0), None);
    }
}
