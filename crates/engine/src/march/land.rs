//! A land without end, as water carves it: an island given as a grid of heights, and from there on every level twice as fine
//! as the one before, with gullies cut across its slopes, smaller ones into their sides in the next, and rock in layers
//! ([`point`]). What's there is there from the start: a level adds to the one before and moves none of it by more than a
//! step or so, so a picture whose pixels are as big as the steps it's drawn by changes nowhere as the next one comes.
//!
//! It's ground under an open sky, one height over each place, the sea around it. Each level is worked out from the one
//! before, point by point, so nothing tells a place's height but all the levels over it: kept are a square of each about
//! the eye ([`window`]), from the island down to steps a small share of how far the ground is. Those here are what the
//! flight measures by; the picture's are bigger and the graphics chip's own (crates/godot/src/march_land.rs), to the same
//! last digit ([`point`]).
//!
//! In the fractal's numbers the island's grid goes from -1 to 1 each way, and its heights, told in its steps, are as big;
//! the sea is at 0. The grid may have any power of two points a side. Around it the sea's floor goes on as it is at its
//! edge.
//!
//! Written from the published ideas, no code read or taken: small gullies cut along the slopes of the land before, each
//! level's along the last one's too, is R. Skovbo Johansen's "Fast and Gorgeous Erosion Filter" (2026); a wave built from
//! many small ones' sum and angle is T. Tricard and others, "Procedural Phasor Noise" (2019); valleys that branch into
//! valleys level by level, M. Gaillard and others, "Dendry" (2019).

pub mod point;
pub mod window;

use crate::chart::V3;
use crate::mandelbrot::to_float;
use crate::place::{Place, Wide};
use dashu::integer::IBig;
use point::{Knobs, ONE, Spot, level_seed, packed};
use std::sync::{Arc, Mutex};
use window::{CELL, Patch, Window};

/// Points a side of a level's square that the flight measures by
const SIZE: i32 = 128;
/// The flight's finest steps are at most this share of how far the ground is from the eye, and levels finer than they have
/// to be by more than SPARE are let go of
const FINE: f64 = 1.0 / 48.0;
const SPARE: usize = 2;
/// The most points worked out a frame, once every level reaches NEAR steps around the eye
const POINTS: i64 = 6000;
const NEAR: i32 = 20;
/// The most levels there are: under them it's smooth. (A level is 150 KB here)
const MOST_LEVELS: usize = 2000;
/// A level whose ground is more steps than this under the eye has nothing to tell, and no finer one's kept: their heights
/// are told from about the eye's, and only so far
const TOO_FAR: f64 = 16384.0;
/// Nor is there any land to an eye so many of the island's own steps off: a place in them is told by its last 32 bits
const OUTSIDE: u32 = 30;
/// How steep the land at large is taken to be where the island's grid says nothing (Q4)
const AT_LARGE: i32 = 8;

/// One level's square of points about the eye, and for each cell of them its highest
#[derive(Clone, Debug)]
pub struct Level {
    pub window: Window,
    pub grid: Vec<Spot>,
    tops: Vec<i32>,
}

impl Level {
    /// With nothing in it yet
    fn new(size: i32) -> Level {
        let cells = (size / CELL).pow(2) as usize;
        Level { window: Window::new(size), grid: vec![[0; 2]; (size * size) as usize], tops: vec![0; cells] }
    }

    fn slot(&self, x: u32, y: u32) -> usize {
        let mask = self.window.size as u32 - 1;
        ((y & mask) * self.window.size as u32 + (x & mask)) as usize
    }

    /// A point's height over the base (1 / ONE steps), by how many it is from the window's corner
    fn high(&self, [x, y]: [i32; 2]) -> i32 {
        let low = self.window.held.low;
        self.grid[self.slot(low[0].wrapping_add_signed(x), low[1].wrapping_add_signed(y))][0]
    }

    /// The highest of a cell's points, those of its far edges too, by how many cells it is from the window's corner
    fn top(&self, [x, y]: [i32; 2]) -> i32 {
        self.tops[self.cell([x, y])]
    }

    fn cell(&self, [x, y]: [i32; 2]) -> usize {
        let (low, mask) = (self.window.held.low, self.window.size / CELL - 1);
        let at = [low[0].wrapping_add_signed(x * CELL), low[1].wrapping_add_signed(y * CELL)];
        let [x, y] = at.map(|x| (x / CELL as u32) as i32 & mask);
        (y * self.window.size / CELL + x) as usize
    }

    /// The highest of every cell that has points of the patches told anew
    fn tell_tops(&mut self, patches: &[Patch]) {
        let held = self.window.held;
        for patch in patches {
            let from = [0, 1].map(|k| patch.low[k].wrapping_sub(held.low[k]) as i32 / CELL);
            // (a cell before, whose far edge they are)
            for j in (from[1] - 1).max(0)..from[1] + patch.wide[1] / CELL {
                for i in (from[0] - 1).max(0)..from[0] + patch.wide[0] / CELL {
                    let ends = [i, j].map(|c| c * CELL);
                    let to = [0, 1].map(|k| (ends[k] + CELL).min(held.wide[k] - 1));
                    let points = (ends[1]..=to[1]).flat_map(|y| (ends[0]..=to[0]).map(move |x| [x, y]));
                    let top = points.map(|at| self.high(at)).max();
                    let cell = self.cell([i, j]);
                    self.tops[cell] = top.unwrap_or(i32::MIN);
                }
            }
        }
    }

    /// The points of a patch worked out from the level before
    fn work_out(&mut self, patch: &Patch, before: &Level, seed: u32, knobs: &Knobs) {
        let more = before.window.base.wrapping_mul(2).wrapping_sub(self.window.base) as i32;
        for y in (0..patch.wide[1]).map(|y| patch.low[1].wrapping_add_signed(y)) {
            for x in (0..patch.wide[0]).map(|x| patch.low[0].wrapping_add_signed(x)) {
                // (a place's half, its last 32 bits: the window says which of the two it is)
                let low = before.window.held.low;
                let half = |k: usize, at: u32| {
                    low[k].wrapping_add((at.wrapping_sub(low[k].wrapping_mul(2)) as i32).div_euclid(2) as u32)
                };
                let (px, py) = (half(0, x), half(1, y));
                let about = std::array::from_fn(|j| {
                    std::array::from_fn(|i| {
                        let at =
                            before.slot(px.wrapping_add_signed(i as i32 - 1), py.wrapping_add_signed(j as i32 - 1));
                        before.grid[at]
                    })
                });
                let slot = self.slot(x, y);
                self.grid[slot] = point::point(&about, [x, y], more, self.window.base, seed, knobs);
            }
        }
    }
}

/// An island, what its levels are made by, and those last worked out about an eye
pub struct Land {
    pub knobs: Knobs,
    /// The island's own points: a level never moved
    pub island: Arc<Level>,
    levels: Mutex<Vec<Arc<Level>>>,
}

impl std::fmt::Debug for Land {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a land of {} points a side, {:?}", self.island.window.size, self.knobs)
    }
}

impl PartialEq for Land {
    fn eq(&self, other: &Land) -> bool {
        self.knobs == other.knobs && self.island.grid == other.island.grid
    }
}

impl Land {
    /// From an island's heights over the sea (in 1 / ONE of its steps, a row at a time), and how near each of its points is to
    /// a river's line or a ridge's (-127 to 127)
    pub fn new(high: &[i32], lines: &[i8], knobs: Knobs) -> Result<Land, String> {
        let size = high.len().isqrt();
        if size * size != high.len() || lines.len() != high.len() {
            return Err(format!("{} heights and {} lines: not a square's", high.len(), lines.len()));
        }
        if !(size.is_power_of_two() && (32..=1024).contains(&size)) {
            return Err(format!("an island of {size} points a side"));
        }
        let most = 1 << 20;
        if high.iter().any(|h| !(-most..most).contains(h)) {
            return Err("an island's height past 4096 of its steps".into());
        }
        let held = Patch { low: [0; 2], wide: [size as i32; 2] };
        let window = Window { size: size as i32, held, base: 0 };
        let spot = |(h, line): (&i32, &i8)| [*h, packed(*line as i32 * 16, AT_LARGE)];
        let tops = vec![0; (size as i32 / CELL).pow(2) as usize];
        let mut island = Level { window, grid: high.iter().zip(lines).map(spot).collect(), tops };
        island.tell_tops(&[held]);
        let island = Arc::new(island);
        Ok(Land { knobs, levels: Mutex::new(vec![island.clone()]), island })
    }

    /// The land about the map point eye, a view unit being size map units
    pub fn about(&self, place: &Place, eye: V3, size: f64) -> View {
        let place = Where {
            at: place.at(eye),
            bits: place.bits,
            unit: place.unit.times(size),
            halvings: self.island.window.size.ilog2() as i64 - 1,
        };
        let mut levels = self.levels.lock().unwrap_or_else(|broken| broken.into_inner());
        let outside = place.is_outside();
        let mut view = View { levels: vec![self.island.clone()], eyes: vec![place.eye(0)], place, outside };
        let mut most = POINTS;
        // Every level the last frame had, and then as many more as it takes
        let had = levels.len();
        for k in 1..MOST_LEVELS {
            if k + SPARE >= had && !view.is_coarse() {
                break;
            }
            // (up from deep down at once, those the last frame had are no use)
            let steps = view.over_ground([0.0; 3]) * view.eyes[k - 1].unit;
            if outside || steps.abs() > TOO_FAR {
                break;
            }
            let its = view.place.eye(k);
            if k == levels.len() {
                levels.push(Arc::new(Level::new(SIZE)));
            }
            let (level, before) = (&mut levels[k], &view.levels[k - 1]);
            let seed = level_seed(&self.knobs, k as u32);
            level_about(level, &its, before, &mut most, seed, &self.knobs);
            // (as much as it can't do without, however much that is)
            while level.window.reach([its.whole[0], its.whole[1]]) < NEAR
                && level_about(level, &its, before, &mut i64::from(NEAR * NEAR), seed, &self.knobs)
            {}
            // (off the island there's nothing finer to see)
            if level.window.reach([its.whole[0], its.whole[1]]) < 0 {
                break;
            }
            view.levels.push(level.clone());
            view.eyes.push(its);
        }
        levels.truncate(view.levels.len());
        view
    }
}

/// A level's square moved about the eye and grown, by at most most points; whether anything of it was worked out
fn level_about(level: &mut Arc<Level>, eye: &Eye, before: &Level, most: &mut i64, seed: u32, knobs: &Knobs) -> bool {
    let mut window = level.window;
    let patches = window.follow(eye.whole, Some(before.window.held.children().unwrap_or_default()), most);
    if window != level.window {
        // (the last frame's view may still have it)
        let level = Arc::make_mut(level);
        level.window = window;
        for patch in &patches {
            level.work_out(patch, before, seed, knobs);
        }
        level.tell_tops(&patches);
    }
    !patches.is_empty()
}

/// Where the eye is in a level's steps
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    /// Across, up the grid and over the sea: whole steps (their last 32 bits), and what's past them (0 to 1)
    pub whole: [u32; 3],
    pub part: V3,
    /// Steps over the sea, and a view unit in steps
    pub sea: f64,
    pub unit: f64,
}

/// An eye's place in the fractal, in so many bits, a view unit in the fractal's, and how many times the island's own steps
/// halve that
#[derive(Clone, Debug)]
struct Where {
    at: [IBig; 3],
    bits: i64,
    unit: Wide,
    halvings: i64,
}

impl Where {
    /// Whether it's OUTSIDE
    fn is_outside(&self) -> bool {
        let most = IBig::ONE << (self.bits - self.halvings + i64::from(OUTSIDE)).max(0) as usize;
        self.at.iter().any(|x| *x > most || *x < -&most)
    }

    fn eye(&self, level: usize) -> Eye {
        let halvings = self.halvings + level as i64;
        let cut = self.bits - halvings;
        let told = |x: IBig| {
            // (a level finer than the place is told: 0s)
            let x = if cut < 1 { x << (1 - cut) as usize } else { x };
            let cut = cut.max(1);
            let whole = &x >> cut as usize;
            let part = to_float(&(x - (&whole << cut as usize)), cut);
            let last = i64::try_from(&whole & IBig::from(u32::MAX)).unwrap_or(0) as u32;
            (last, part.min(1.0 - f64::EPSILON))
        };
        // (the island's first point is at -1, -1)
        let one = IBig::ONE << self.bits as usize;
        let [(x, px), (y, py), (z, pz)] = [&self.at[0] + &one, &self.at[1] + &one, self.at[2].clone()].map(told);
        let steps = Wide::new(1.0, halvings);
        Eye { whole: [x, y, z], part: [px, py, pz], sea: to_float(&self.at[2], cut), unit: self.unit.by(steps).float() }
    }
}

/// The land about an eye, as far as its levels' squares go: what a frame's flight measures by
#[derive(Clone, Debug)]
pub struct View {
    pub levels: Vec<Arc<Level>>,
    pub eyes: Vec<Eye>,
    place: Where,
    /// The eye's so far off that there's the sea alone
    pub outside: bool,
}

impl View {
    /// Where the eye is in any level's steps, those finer than the flight's too
    pub fn eye(&self, level: usize) -> Eye {
        self.eyes.get(level).copied().unwrap_or_else(|| self.place.eye(level))
    }

    /// The eye's height over the sea, in view units and in the island's own steps, and a view unit in those
    pub fn over_sea(&self) -> V3 {
        let eye = &self.eyes[0];
        [eye.sea / eye.unit, eye.sea, eye.unit]
    }

    /// How far the nearest of the land over the sea is from the eye (None: none of it's known)
    pub fn away(&self) -> Option<f64> {
        self.nearest([0.0; 3], f64::INFINITY).map(|(far, _)| far)
    }

    /// Where p is in a level: how many steps from its window's corner, and over its base
    fn in_level(&self, k: usize, p: V3) -> V3 {
        let (eye, window) = (&self.eyes[k], &self.levels[k].window);
        let from = [window.held.low[0], window.held.low[1], window.base];
        [0, 1, 2].map(|i| p[i] * eye.unit + eye.part[i] + eye.whole[i].wrapping_sub(from[i]) as i32 as f64)
    }

    /// The sea's height in a level, over its base
    fn sea(&self, k: usize) -> f64 {
        let eye = &self.eyes[k];
        eye.part[2] + eye.whole[2].wrapping_sub(self.levels[k].window.base) as i32 as f64 - eye.sea
    }

    /// The finest level that has the ground under or over a place, and the place in it (None: off the island)
    fn level_of(&self, p: V3) -> Option<(usize, V3)> {
        if self.outside {
            return None;
        }
        (0..self.levels.len()).rev().find_map(|k| {
            let (at, held) = (self.in_level(k, p), self.levels[k].window.held);
            (0..2).all(|i| at[i] >= 0.0 && at[i] < (held.wide[i] - 1) as f64).then_some((k, at))
        })
    }

    /// How far a place is over the sea (view units)
    fn over_water(&self, p: V3) -> f64 {
        p[2] + self.eyes[0].sea / self.eyes[0].unit
    }

    /// How far a place is over the ground under it or the sea (view units; under 0: in it)
    pub fn over(&self, p: V3) -> f64 {
        self.over_water(p).min(self.over_ground(p))
    }

    /// How far a place is over the ground under it, the sea's too (off the island: over the sea)
    fn over_ground(&self, p: V3) -> f64 {
        let Some((k, at)) = self.level_of(p) else { return self.over_water(p) };
        let [i, j] = [at[0], at[1]].map(|x| x as i32);
        let (u, v) = (at[0] - i as f64, at[1] - j as f64);
        let high = |x: i32, y: i32| self.levels[k].high([i + x, j + y]) as f64 / ONE as f64;
        // (the two triangles a square of points is made of)
        let ground = if u + v <= 1.0 {
            high(0, 0) * (1.0 - u - v) + high(1, 0) * u + high(0, 1) * v
        } else {
            high(1, 1) * (u + v - 1.0) + high(1, 0) * (1.0 - v) + high(0, 1) * (1.0 - u)
        };
        (at[2] - ground) / self.eyes[k].unit
    }

    /// The nearest point of the land's triangles to a place over it, if it's nearer than most (view units): how far, and the
    /// way. (Of the land under the sea only some: that's nearer itself)
    fn nearest(&self, p: V3, most: f64) -> Option<(f64, V3)> {
        let mut best = None;
        let mut least = most;
        if self.outside {
            return None;
        }
        for k in (0..self.levels.len()).rev() {
            let (level, unit, at) = (&self.levels[k], self.eyes[k].unit, self.in_level(k, p));
            let held = level.window.held;
            // What the next finer level has is told by that one
            let finer = self.levels.get(k + 1).map(|finer| {
                let its = finer.window.held;
                let from = [0, 1].map(|i| (its.low[i].wrapping_sub(held.low[i].wrapping_mul(2)) as i32) as f64 / 2.0);
                [0, 1].map(|i| [from[i], from[i] + (its.wide[i] - 1) as f64 / 2.0])
            });
            if let Some(finer) = finer {
                let inside = [0, 1].map(|i| (at[i] - finer[i][0]).min(finer[i][1] - at[i]));
                if inside[0].min(inside[1]) >= least * unit {
                    break;
                }
            }
            // (squares of so many steps from corner on)
            let told = |corner: [i32; 2], wide: i32| {
                let ends = corner.map(|x| [x as f64, (x + wide) as f64]);
                finer.is_some_and(|finer| (0..2).all(|i| ends[i][0] >= finer[i][0] && ends[i][1] <= finer[i][1]))
            };
            let bound = |corner: [i32; 2], wide: i32, top: i32| {
                let off = [0, 1].map(|i| (corner[i] as f64 - at[i]).max(at[i] - (corner[i] + wide) as f64).max(0.0));
                let down = (at[2] - top as f64 / ONE as f64).max(0.0);
                off[0] * off[0] + off[1] * off[1] + down * down
            };
            let sea = self.sea(k);
            let mut cells = Vec::with_capacity((held.wide[0] / CELL * held.wide[1] / CELL) as usize);
            for cell in (0..held.wide[1] / CELL).flat_map(|y| (0..held.wide[0] / CELL).map(move |x| [x, y])) {
                let (corner, top) = (cell.map(|c| c * CELL), level.top(cell));
                let bound = bound(corner, CELL, top);
                if bound < (least * unit).powi(2) && top as f64 / ONE as f64 >= sea && !told(corner, CELL) {
                    cells.push((bound, corner));
                }
            }
            // (the nearest first: most of the others are ruled out by then)
            cells.sort_by(|(a, _), (b, _)| a.total_cmp(b));
            for (off, corner) in cells {
                if off >= (least * unit).powi(2) {
                    break;
                }
                for y in corner[1]..(corner[1] + CELL).min(held.wide[1] - 1) {
                    for x in corner[0]..(corner[0] + CELL).min(held.wide[0] - 1) {
                        let high = [[x, y], [x + 1, y], [x, y + 1], [x + 1, y + 1]].map(|at| level.high(at));
                        let top = high.into_iter().max().unwrap_or(0);
                        if bound([x, y], 1, top) >= (least * unit).powi(2) || told([x, y], 1) {
                            continue;
                        }
                        let to = |i: usize| {
                            let [x, y] = [x + (i & 1) as i32, y + (i >> 1) as i32].map(f64::from);
                            [x - at[0], y - at[1], high[i] as f64 / ONE as f64 - at[2]]
                        };
                        let [a, b, c, d] = [0, 1, 2, 3].map(to);
                        for near in [nearest_in(a, b, c), nearest_in(d, b, c)] {
                            let far = super::length(near);
                            if far < least * unit && far > 0.0 {
                                (least, best) = (far / unit, Some((far / unit, near.map(|x| x / far))));
                            }
                        }
                    }
                }
            }
        }
        best
    }

    /// Whether the land near the eye is told too coarsely by the finest level there is
    fn is_coarse(&self) -> bool {
        let k = self.levels.len() - 1;
        let step = 1.0 / self.eyes[k].unit;
        // (none that near: as fine as need be)
        self.nearest([0.0; 3], step / FINE).is_some()
    }

    /// How far the land or the sea is from a place, and the way to it (None: under the ground)
    pub fn measure(&self, p: V3) -> Option<(f64, V3)> {
        let over = self.over(p);
        if !(over > 0.0) {
            return None;
        }
        // (the sea or the ground straight down is no further off than this)
        Some(self.nearest(p, over).unwrap_or((over, [0.0, 0.0, -1.0])))
    }

    /// How far a line may go from a place without passing the ground
    pub fn step(&self, p: V3) -> f64 {
        self.measure(p).map_or(0.0, |(far, _)| far)
    }
}

/// The point of a triangle that's nearest to 0
fn nearest_in(a: V3, b: V3, c: V3) -> V3 {
    use super::{dot, plus};
    let to = |p: V3, q: V3| [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
    let along = |p: V3, q: V3| {
        let way = to(p, q);
        let t = (-dot(p, way) / dot(way, way).max(1e-300)).clamp(0.0, 1.0);
        plus(p, way.map(|x| x * t))
    };
    let (ab, ac) = (to(a, b), to(a, c));
    let (d1, d2, d3) = (dot(ab, ab), dot(ab, ac), dot(ac, ac));
    let (e1, e2) = (-dot(ab, a), -dot(ac, a));
    let whole = d1 * d3 - d2 * d2;
    let (v, w) = ((d3 * e1 - d2 * e2) / whole, (d1 * e2 - d2 * e1) / whole);
    if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
        return [0, 1, 2].map(|k| a[k] + v * ab[k] + w * ac[k]);
    }
    let sides = [along(a, b), along(a, c), along(b, c)];
    sides.into_iter().min_by(|p, q| dot(*p, *p).total_cmp(&dot(*q, *q))).unwrap_or(a)
}
