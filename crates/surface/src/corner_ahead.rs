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
    /// The corner's vertex, and the levels asked for from each of its faces
    vertex: usize,
    asked: HashSet<(usize, i64)>,
}

impl CornerAhead {
    /// The next thing the chart is asked ahead for a drone there: false with none left, or none to ask. (Each a few
    /// milliseconds the first time, so a host can look for a newer place between them.)
    pub fn ask(&mut self, map: &Surface, over: &Over) -> bool {
        let Some(smooth) = map.smooth.as_ref() else { return false };
        let (face, (i, j), n) = (over.below.face, &over.below.base, &over.world.n);
        let (u, v) = (quotient(i, n), quotient(j, n));
        let off = |(s, t): (f64, f64)| ((s - u).abs(), (t - v).abs());
        let corners = smooth.chart.kinds[face].corners().iter().map(|corner| off(*corner)).enumerate();
        let Some((corner, (du, dv))) = corners.into_iter().find(|(_, (du, dv))| du.max(*dv) < BY_CORNER) else {
            return false;
        };
        let vertex = map.mesh.face_corners(face)[corner];
        if map.mesh.faces_at(vertex).count() <= CROWDED {
            return false;
        }
        if self.vertex != vertex {
            *self = CornerAhead { vertex, asked: HashSet::new() };
        }
        // (what a climb has left far under it may have been let go since)
        self.asked.retain(|(_, level)| *level <= over.levels + 2 * LEVELS);
        // Straight down from here, the same height over the same foot so many levels further
        for deeper in 1..=LEVELS {
            if self.asked.insert((face, over.levels + deeper)) {
                self.dive(map, over, deeper);
                return true;
            }
        }
        // And what a climb will ask for again, if it was let go
        if du + dv < SEARCHED {
            let down = n.bit_len();
            let missing =
                (down.saturating_sub(LEVELS as usize)..=down).find(|level| smooth.toward(face, corner, *level));
            return missing.is_some();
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
