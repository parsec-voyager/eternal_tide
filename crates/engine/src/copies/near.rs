//! What's near an eye in a copies map ([`Near`]): the pieces whose balls come within a reach of it, found from the
//! piece that holds the place, in all those above and down into the others they hold. A piece no bigger than the reach
//! is kept whole, a [`Twig`], the eye's place in it a float vector; of a bigger one the solids that come near, each a
//! [`Limb`], and its copies in turn. Every one's place is the exact one, rounded once ([`Look::exact`]): floats, with
//! how far they may be off, only tell what's surely out of reach.

use super::address::{Name, Piece};
use super::bend::Arc;
use super::block::Block;
use super::disk::Disk;
use super::ends::Bare;
use super::place::Place;
use super::rules::{Form, Kind, Rules, Spot, across};
use super::{M3, add, columns, dot, length, less, times, turned};
use crate::chart::V3;
use crate::mandelbrot::{float_parts, shifted, to_float};
use crate::numbers::quotient;
use crate::place::{Place as Point, Wide};
use dashu::base::SquareRoot;
use dashu::integer::{IBig, UBig};
use std::collections::VecDeque;

/// Floats' own rounding, with the sums a step makes
const ROUNDED: f64 = 8.0 * f64::EPSILON;
/// A bigger piece's place is taken exactly again once floats may be this share of its size off, a twig's once they may
/// be this share of the reach off
const OFF: f64 = 1.0e-13;
const TWIG_OFF: f64 = 1.0e-14;
/// No way to a solid's middle line is told nearer to it than this share of the reach
const MIDDLE: f64 = 1.0e-30;
/// As far as a neighborhood reaches (map units): a float still holds what's as good as flat there (ROUND)
const FARTHEST: f64 = 1.0e280;
/// A solid that's as round as a ball this many times the reach or more, where it's nearest the eye, is as good as flat:
/// told as a wall that ends WALL reaches from there ([`Limb::wall`]). To be drawn it's flat sooner: a millionth of the
/// view's reach is far under a pixel there
const ROUND: f64 = 1.0e12;
pub(super) const ROUND_DRAWN: f64 = 1.0e6;
const WALL: f64 = 1.0e6;
/// The most pieces a neighborhood is made of. Of a map whose copies lie in each other there may be more, without end
const MOST: usize = 20_000;
/// And how many of them one within the other, down from one the place is in: a thread's stack holds some two thousand
const DEEPEST: usize = 1 << 10;
/// How many pieces up a piece of a kind with a whole shape is asked for its walls' shades: one in thousands of millions
/// has a wall that's still not told by then, and that one's is plain
const COLORED: usize = 32;

/// A piece small enough for floats beside the eye
#[derive(Clone, Copy, Debug)]
pub(super) struct Twig {
    pub name: Name,
    pub turn: M3,
    /// Its unit in map units, and the eye in it
    pub size: f64,
    pub x: V3,
    /// Rules::color()'s
    pub color: u32,
    /// The kind of piece that holds it and which of its spots (None: the top)
    pub above: Option<(usize, usize)>,
}

/// A solid of a bigger piece about the eye, in map units and axes: how far the eye is from its two ends' balls and its
/// side, and which way and how sharply each curves, so that a point beside the eye is as far as the eye and a small
/// difference, whatever the solid's size
#[derive(Clone, Copy, Debug)]
pub(super) struct Limb {
    /// (a disk's and a box's: the ball about it)
    pub ends: [Round; 2],
    pub told: Told,
    pub radii: [f64; 2],
    /// What of it shows from outside the solids about it (ends.rs)
    pub bare: Bare,
    /// The radius of its piece's ball
    pub piece: f64,
    pub color: u32,
    /// Its piece's (Name::mark())
    pub mark: u32,
}

/// What's between its ends
#[derive(Clone, Copy, Debug)]
pub(super) enum Told {
    /// A cone's side (None: one end holds the other, and that's all there is)
    Cone(Option<Side>),
    Disk(Disk),
    Block(Block),
    Bend(Arc),
}

/// How far a point is from a center (or an axis), told by the way out from it at the eye and 1 over how far that is
#[derive(Clone, Copy, Debug)]
pub(super) struct Round {
    pub away: f64,
    pub out: V3,
    pub curve: f64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Side {
    pub round: Round,
    pub axis: V3,
    pub lean: (f64, f64),
    /// How far along the side the eye is, from its start and to its end
    pub along: [f64; 2],
}

impl Round {
    /// How much further from the center a point is that's by from the eye, and the way out there
    fn more(&self, by: V3) -> (f64, V3) {
        let out = add(self.out, times(by, self.curve));
        let far = length(out);
        let more = (2.0 * dot(self.out, by) + self.curve * dot(by, by)) / (1.0 + far);
        (more, if far > 0.0 { times(out, 1.0 / far) } else { self.out })
    }

    fn away(&self, by: V3) -> (f64, V3) {
        let (more, out) = self.more(by);
        (self.away + more, out)
    }
}

/// The square root of a fixed point number of twice the bits
fn root(x: &IBig) -> IBig {
    if *x > IBig::ZERO { IBig::from(UBig::try_from(x.clone()).unwrap_or(UBig::ZERO).sqrt()) } else { IBig::ZERO }
}

impl Limb {
    /// Of a kind's solid, what shows of each (Rules::bare()) told for all of them, from its piece's place of the
    /// eye: in fixed point, rounded to floats at the end
    fn new(kind: &Kind, which: usize, bare: &[Bare], eye: &Point, turn: M3, reach: f64, looks: [u32; 2]) -> Limb {
        Limb::rounded(kind, which, bare, eye, turn, reach, looks).wall(reach, ROUND)
    }

    fn rounded(kind: &Kind, which: usize, bare: &[Bare], eye: &Point, turn: M3, reach: f64, looks: [u32; 2]) -> Limb {
        let (solid, bare, [color, mark]) = (&kind.solids[which], bare[which], looks);
        // (past a float's range it's endless)
        let units = |x: f64| Wide::new(x, 0).over(eye.unit).float();
        let (bits, radii) = (eye.bits, solid.radii.map(units));
        let bare = Bare { ends: bare.ends.map(units), ..bare };
        let piece = units(kind.radius);
        let fixed = |x: f64| {
            let (mantissa, power) = float_parts(x);
            shifted(&mantissa, power + bits)
        };
        let float = |x: &IBig| eye.unit.under(x, bits);
        let product = |a: &IBig, b: &IBig| (a * b) >> bits as usize;
        let sum = |a: &[IBig; 3], b: &[IBig; 3]| (0..3).map(|k| &a[k] * &b[k]).sum::<IBig>();
        // Out along a vector so long, what's away of it being so far (in the middle any way is out)
        let round = |w: &[IBig; 3], long: &IBig, away: &IBig, middle: V3| {
            let out = if long.is_zero() { middle } else { turned(turn, w.each_ref().map(|x| quotient(x, long))) };
            Round { away: float(away), out, curve: 1.0 / float(long).max(MIDDLE * reach) }
        };
        let end = |center: V3, radius: f64| {
            let w: [IBig; 3] = std::array::from_fn(|k| &eye.center[k] - fixed(center[k]));
            let long = root(&sum(&w, &w));
            (round(&w, &long, &(&long - fixed(radius)), [1.0, 0.0, 0.0]), w)
        };
        let (from, w) = end(solid.from, solid.radii[0]);
        if let Some(bend) = &solid.bend {
            let exact = bend.exact(eye, turn);
            let round = |(out, away, far): (V3, f64, f64)| Round { away, out, curve: 1.0 / far.max(MIDDLE * reach) };
            let ends = exact.ends.map(round);
            let limb = Limb { ends, told: Told::Bend(exact.arc), radii, bare, piece, color, mark };
            if limb.round() > ROUND * reach {
                // (its circle may be past a float's range: how far off it is isn't told by that, then)
                let nearer = if ends[1].away < ends[0].away { ends[1] } else { ends[0] };
                let (above, out) = exact.side.unwrap_or((nearer.away, nearer.out));
                return limb.flat(above, out, reach);
            }
            return limb;
        }
        if let Form::Block(half) = solid.form {
            let (out, low) = (columns(&turn), w.each_ref().map(|x| *x < IBig::ZERO));
            let along = |k: usize| if low[k] { -&w[k] } else { w[k].clone() };
            let block = Block {
                out: std::array::from_fn(|k| times(out[k], if low[k] { -1.0 } else { 1.0 })),
                above: std::array::from_fn(|k| float(&(along(k) - fixed(half[k])))),
                half: half.map(units),
                hidden: Block::from_nearer(bare.hidden, low),
            };
            return Limb { ends: [from; 2], told: Told::Block(block), radii, bare, piece, color, mark };
        }
        // How far the eye is along an axis so long, and the way out from that and how far
        let beside = |axis: &[IBig; 3], long: &IBig| {
            let up = sum(&w, axis) / long;
            let aside: [IBig; 3] = std::array::from_fn(|k| &w[k] - (&up * &axis[k]) / long);
            let far = root(&sum(&aside, &aside));
            (up, aside, far)
        };
        if solid.form == Form::Disk {
            let axis = solid.axis.map(fixed);
            let (up, aside, far) = beside(&axis, &root(&sum(&axis, &axis)));
            let back = up < IBig::ZERO;
            let (up, thick) = (if back { -up } else { up }, fixed(solid.radii[1]));
            let past = &far - (fixed(solid.radii[0]) - &thick);
            let axis = times(turned(turn, solid.axis), if back { -1.0 } else { 1.0 });
            let round = round(&aside, &far, &past, across(axis));
            // How far it is from the middle of the ring's round
            let long = root(&(&past * &past + &up * &up));
            let ring = float(&(&long - &thick));
            let disk = Disk {
                out: round.out,
                axis,
                above: float(&(&up - &thick)),
                curve: round.curve,
                past: round.away,
                ring,
                thick: radii[1],
            };
            let limb = Limb { ends: [from; 2], told: Told::Disk(disk), radii, bare, piece, color, mark };
            if past > IBig::ZERO && limb.round() > ROUND * reach {
                // (which way out of its edge that is: no float may hold how far past it and up it is)
                let out = add(times(round.out, quotient(&past, &long)), times(axis, quotient(&up, &long)));
                return limb.flat(ring, out, reach);
            }
            return limb;
        }
        if solid.lean.is_none() {
            return Limb { ends: [from; 2], told: Told::Cone(None), radii, bare, piece, color, mark };
        }
        let (to, _) = end(solid.to, solid.radii[1]);
        let (narrow, wide) = (fixed(solid.radii[1]), fixed(solid.radii[0]));
        let axis: [IBig; 3] = std::array::from_fn(|k| fixed(solid.to[k]) - fixed(solid.from[k]));
        let long = root(&sum(&axis, &axis));
        let sine = ((&wide - narrow) << bits as usize) / &long;
        let cosine = root(&((IBig::ONE << (2 * bits as usize)) - &sine * &sine));
        let (up, aside, far) = beside(&axis, &long);
        let away = product(&far, &cosine) + product(&up, &sine) - wide;
        let along = product(&up, &cosine) - product(&far, &sine);
        let rest = product(&long, &cosine) - &along;
        let axis = turned(turn, solid.axis);
        let side = Side {
            round: round(&aside, &far, &away, across(axis)),
            axis,
            lean: (to_float(&sine, bits), to_float(&cosine, bits)),
            along: [float(&along), float(&rest)],
        };
        Limb { ends: [from, to], told: Told::Cone(Some(side)), radii, bare, piece, color, mark }
    }

    /// How round it is where it's nearest the eye: as a ball or a pipe of what radius (map units, endless past a float's
    /// range). It's nowhere much rounder close by: a cone's side goes over into a ball at least as big as it's thick there
    /// (0: a box's sides are flat as they are, and its edges sharp at any size)
    fn round(&self) -> f64 {
        match &self.told {
            Told::Cone(Some(side)) if side.along[0] > 0.0 && side.along[1] > 0.0 => {
                (1.0 / side.round.curve - side.round.away * side.lean.1).abs()
            }
            Told::Cone(Some(side)) if side.along[0] > 0.0 => self.radii[1],
            Told::Cone(_) => self.radii[0],
            Told::Disk(_) => self.radii[1],
            Told::Block(_) => 0.0,
            Told::Bend(arc) => arc.round(),
        }
    }

    /// The same as a flat wall, if it's as good as one all through the reach. The eye may be near the round end of a branch
    /// or the edge of a disk whose size no float holds, or their squares: how far it is from the wall and which way is
    /// all there is to tell, so what's told is a disk with its face there, its edge many reaches off. (Till 26 December
    /// 2026 a dive in a tree ended 309 decades down, every distance endless from there on; and at a disk's edge or a
    /// branch's end the way to it was lost, or drawn askew, long before.)
    pub fn wall(self, reach: f64, round: f64) -> Limb {
        if !(self.round() > round * reach) {
            return self;
        }
        let (above, axis) = self.away([0.0; 3]);
        self.flat(above, axis, reach)
    }

    /// The eye so far above a wall, that way straight out from it
    fn flat(self, above: f64, axis: V3, reach: f64) -> Limb {
        let thick = WALL * reach;
        let ring = thick.hypot(above + thick) - thick;
        let disk = Disk { out: across(axis), axis, above, curve: 1.0 / thick, past: -thick, ring, thick };
        Limb { told: Told::Disk(disk), radii: [3.0 * thick, thick], ..self }
    }

    pub fn wide(&self) -> f64 {
        match &self.told {
            Told::Cone(_) => Form::Cone,
            Told::Disk(_) => Form::Disk,
            Told::Block(block) => Form::Block(block.half),
            Told::Bend(_) => Form::Bend([0.0; 3]),
        }
        .wide(self.radii)
    }

    /// Solid::thick()'s
    pub fn thick(&self) -> Option<f64> {
        let Told::Bend(arc) = &self.told else { return None };
        // (where it's told from, the nearest to the eye)
        Some(arc.round())
    }

    /// How far off none of it is left, from a point by from the eye
    pub fn past(&self, by: V3) -> f64 {
        if let Told::Bend(arc) = &self.told {
            // (none of it is farther from an end than the circle is wide)
            return self.ends[0].away(by).0 + 2.0 * (self.radii[0] + arc.circle + self.radii[1]);
        }
        // (across an end's ball: how far its center was from the eye, less how far its side was; one whose size no float
        // holds is never past)
        let past = |end: &Round| {
            if end.curve > 0.0 { end.away(by).0 + 2.0 * (1.0 / end.curve - end.away) } else { f64::INFINITY }
        };
        past(&self.ends[0]).max(past(&self.ends[1]))
    }

    /// How far a point by from the eye is from its side (under 0 inside), and the way straight out from it there
    pub fn away(&self, by: V3) -> (f64, V3) {
        let side = match &self.told {
            Told::Cone(Some(side)) => side,
            Told::Cone(None) => return self.ends[0].away(by),
            Told::Disk(disk) => return disk.moved(by).away(),
            Told::Block(block) => return block.moved(by).away(),
            Told::Bend(arc) => {
                let ends = if arc.ring { &[] } else { &self.ends[..] };
                let ends = ends.iter().map(|end| end.away(by));
                let found = arc.away(by).into_iter().chain(ends).min_by(|a, b| a.0.total_cmp(&b.0));
                return found.unwrap_or_else(|| self.ends[0].away(by));
            }
        };
        let (sine, cosine) = side.lean;
        let up = dot(by, side.axis);
        let (more, out) = side.round.more(less(by, times(side.axis, up)));
        let along = up * cosine - more * sine;
        if side.along[0] + along <= 0.0 {
            self.ends[0].away(by)
        } else if side.along[1] - along <= 0.0 {
            self.ends[1].away(by)
        } else {
            (side.round.away + more * cosine + up * sine, add(times(out, cosine), times(side.axis, sine)))
        }
    }
}

pub(super) struct Near {
    /// The map point it's about, and how far from it anything at all is in it
    pub eye: V3,
    pub reach: f64,
    pub twigs: Vec<Twig>,
    pub limbs: Vec<Limb>,
    /// The pieces the home piece is in, from it up, as far as it goes (Name::copy())
    pub home: Vec<Piece>,
    /// Whether there's nothing further: a map with a top, all of it within reach
    pub all: bool,
    /// How many pieces were looked in for it, and whether that's too many ([`MOST`]): then there may be anything else,
    /// right by the eye too
    looked: usize,
    pub crowded: bool,
}

/// How far the nearest solid's side is from p at the most: somewhere in the piece that holds the place there's one. No
/// farther than FARTHEST: from there on down it's the bigger pieces' own solids that are near, told exactly
pub(super) fn within(rules: &Rules, place: &Place, p: V3) -> f64 {
    let (at, kind) = (place.point(p), place.piece().piece().kind(rules));
    // (a hair more, for its own rounding)
    let far = 1.000_001 * (length(less(at.floats(), kind.center)) + kind.radius);
    Wide::new(far, 0).over(at.unit).float().min(FARTHEST)
}

/// A step of the way from the piece that holds the place to the one the search is at: up out of a spot or down into it,
/// to a piece of a size, and the eye there once it's been asked for
struct Step<'a> {
    spot: &'a Spot,
    up: bool,
    size: Wide,
    eye: Option<Point>,
}

struct Look<'a> {
    rules: &'a Rules,
    /// A map unit in the home piece's units
    unit: Wide,
    near: Near,
    /// The eye in the piece that holds the place, and the way from there
    held: Point,
    way: Vec<Step<'a>>,
    /// How many pieces down from that way up it is
    down: usize,
}

impl Near {
    pub fn new(rules: &Rules, place: &Place, eye: V3, reach: f64) -> Near {
        let home = place.piece().home_side().to_vec();
        let (twigs, limbs) = (Vec::new(), Vec::new());
        let near = Near { eye, reach, twigs, limbs, home, all: false, looked: 0, crowded: false };
        let mut look = Look { rules, unit: place.unit(), near, held: place.point(eye), way: Vec::new(), down: 0 };
        look.climb(place);
        look.near
    }
}

impl<'a> Look<'a> {
    /// The eye in the piece the search is at, exactly, from the last one on the way it's been asked for in
    fn exact(&mut self) -> &Point {
        let known = self.way.iter().rposition(|step| step.eye.is_some()).map_or(0, |k| k + 1);
        for k in known..self.way.len() {
            let (before, rest) = self.way.split_at_mut(k);
            let from = before.last().and_then(|step| step.eye.as_ref()).unwrap_or(&self.held);
            let step = &mut rest[0];
            let unit = self.unit.over(step.size);
            step.eye = Some(if step.up { step.spot.out(from, unit) } else { step.spot.inward(from, unit) });
        }
        self.way.last().and_then(|step| step.eye.as_ref()).unwrap_or(&self.held)
    }

    /// The piece that holds the place and those above it, each with its own solids and its other copies
    fn climb(&mut self, place: &Place) {
        let rules = self.rules;
        let (mut piece, mut from) = (*place.piece().piece(), None);
        // Those above it, as far up as they've been asked for
        let mut ahead = VecDeque::new();
        let (mut x, mut off) = (self.held.floats(), 0.0);
        let mut above = place.piece().above(rules);
        // The last piece up to look in, of a map without a top
        let mut last = None;
        loop {
            off += ROUNDED * length(x);
            let kind = piece.kind(rules);
            let (size, out) = (piece.size.over(self.unit).float(), length(less(x, kind.center)));
            let height = piece.name.height;
            let whole = kind.radius * size <= self.near.reach;
            let holds = out <= kind.radius && !(whole && self.near.reach.is_finite());
            if let (Some(rare), Some(height), None, true) = (rules.look_up, height, last, holds) {
                last = Some(self.lowest(height, x) + rare);
            }
            // (its color may be told by those above it)
            while ahead.len() < if kind.whole.is_some() { COLORED } else { 1 } {
                let Some(holder) = above.next() else { break };
                ahead.push_back(holder);
            }
            let color = piece.color(rules, ahead.iter());
            if whole {
                // (with whatever was found in it)
                self.near.twigs.clear();
                self.near.limbs.clear();
                if out - off <= kind.radius + self.near.reach / size {
                    self.twig(&piece, x, off, color);
                }
            } else {
                self.inside(&piece, x, off, from, color);
            }
            let highest = last.is_some_and(|last| height.is_some_and(|height| height >= last));
            if highest || self.near.crowded {
                return;
            }
            let (Some(spot), Some(holder)) = (piece.spot(rules), ahead.pop_front()) else {
                self.near.all = whole;
                return;
            };
            if holder.name.height.is_some_and(|height| height == self.near.home.len()) {
                self.near.home.push(holder);
            }
            self.way.push(Step { spot, up: true, size: holder.size, eye: None });
            x = add(spot.at, times(turned(spot.turn, x), spot.scale));
            off *= spot.scale;
            (from, piece) = (piece.which(), holder);
        }
    }

    /// Of the pieces the home piece is in, the lowest that's bigger than the reach and has the eye in its ball, down
    /// from one that is, the eye there being x: what's above is looked for so far up from there, whichever piece holds
    /// the place
    fn lowest(&self, height: usize, mut x: V3) -> usize {
        for below in (0..height).rev() {
            let piece = &self.near.home[below];
            let (Some(spot), kind) = (piece.spot(self.rules), piece.kind(self.rules)) else { return below + 1 };
            x = spot.inward_floats(x);
            let whole = kind.radius * piece.size.over(self.unit).float() <= self.near.reach;
            if whole || !(length(less(x, kind.center)) <= kind.radius) {
                return below + 1;
            }
        }
        0
    }

    /// A piece bigger than the reach: its own solids and the copies it holds, but for the one the search comes from.
    /// The eye in it is x, off at the most, and its color is known
    fn inside(&mut self, piece: &Piece, mut x: V3, mut off: f64, but: Option<usize>, color: u32) {
        self.near.looked += 1;
        self.near.crowded |= self.near.looked + self.near.twigs.len() > MOST;
        if self.near.crowded {
            return;
        }
        let (rules, kind) = (self.rules, piece.kind(self.rules));
        if off > OFF * kind.radius {
            x = self.exact().floats();
            off = ROUNDED * length(x);
        }
        let (size, reach) = (piece.size.over(self.unit), self.near.reach);
        let within = Wide::new(reach, 0).over(size).float();
        let bare = rules.bare(piece.name.kind, piece.above);
        for (which, solid) in kind.solids.iter().enumerate() {
            // (one with the eye so deep in it that all within reach is inside has nothing there either)
            if solid.away(x).0.abs() - off - ROUNDED * (length(x) + kind.radius) <= within {
                let looks = [solid.color.unwrap_or(color), piece.name.mark()];
                let limb = Limb::new(kind, which, bare, self.exact(), piece.turn, reach, looks);
                self.near.limbs.push(limb);
            }
        }
        for (which, spot) in kind.spots.iter().enumerate().filter(|(which, _)| Some(*which) != but) {
            let (picked, name) = piece.name.copy(rules, &self.near.home, which);
            let (center, radius) = spot.balls[picked];
            if length(less(x, center)) - off - ROUNDED * length(x) > radius + within {
                continue;
            }
            let copy = piece.copy(rules, which, name);
            let off = (off + ROUNDED * (length(x) + length(spot.at))) / spot.scale;
            let x = spot.inward_floats(x);
            self.way.push(Step { spot, up: false, size: copy.size, eye: None });
            let color = rules.color(copy.name.kind, Some((piece.name.kind, which, color)));
            if radius * size.float() <= reach {
                self.twig(&copy, x, off, color);
            } else if self.down < DEEPEST {
                self.down += 1;
                self.inside(&copy, x, off, None, color);
                self.down -= 1;
            } else {
                self.near.crowded = true;
            }
            self.way.pop();
        }
    }

    fn twig(&mut self, piece: &Piece, mut x: V3, off: f64, color: u32) {
        let size = piece.size.over(self.unit).float();
        if off * size > TWIG_OFF * self.near.reach {
            x = self.exact().floats();
        }
        self.near.twigs.push(Twig { name: piece.name, turn: piece.turn, size, x, color, above: piece.above });
    }
}
