//! Maps made of copies of themselves (trees whose branches end in trees, and any shape built so), to be drawn as
//! triangles: kinds of piece, each with solids of its own and spots that hold smaller copies of the kinds ([`Rules`]).
//! Nothing's laid out ahead: a piece is known by the way to it, up and down from the home piece ([`Address`]), so the
//! map goes down for ever, and up for ever too unless it's given a top.
//!
//! A flight keeps its place as a point in a piece it's in ([`Place`]), and a piece's copies are taken as exact, so
//! nothing it sees depends on how it came there, how deep it is or how long it's flown. What it asks of the map (the
//! nearest surface, whether a move or a ray meets it: [`crate::surface::Surface`]) is a search ([`Flown`]):
//!
//! - every piece whose ball ([`Rules`]: about everything that grows from it) comes near, in the piece it's in and all
//!   those above, found once and used until the flight has left that neighborhood (its pieces small enough for floats
//!   beside the eye, the solids of the bigger ones by how far off they are and how they curve there, worked out in
//!   whole numbers);
//! - then those pieces' copies, the nearest first, until nothing left can be nearer.
//!
//! A solid's wall is a surface from both sides: in a trunk, what's nearest is its wall or a twig that has grown into
//! it. So a limb a million times the drone's size with the drone deep in it is as good as not there until the drone
//! comes up to that size, and it changes nothing from which height it's been looked for.
//!
//! What's drawn is picked from the same pieces ([`pick`]): the solids a pixel thick or more (a flat disk two across or
//! more), as a host's shader takes them.
//!
//! What's under a hundredth of its distance is left out of the distance (auto scale's), and comes in smoothly: a
//! piece's copies are held back by the part of its ball not yet eased in, so the distance never jumps as they come.

mod address;
pub mod bend;
mod block;
pub mod cells;
pub mod digits;
mod disk;
mod ends;
mod near;
mod place;
mod rules;
mod search;
mod shown;

pub use address::{Address, Piece};
pub use ends::WHOLLY;
pub use place::Place;
pub use rules::{Form, Kind, Rules, Solid, Spot};
pub use shown::{Ask, Picked, Shown, pick};

use crate::chart::V3;
use crate::march::{dot, length, plus as add, turned};
use crate::place::Wide;
use crate::surface::{FINE, MET, Surface, TOUCH};
use near::Near;
use search::{Line, Nearest};
use std::cell::{Cell, RefCell};
use std::sync::Arc;

/// A matrix's rows
pub type M3 = [[f64; 3]; 3];

fn less(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn times(a: V3, k: f64) -> V3 {
    a.map(|x| x * k)
}

fn same() -> M3 {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}

/// A matrix's columns as rows: of a turn, the way back
fn columns(m: &M3) -> M3 {
    std::array::from_fn(|j| std::array::from_fn(|k| m[k][j]))
}

fn product(a: &M3, b: &M3) -> M3 {
    let b = columns(b);
    a.map(|row| b.map(|column| dot(row, column)))
}

/// A flight in a copies map, as it asks about it: map points and lengths are the map's, float64, about its origin
pub struct Flown {
    pub rules: Arc<Rules>,
    place: Place,
    /// What was found about the last eye
    near: RefCell<Option<Near>>,
    /// How many searches have come to their limit
    limited: Cell<u64>,
}

/// A neighborhood is found again once the surface is nearer than this share of its reach, and reaches this many times
/// as far as the surface was
const CLOSE: f64 = 1.0 / 256.0;
const REACH: f64 = 8.0;
/// Where floats run out in a neighborhood: this share of its reach isn't told from nothing
const LOST: f64 = 1.0 / (1u64 << 40) as f64;
/// Past the first, each time round is some hundred times nearer: on a surface to the last digit there'd be no end
const ROUNDS: usize = 12;
/// And one more for as many times as a round brings it nearer at the most, that the first is farther than a map unit
/// (a place far down in a piece it's in): halvings
const ROUND: f64 = 36.0;
/// The piece that holds the place is this many times as big as what's near at the most, if there's one BIGGER times
/// smaller that will do
const FAR_BIGGER: f64 = 4096.0;
const BIGGER: f64 = 16.0;
/// Flown::inside()'s
const SHUT_IN: f64 = 8.0;
/// A ray is followed neighborhood by neighborhood, each this many times as far as the last
const FARTHER: f64 = 4096.0;

impl Flown {
    pub fn new(rules: Arc<Rules>, place: Place) -> Flown {
        Flown { rules, place, near: RefCell::new(None), limited: Cell::new(0) }
    }

    pub fn place(&self) -> &Place {
        &self.place
    }

    /// The map scaled by k (a power of two) about pivot, which lands on the map's origin
    pub fn rescale(&mut self, k: f64, pivot: V3) {
        self.place.scale(k, pivot);
        self.near.replace(None);
    }

    /// The place held by the piece the drone at the map point p is in: bookkeeping, for a tick now and then
    pub fn hold(&mut self, p: V3) -> bool {
        let another = self.place.hold(&self.rules, p);
        // (that may be a big one with nothing but air there, what's near p being in another's copies: every search
        // would go the long way up from it and down again, with digits for all of it)
        let near = self.nearest(p, 0.0, false).map_or(f64::INFINITY, |found| found.distance.max(found.piece));
        let holder = self.place.holder(&self.rules);
        let far_bigger = !holder.at_most(Wide::new(FAR_BIGGER * near, 0));
        (far_bigger && self.place.hold_smaller(&self.rules, p, holder.times(1.0 / BIGGER))) || another
    }

    /// How many searches have come to their limit so far (each answered by what's surely clear)
    pub fn limited(&self) -> u64 {
        self.limited.get()
    }

    /// How far off the wall is of the solid the point p is in (None: it's in none). A wall over SHUT_IN times as far
    /// off as the surface nearest p doesn't count: a place in a tree without a top is deep in some giant's limb every
    /// few hundred pieces up, with nothing of it about. For a map's start: a wall holds the drone in as it keeps it out
    pub fn inside(&self, p: V3) -> Option<f64> {
        let least = self.nearest(p, 0.0, false)?.distance;
        let most = SHUT_IN * least;
        if !(least > 0.0 && most.is_finite()) {
            return None;
        }
        // (a hair less, for the rounding of either)
        Near::new(&self.rules, &self.place, p, most).holds(&self.rules, 0.999 * least, most)
    }

    /// What's nearest p: from what was found about the last eye while that holds, else from a neighborhood about p,
    /// taken again nearer round it until the answer is no tiny part of it
    fn nearest(&self, p: V3, finest: f64, eased: bool) -> Option<Nearest> {
        if !p.iter().all(|x| x.is_finite()) {
            return None;
        }
        let mut near = self.near.borrow_mut();
        let (mut last, mut round, mut rounds) = (None, 0, ROUNDS);
        while round < rounds {
            round += 1;
            let mut reach = None;
            if let Some(near) = near.as_ref() {
                // (what's not in the neighborhood is so far from p at the least)
                let known = near.reach - length(less(p, near.eye));
                let mut found = near.nearest(&self.rules, p, finest, eased);
                if found.limited && known >= 0.0 {
                    self.limited.set(self.limited.get() + 1);
                    found.distance = found.distance.min(known);
                    return Some(found);
                }
                let there = found.distance.max(finest).max(LOST * near.reach);
                if found.distance <= known {
                    if there >= CLOSE * near.reach {
                        return Some(found);
                    }
                    last = Some(found);
                }
                // (a search that came to its limit doesn't tell how far the surface is: from as far as it may be)
                reach = Some(REACH * there).filter(|reach| reach.is_finite() && !found.limited);
            }
            let reach = reach.unwrap_or_else(|| {
                let within = near::within(&self.rules, &self.place, p);
                rounds = ROUNDS + (within.log2() / ROUND).max(0.0) as usize;
                within
            });
            *near = Some(Near::new(&self.rules, &self.place, p, reach));
        }
        last
    }

    /// Where the ray from from along way (a unit vector) first meets what's drawn from there, within far, thin being
    /// how many radians across that is at the least (Picked::thin): exactly, as a pixel's middle does
    pub fn seen(&self, from: V3, way: V3, thin: f64, far: f64) -> Option<f64> {
        self.first(from, way, far, [0.0; 2], 0.0, thin)
    }

    /// Where a line from a along way (a unit vector) first meets the surface, by far, as within, finest and thin say
    /// (Line)
    fn first(&self, a: V3, way: V3, far: f64, within: [f64; 2], finest: f64, thin: f64) -> Option<f64> {
        if !(a.iter().chain(&way).all(|x| x.is_finite()) && far > 0.0) {
            return None;
        }
        // (what's near a is likely known: from there on, farther each time)
        self.nearest(a, finest, false)?;
        let near = self.near.borrow();
        let (mut from, mut own) = (0.0, None);
        loop {
            let known = own.as_ref().or(near.as_ref())?;
            // (one that has every piece there is has them however far off)
            let to = (known.reach - length(less(a, known.eye)) - within[0]) / (1.0 + within[1]);
            let to = if known.all { far } else { to.min(far) };
            if to > from {
                let line = Line { a, way, from, to, within, finest, thin };
                let (met, limited) = known.first(&self.rules, &line);
                self.limited.set(self.limited.get() + limited as u64);
                if met.is_some() || to >= far {
                    return met;
                }
                from = to;
            }
            let reach = (FARTHER * known.reach).min(known.reach + 2.0 * far);
            if !reach.is_finite() {
                return None;
            }
            own = Some(Near::new(&self.rules, &self.place, a, reach));
        }
    }
}

impl Surface for Flown {
    fn step(&self, p: V3, finest: f64) -> f64 {
        self.nearest(p, finest, false).map_or(0.0, |found| found.distance)
    }

    fn measure(&self, p: V3, finest: f64) -> Option<(f64, V3)> {
        self.nearest(p, finest, true).filter(|found| found.distance > 0.0).map(|found| (found.distance, found.way))
    }

    /// By a search along the whole move at once: beside a surface a march would stall
    fn crossing(&self, a: V3, b: V3, finest: f64) -> Option<(f64, f64)> {
        let by = less(b, a);
        let far = length(by);
        let first = self.step(a, finest);
        if !(far > 0.0) || far < first {
            return None;
        }
        let along = self.first(a, times(by, 1.0 / far), far, [MET * first, 0.0], finest, 0.0)?;
        Some((along, far - along))
    }

    /// With what's drawn from there alone, a pixel thick or more
    fn meets(&self, from: V3, way: V3, pixel: f64, far: f64) -> Option<f64> {
        self.first(from, way, far, [0.0, TOUCH * pixel], 0.0, FINE * pixel)
    }
}
