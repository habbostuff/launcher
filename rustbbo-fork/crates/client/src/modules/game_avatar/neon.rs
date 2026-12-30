//! HabboStuff: the neon that turns over the head of who listens to music or is in a call with the launcher.

use render::{Quad, TexRect};

use super::additions::Posture;
use super::stage::Stage;
use super::{Unit, Units};
use crate::additions::Doing;
use crate::engine::assets::AssetStore;
use crate::scene::painter::{Owner, Painter};

pub const NEON_SIZE: (u16, u16) = (60, 44);
pub const NEON_FRAMES: u32 = 16;
const FRAME_MS: f64 = 120.0;
/// From the top of the head to the top of the strip, and to the top of what is drawn in it.
const RISE: i32 = 38;
const BODY_RISE: i32 = 32;
const DEPTH: f64 = -0.02;
/// Neighbours do not swing together.
const APART: i64 = 5;

/// How high the head is. It goes up at once and comes down only after a calm while: a wave or a jump does not shake the neon.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Perch {
    height: f64,
    goal: i32,
    highest: i32,
    until: f64,
    at: f64,
}

impl Perch {
    const CALM_MS: f64 = 600.0;
    const EASE_MS: f64 = 90.0;

    fn new(head: i32, now: f64) -> Self {
        Self { height: f64::from(head), goal: head, highest: head, until: now + Self::CALM_MS, at: now }
    }

    fn follow(&mut self, head: i32, now: f64) -> i32 {
        self.highest = self.highest.max(head);
        self.goal = self.goal.max(head);
        if now >= self.until {
            (self.goal, self.highest, self.until) = (self.highest, head, now + Self::CALM_MS);
        }
        self.height += (f64::from(self.goal) - self.height) * (1.0 - (-(now - self.at).max(0.0) / Self::EASE_MS).exp());
        self.at = now;
        self.height.round() as i32
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Neon {
    pub doing: Option<Doing>,
    /// Where it begins over the feet, while it is on the screen: names and menus open above it.
    pub top: Option<i32>,
    perch: Option<(Posture, Perch)>,
}

fn frame_at(now: f64, index: i32) -> u16 {
    ((now / FRAME_MS) as i64 + i64::from(index) * APART).rem_euclid(i64::from(NEON_FRAMES)) as u16
}

fn frame_of(strip: TexRect, frame: u16) -> Option<TexRect> {
    strip.sub(frame * NEON_SIZE.0, 0, NEON_SIZE.0, NEON_SIZE.1)
}

/// The bubbles of the hotel come first in that place.
fn has_room(unit: &Unit) -> bool {
    !unit.blocked && !unit.additions.is_crowned() && unit.habbicon.current.is_none()
}

pub struct Signs<'a> {
    pub assets: &'a mut AssetStore,
    pub painter: &'a mut Painter,
    pub is_small: bool,
}

pub fn paint(units: &mut Units, stage: &Stage, alpha: impl Fn(i32) -> f64, out: &mut Signs) {
    for unit in units.map.values_mut() {
        unit.neon.top = None;
        let Some(strip) = unit.neon.doing.and_then(Doing::strip) else { continue };
        let Some((spot, bounds)) = stage.unit(unit).zip(unit.bounds).filter(|_| has_room(unit)) else { continue };
        let index = unit.info.index;
        let Some(tex) = out.assets.image(strip, || None).and_then(|strip| frame_of(strip, frame_at(stage.time_ms, index))) else {
            continue;
        };
        let posture = Posture::of(unit.posture.as_deref());
        // Who sits down is lower at once: only the swings of one posture are smoothed.
        let known = unit.neon.perch.filter(|(before, _)| *before == posture).map(|(_, perch)| perch);
        let mut perch = known.unwrap_or_else(|| Perch::new(-bounds.top, stage.time_ms));
        let head = perch.follow(-bounds.top, stage.time_ms);
        unit.neon.perch = Some((posture, perch));
        let (x, y) = (spot.at[0].round() as i32, spot.at[1].round() as i32 - head);
        let quad = if out.is_small {
            Quad::halved(tex, 2 * x - i32::from(NEON_SIZE.0 / 2), 2 * y - RISE, false)
        } else {
            Quad::sprite(tex, (x - i32::from(NEON_SIZE.0 / 2)) as f32, (y - RISE) as f32, false)
        };
        unit.neon.top = Some(-head - if out.is_small { BODY_RISE / 2 } else { BODY_RISE });
        out.painter.set_light(spot.light);
        out.painter.push_owned(spot.depth + DEPTH, quad.opacity(alpha(index) as f32), Owner::ScreenOnly);
    }
    out.painter.set_light(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(perch: &mut Perch, heads: &[i32]) -> Vec<i32> {
        let from = perch.at;
        heads.iter().enumerate().map(|(i, &head)| perch.follow(head, from + 100.0 * (i + 1) as f64)).collect()
    }

    #[test]
    fn a_wave_does_not_shake_the_neon() {
        let mut perch = Perch::new(90, 0.0);
        after(&mut perch, &[94; 7]);
        let waving = after(&mut perch, &[90, 94, 90, 94, 90, 94, 90, 94, 90, 94, 90, 94]);
        assert!(waving.iter().all(|height| *height == 94), "{waving:?}");
    }

    #[test]
    fn the_neon_comes_down_after_a_calm_while() {
        let mut perch = Perch::new(120, 0.0);
        let heights = after(&mut perch, &[90; 24]);
        assert_eq!((heights[0], heights[23]), (120, 90));
        assert!(heights.is_sorted_by(|a, b| a >= b), "{heights:?}");
    }

    #[test]
    fn neighbours_show_different_frames_and_the_strip_goes_round() {
        assert_eq!((frame_at(0.0, 0), frame_at(0.0, 1), frame_at(FRAME_MS * 17.0, 0), frame_at(0.0, -1)), (0, 5, 1, 11));
        let strip = TexRect { page: 0, x: 4, y: 2, w: NEON_SIZE.0 * NEON_FRAMES as u16, h: NEON_SIZE.1 };
        assert_eq!(frame_of(strip, 15).map(|tex| tex.x), Some(4 + 15 * NEON_SIZE.0));
        assert_eq!(frame_of(strip, 16), None);
    }
}
