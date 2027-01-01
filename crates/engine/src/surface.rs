//! What a flight asks of a fractal's surface, the same of every fractal map, whatever it's made of and however it's drawn:
//! how far the nearest surface is and which way (auto scale, tidal lock, the horizon, the height), how far a line may go
//! without passing it, whether a move meets it (stop at surface) and where a ray does (a click). The solid fractals answer
//! by the numbers their shaders draw by ([`crate::march::Seen`]), the maps made of copies of themselves by a search of
//! their pieces ([`crate::copies::Flown`]).
//!
//! A fractal has detail at every size, so each question says how fine it's asked: what's smaller than `finest` isn't told
//! apart, and counts as the whole (a cube, a ball) that holds it.
//!
//! Marching ([`Surface::crossing`] and [`Surface::meets`] unless a fractal has a way of its own) goes along a line by
//! [`Surface::step`], which is never too far, so it can't pass a surface; beside one it goes on in small steps, so there's
//! a most of them.

use crate::chart::V3;

/// A ray has met the fractal within this share of a pixel of it, and what's finer than FINE of a pixel isn't told apart
/// (the shaders' own, march_head.gdshaderinc)
pub const TOUCH: f64 = 0.5;
pub const FINE: f64 = 1.0;
/// A ray steps this many times as far as it's clear: where the ball clear of the fractal at the step's end doesn't reach
/// back to the one at its start, something may lie between them, and the step is taken again without (B. Keinert and
/// others, "Enhanced Sphere Tracing", 2014). Over 8 dives' views (2026-12-22) it took 18.5 steps a ray for the sponge's
/// 23.5, the rays still under way after MOST_STEPS a fifth as many. (The bulb's: [`crate::march::bulb::RELAX`].)
pub const RELAX: f64 = 1.5;
/// The most steps of a ray. The shaders' have 160, a picture's a first pass's before them (march_first.gdshaderinc): along
/// the horizon of a wall they get further than a ray that takes as many alone.
pub const MOST_STEPS: usize = 640;
/// Within this share of how far off the surface was at a move's start, the move has met it (stop at surface)
pub const MET: f64 = 1.0e-3;
/// The most steps a move is marched in
pub const MOVE_STEPS: usize = 64;

pub trait Surface {
    /// How far a straight line may go from p without passing the surface: never further than it is, told down to finest
    fn step(&self, p: V3, finest: f64) -> f64;

    /// How far p is from the surface and the way to its nearest point, a unit vector (None: right on it, as far as finest
    /// can tell, or inside a fractal that has an inside: a tree's branches are walls, the same from both sides)
    fn measure(&self, p: V3, finest: f64) -> Option<(f64, V3)>;

    /// How clear a drawn ray takes p to be: [`Surface::step`], or what's further and as good as sure
    fn stride(&self, p: V3, finest: f64) -> f64 {
        self.step(p, finest)
    }

    /// How many times as far as it's clear a ray steps (the shaders' RELAX)
    fn relax(&self) -> f64 {
        RELAX
    }

    /// The share of a pixel that a ray takes for one, as it's marched
    fn nearer(&self) -> f64 {
        1.0
    }

    /// Whether the straight move from a to b meets the surface: how far along it from each end
    fn crossing(&self, a: V3, b: V3, finest: f64) -> Option<(f64, f64)> {
        let by = [0, 1, 2].map(|k| b[k] - a[k]);
        let length = by.iter().map(|x| x * x).sum::<f64>().sqrt();
        let first = self.step(a, finest);
        if !(length > 0.0) || length < first {
            return None;
        }
        let mut along = first;
        for _ in 0..MOVE_STEPS {
            if along >= length {
                return None;
            }
            let clear = self.step([0, 1, 2].map(|k| a[k] + by[k] * along / length), finest);
            if clear <= MET * first {
                return Some((along, length - along));
            }
            along += clear;
        }
        (along < length).then_some((along, length - along))
    }

    /// How far along the ray from from along way (a unit vector) meets the surface, within far, a pixel being pixel
    /// radians (None: it doesn't): marched as the solid fractals' shaders march it
    fn meets(&self, from: V3, way: V3, pixel: f64, far: f64) -> Option<f64> {
        met(self, from, way, pixel, far)
    }
}

/// [`Surface::meets`], by balls: each step as far as nothing is nearer to where it starts
pub fn met(surface: &(impl Surface + ?Sized), from: V3, way: V3, pixel: f64, far: f64) -> Option<f64> {
    met_in(surface, from, way, pixel, far, MOST_STEPS).0
}

/// The same in so many steps at most, and in how many
pub fn met_in(
    surface: &(impl Surface + ?Sized),
    from: V3,
    way: V3,
    pixel: f64,
    far: f64,
    most: usize,
) -> (Option<f64>, usize) {
    let pixel = surface.nearer() * pixel;
    let (mut along, mut clear_before, mut went) = (0.0, 0.0, 0.0);
    for step in 1..=most {
        let clear = surface.stride([0, 1, 2].map(|k| from[k] + way[k] * along), FINE * pixel * along);
        if went > clear_before && clear + clear_before < went {
            along += clear_before - went;
            (went, clear_before) = (0.0, 0.0);
            continue;
        }
        if clear < TOUCH * pixel * along {
            return (Some(along), step);
        }
        (went, clear_before) = (surface.relax() * clear, clear);
        along += went;
        if along > far {
            return (None, step);
        }
    }
    (Some(along), most)
}
