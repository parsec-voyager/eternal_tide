//! What a drone by a corner of many faces will ask a smooth map's chart for, asked some levels ahead of it, off the
//! frame's thread ([`CornerAhead`]; the chart's warmer's: Godot's warmer.rs). Each level straight down toward such a
//! corner is a mesh of all its faces to the chart's supplier, 2 to 4 ms, and then each of the faces has pieces of its own
//! there. By a corner the search for the point below goes down toward it as far as the world goes, and straight over one
//! further still, 16 levels at a time: over the pole of a sphere, 24 triangles about it, frames asked for 14 of those
//! levels at once, for 22 on the way back up, where they had been let go, and for 47 straight over it: 57, 97 and 250 ms
//! (the first two in the user's flight of 1 January 2027).

use crate::Surface;
use dashu::base::BitTest;
use dashu::integer::IBig;
use eternal_tide_engine::below::{Below, World, below};
use eternal_tide_engine::chart::V3;
use eternal_tide_engine::ground::grounds;
use eternal_tide_engine::numbers::quotient;
use eternal_tide_engine::supply::CROWDED;
use std::collections::HashSet;

/// How many levels ahead of the world's a dive's are asked for, and behind it a climb's
const LEVELS: i64 = 8;
/// Within so many steps of the corner the drone may come right over it ...
const OVER: f64 = 1024.0;
/// ... and there its foot, by the search in floats (worlds of as many bits, smooth/nearest.rs), is some 1e-9 to 1e-11
/// of a step off the corner: in a piece of the surface so many halvings further down than the world goes (a drone
/// leaving a pole sideways, 14 levels down: 10 nodes at once in a frame, the last 41 halvings down, 55 ms)
const FURTHER: usize = 40;
const FLOATS: usize = 40;
/// How near a corner of its face (a share of the face) the drone's foot is when it's by it ...
const BY_CORNER: f64 = 0.05;
/// ... and when the search for the point below goes down toward the corner as far as the world goes
/// (smooth/nearest.rs)
const SEARCHED: f64 = 0.01;

/// A drone over a map, as a tick has it: its world, so many levels down, the point below it, its place (map units) and
/// how far about its foot the faces are asked for theirs
pub struct Over<'a> {
    pub world: &'a World,
    pub levels: i64,
    pub below: &'a Below,
    pub drone: V3,
    pub reach: f64,
}

/// The questions asked ahead by the corner the drone is at
#[derive(Default)]
pub struct CornerAhead {
    /// The corner's vertex, and the levels asked for from each of its faces, with the foot so far from it (in
    /// halvings of the face: a dive nearer it goes further down toward it)
    vertex: usize,
    asked: HashSet<(usize, i64, i64)>,
}

impl CornerAhead {
    /// The next thing the chart is asked ahead for a drone there: false with none left, or none to ask. (Each a few
    /// milliseconds the first time, so a host can look for a newer place between them.)
    pub fn ask(&mut self, map: &Surface, over: &Over) -> bool {
        let Some(smooth) = map.smooth.as_ref() else { return false };
        let (face, (i, j), d, n) = (over.below.face, &over.below.base, over.below.d, &over.world.n);
        let inv_n = quotient(&IBig::ONE, n);
        // The foot's way from a corner, in steps and in shares of the face (the base may be left far behind it)
        let way = |x: &IBig, d: f64, end: f64| {
            let whole = if end == 0.0 { x.clone() } else { x - n };
            ((quotient(&whole, &IBig::ONE) + d).abs(), (quotient(&whole, n) + d * inv_n).abs())
        };
        let off = |(s, t): (f64, f64)| (way(i, d[0], s), way(j, d[1], t));
        let corners = smooth.chart.kinds[face].corners().iter().map(|corner| off(*corner)).enumerate();
        let Some((corner, (u, v))) = corners.into_iter().find(|(_, (u, v))| u.1.max(v.1) < BY_CORNER) else {
            return false;
        };
        let (steps, share) = (u.0 + v.0, u.1 + v.1);
        let vertex = map.mesh.face_corners(face)[corner];
        if map.mesh.faces_at(vertex).count() <= CROWDED {
            return false;
        }
        if self.vertex != vertex {
            *self = CornerAhead { vertex, asked: HashSet::new() };
        }
        // (what a climb has left far under it may have been let go since)
        self.asked.retain(|(_, level, _)| *level <= over.levels + 2 * LEVELS);
        // Straight down from here, the same height over the same foot so many levels further
        let near = if steps * OVER < 1.0 { i64::MIN } else { share.log2().floor() as i64 };
        for deeper in 1..=LEVELS {
            if self.asked.insert((face, over.levels + deeper, near)) {
                self.dive(map, over, deeper);
                return true;
            }
        }
        // And what a climb will ask for again, if it was let go, and a drone coming right over the corner or leaving it
        if share < SEARCHED {
            let behind = IBig::from(map.k).pow(LEVELS as usize).bit_len();
            let bits = n.bit_len();
            let down = if steps < OVER && bits <= FLOATS { bits + FURTHER } else { bits };
            return (bits.saturating_sub(behind)..=down).any(|level| smooth.toward(face, corner, level));
        }
        false
    }

    /// The questions of a tick, asked with the world so many levels deeper
    fn dive(&self, map: &Surface, over: &Over, deeper: i64) {
        let (at, chart, k) = (over.below, map.chart(), map.k);
        let finer = IBig::from(k).pow(deeper as usize);
        let base = (&at.base.0 * &finer, &at.base.1 * &finer);
        let world = World::new(&over.world.n * &finer, over.world.rho, at.face, base.0, base.1);
        // (units from the foot's lattice point, where the finer world's anchor is)
        let times = (k as f64).powi(deeper as i32);
        let drone = [0, 1, 2].map(|a| {
            let foot = times * (at.foot[a] - at.base_offset[a]);
            over.world.rho * (foot + over.drone[a] / over.world.rho - at.foot[a])
        });
        // (what can't be answered there is the frame's to hear, should it ask the same)
        let found = map.asked_apart(|| below(&map.mesh, &chart, &map.search, &world, drone, None));
        if let Ok(found) = found {
            let _ = map.asked_apart(|| grounds(&map.mesh, &chart, &world, over.levels + deeper, k, &found, over.reach));
        }
    }
}
