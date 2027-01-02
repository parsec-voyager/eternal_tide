//! A bend: a horn that goes round a part of a circle, its round section as thick at either end as its map says and
//! evenly thicker or thinner between ([`Bend`]); a whole ring too. All the balls whose middles are on the arc, so its
//! skin is smooth and runs on without a seam into whatever starts at its end as thick and the same way.
//!
//! It's told from a place on the arc near an eye ([`Arc`]): how far the eye is out of the skin there, and which way.
//! Everything else of it is that and small differences, worked out the same way here and in the host's shader: so the
//! wall of a horn a million times the view is as true as a twig's, and a flight's distance as true beside one of any
//! size. Lengths in an arc are in radii of its circle, angles round it from that place.

use super::{M3, add, dot, length, less, times, turned};
use crate::chart::V3;
use crate::mandelbrot::{float_parts, shifted, to_float};
use crate::numbers::quotient;
use crate::place::Place as Point;
use dashu::base::{BitTest, SquareRoot};
use dashu::integer::{IBig, UBig};
use std::f64::consts::{PI, TAU};

/// Bits whole numbers have past a place's own, for the rounding of what's worked out from it
const GUARD: i64 = 48;
/// How thick a bend is at the least, of its circle's radius: what's told in those would have no digits left at a point
const LEAST: f64 = 1.0e-4;
/// The angle of a series is halved so often first
const HALVED: usize = 8;

/// A solid of this kind in its piece's units
#[derive(Clone, Debug)]
pub struct Bend {
    /// The circle's middle; the ways from there to the arc's start and on from that, and across the circle: unit vectors
    /// at right angles, right-handed
    pub middle: V3,
    pub start: V3,
    pub ahead: V3,
    pub axis: V3,
    /// The circle's radius and how far round it goes (a whole ring has no ends)
    pub circle: f64,
    pub turn: f64,
    pub ring: bool,
    /// How thick it is at its two ends, and how much thicker by the radian
    pub radii: [f64; 2],
    pub thicker: f64,
    /// What its map says, which all of that is worked out from: where it starts, the axis, and where it ends as an
    /// angle's cosine and sine
    pub from: V3,
    pub across: V3,
    pub end: [f64; 2],
}

/// A bend beside an eye, to the last digit: as the place on it nearest the eye has it; the eye from the balls at its two
/// ends, the way out from each, how far off it is and how far its middle; and how far off its side is there and the way
/// straight out of that, if that's nearest. Lengths in map units but the arc's, endless past a float's range
pub(super) struct Exact {
    pub arc: Arc,
    pub ends: [(V3, f64, f64); 2],
    pub side: Option<(f64, V3)>,
}

/// What's told of an arc from a place on it: everything for a point beside the eye, and what a host draws it from
#[derive(Clone, Copy, Debug)]
pub struct Arc {
    /// From the circle's middle to the place, and the circle's axis: unit vectors at right angles
    pub out: V3,
    pub axis: V3,
    /// The circle's radius (map units); all other lengths are in these
    pub circle: f64,
    /// How thick it is at the place, and how much thicker by the radian, which is the sine of how its skin leans too
    pub thick: f64,
    pub lean: f64,
    /// How far the eye is out of the skin there, straight out from the arc in the plane across it at the place (but for
    /// the lean), and how far along the arc from where that's nearest. The way out: how far round from `out` to the axis
    pub above: f64,
    pub along: f64,
    pub way: f64,
    /// From the place to the arc's two ends (a ring's: half way round from it)
    pub ends: [f64; 2],
    pub ring: bool,
}

/// How a bend is seen along a line that comes near it: how thick it is there at the least, and how round it is from
/// inside and from outside. So near its wall (and no wall of it is nearer otherwise) it's nowhere more hollow than a
/// ball of that radius
#[derive(Clone, Copy, Debug)]
pub(super) struct Hollow {
    pub thick: f64,
    pub inside: f64,
    pub outside: f64,
}

impl Hollow {
    /// Of an arc of a circle one a side: how far round it goes, its thickness at its ends, and how much thicker by the
    /// radian
    fn new(turn: f64, radii: [f64; 2], lean: f64) -> Hollow {
        let (least, most) = (radii[0].min(radii[1]), radii[0].max(radii[1]));
        // (the hole in the middle, and where it's all but closed the gap between its ends)
        let gap = if turn > PI && turn < TAU { (0.5 * turn).sin() } else { 1.0 };
        let outside = (1.0 - lean * lean).sqrt().min(gap) - most;
        Hollow { thick: least.min(1.0 - most), inside: least, outside: outside.max(0.0) }
    }

    /// In units so many times smaller
    pub fn times(self, size: f64) -> Hollow {
        Hollow { thick: self.thick * size, inside: self.inside * size, outside: self.outside * size }
    }
}

/// The square root of a whole number (0 of one under 0)
fn root(x: &IBig) -> IBig {
    if *x > IBig::ZERO { IBig::from(UBig::try_from(x.clone()).unwrap_or(UBig::ZERO).sqrt()) } else { IBig::ZERO }
}

/// Whether a turn is one (1) or has a mirror in it (-1): there an arc goes on left-handed about its axis, so it's told by
/// the one the other way
fn handed(turn: &M3) -> f64 {
    let [a, b, c] = *turn;
    dot(a, [b[1] * c[2] - b[2] * c[1], b[2] * c[0] - b[0] * c[2], b[0] * c[1] - b[1] * c[0]]).signum()
}

/// The cosine and sine of a float, in fixed point of bits
fn turned_by(angle: f64, bits: i64) -> [IBig; 2] {
    let bits = bits + 2 * HALVED as i64 + 8;
    let (mantissa, power) = float_parts(angle);
    let small = shifted(&mantissa, power + bits - HALVED as i64);
    let one = IBig::ONE << bits as usize;
    let (mut cosine, mut sine) = (one.clone(), IBig::ZERO);
    let (mut term, mut k) = (one.clone(), 1);
    loop {
        term = ((&term * &small) >> bits as usize) / IBig::from(k);
        if term.is_zero() || term == -IBig::ONE {
            break;
        }
        let part = if k % 2 == 0 { &mut cosine } else { &mut sine };
        if k % 4 < 2 {
            *part += &term
        } else {
            *part -= &term
        }
        k += 1;
    }
    for _ in 0..HALVED {
        (cosine, sine) =
            ((&cosine * &cosine - &sine * &sine) >> bits as usize, (&cosine * &sine) >> (bits - 1) as usize);
    }
    let cut = 2 * HALVED as i64 + 8;
    [shifted(&cosine, -cut), shifted(&sine, -cut)]
}

/// How far round a way (x, y) is from x, from 0 to under a whole turn, in fixed point of bits: a float's angle, and the
/// rest of it, all but nothing, by the series of its tangent
fn round_to(x: &IBig, y: &IBig, bits: i64) -> IBig {
    let size = x.bit_len().max(y.bit_len()) as i64;
    let near = to_float(y, size).atan2(to_float(x, size));
    let near = if near < 0.0 && !y.is_zero() { near + TAU } else { near };
    let [cosine, sine] = turned_by(near, bits);
    let (on, off) = (x * &cosine + y * &sine, y * &cosine - x * &sine);
    let mut term = if on.is_zero() { IBig::ZERO } else { (off << bits as usize) / on };
    let square = (&term * &term) >> bits as usize;
    let (mut rest, mut k) = (IBig::ZERO, 1);
    while !term.is_zero() && term != -IBig::ONE {
        rest += &term / IBig::from(k);
        term = -((&term * &square) >> bits as usize);
        k += 2;
    }
    let (mantissa, power) = float_parts(near);
    (shifted(&mantissa, power + bits) + rest).max(IBig::ZERO)
}

/// Where along an arc of a circle one a side the ball nearest a point is: how far round from straight under the point,
/// which is so far from the axis and above the circle's plane (None: nowhere, the point is all but on the axis and the
/// arc's thicker end is nearest)
fn leans(far: f64, high: f64, lean: f64) -> Option<f64> {
    let square = lean * lean;
    let under = (far * far - square) * (1.0 - square) - square * high * high;
    if !(under >= 0.0) || far * far < square {
        return None;
    }
    let root = under.sqrt();
    let apart = (far * far + 1.0 + high * high - 2.0 * square - 2.0 * root).max(0.0).sqrt();
    Some((lean * apart).atan2(square + root))
}

impl Bend {
    /// As its map says it: a circle's middle and axis, the point of it where it starts, how many degrees it goes round
    /// and how thick it is at its ends
    pub fn new(middle: V3, axis: V3, from: V3, degrees: f64, radii: [f64; 2]) -> Result<Bend, String> {
        let out = less(from, middle);
        let circle = length(out);
        let most = radii[0].max(radii[1]);
        if !(circle > most) {
            return Err(format!("a bend {most} thick round a circle of {circle}: it has to be thinner"));
        }
        let thinnest = radii[0].min(radii[1]);
        if !(thinnest >= LEAST * circle) {
            return Err(format!("a bend {thinnest} thick round a circle of {circle}: at least {LEAST} of that"));
        }
        if !(degrees > 0.0 && degrees <= 360.0) {
            return Err(format!("a bend of {degrees} degrees, not over 0 and up to 360"));
        }
        let start = times(out, 1.0 / circle);
        let long = length(axis);
        let off = dot(axis, start) / long;
        if !(off.abs() < 1.0e-3) {
            return Err(format!("an axis {axis:?} that's not across the way from the middle to the start"));
        }
        let straight = less(times(axis, 1.0 / long), times(start, off));
        let straight = times(straight, 1.0 / length(straight));
        let ring = degrees == 360.0;
        let turn = if ring { TAU } else { degrees.to_radians() };
        let end = if ring { [1.0, 0.0] } else { [turn.cos(), turn.sin()] };
        if ring && radii[0] != radii[1] {
            return Err(format!("a whole ring as thick as {radii:?}: one thickness all round"));
        }
        // (narrower by more than the way it goes, one end's ball would hold the other)
        if !((radii[1] - radii[0]).abs() < 0.9 * turn * circle) {
            return Err(format!("a bend from {} thick to {}, too short for that", radii[0], radii[1]));
        }
        let [x, y, z] = straight;
        let [a, b, c] = start;
        let ahead = [y * c - z * b, z * a - x * c, x * b - y * a];
        let thicker = (radii[1] - radii[0]) / turn;
        Ok(Bend { middle, start, ahead, axis: straight, circle, turn, ring, radii, thicker, from, across: axis, end })
    }

    /// As a line that comes near it has it
    pub(super) fn hollow(&self) -> Hollow {
        let turn = if self.ring { TAU } else { self.turn };
        Hollow::new(turn, self.radii.map(|radius| radius / self.circle), self.thicker / self.circle).times(self.circle)
    }

    /// The middle of its section so far round
    pub fn at(&self, turn: f64) -> V3 {
        let (sine, cosine) = turn.sin_cos();
        add(self.middle, times(add(times(self.start, cosine), times(self.ahead, sine)), self.circle))
    }

    /// The ball at either end
    pub fn ends(&self) -> [(V3, f64); 2] {
        [(self.at(0.0), self.radii[0]), (self.at(self.turn), self.radii[1])]
    }

    /// Balls that hold all of it, one after the other
    pub fn balls(&self) -> impl Iterator<Item = (V3, f64)> + '_ {
        const PARTS: usize = 24;
        // (the skin between two of them stands out by less than a part's sagitta)
        let part = self.turn / PARTS as f64;
        let more = self.circle * (1.0 - (0.5 * part).cos());
        (0..=PARTS).map(move |k| {
            let turn = k as f64 * part;
            (self.at(turn), self.radii[0] + self.thicker * turn + more)
        })
    }

    /// How far off none of it is left, from x
    pub fn past(&self, x: V3) -> f64 {
        length(less(x, self.middle)) + self.circle + self.radii[0].max(self.radii[1])
    }

    /// A point as the circle has it, in its radii: toward the start and on from there, and along the axis
    fn inward(&self, x: V3) -> V3 {
        let w = less(x, self.middle);
        [self.start, self.ahead, self.axis].map(|way| dot(w, way) / self.circle)
    }

    /// How far round x is nearest, if that's on it
    fn nearest(&self, [a, b, high]: V3) -> Option<f64> {
        let turn = b.atan2(a) + leans(a.hypot(b), high, self.thicker / self.circle)?;
        let turn = turn.rem_euclid(TAU);
        (self.ring || turn <= self.turn).then_some(turn.min(self.turn))
    }

    /// How far x is from its skin but for its ends (under 0 inside; past them: as far as their sections are)
    pub fn off_side(&self, x: V3) -> f64 {
        let p = self.inward(x);
        if let Some(turn) = self.nearest(p) {
            return length(less(x, self.at(turn))) - self.radii[0] - self.thicker * turn;
        }
        let section = |turn: f64, radius: f64| {
            let (sine, cosine) = turn.sin_cos();
            let out = add(times(self.start, cosine), times(self.ahead, sine));
            let ahead = less(times(self.ahead, cosine), times(self.start, sine));
            let w = less(x, self.at(turn));
            let aside = dot(w, out).hypot(dot(w, self.axis)) - radius;
            dot(w, ahead).hypot(aside.max(0.0))
        };
        section(0.0, self.radii[0]).min(section(self.turn, self.radii[1]))
    }

    /// How far x is from it (under 0 inside) and the way straight out from it there
    pub fn away(&self, x: V3) -> (f64, V3) {
        let ball = |(center, radius): (V3, f64)| {
            let out = less(x, center);
            let far = length(out);
            (far - radius, if far > 0.0 { times(out, 1.0 / far) } else { self.axis })
        };
        let mut best = (f64::INFINITY, self.axis);
        let mut take = |found: (f64, V3)| {
            if found.0 < best.0 {
                best = found;
            }
        };
        if let Some(turn) = self.nearest(self.inward(x)) {
            take(ball((self.at(turn), self.radii[0] + self.thicker * turn)));
        }
        if !self.ring {
            self.ends().into_iter().for_each(|end| take(ball(end)));
        }
        best
    }

    /// The place on it to tell it by from x: where x is nearest
    fn place(&self, x: V3) -> f64 {
        let off = |turn: f64| length(less(x, self.at(turn))) - self.radii[0] - self.thicker * turn;
        // (a thinner end may be nearer than where between them it's nearest: it's as far round as it's thin)
        let places = [self.nearest(self.inward(x)), Some(0.0), Some(self.turn)];
        places.into_iter().flatten().min_by(|&a, &b| off(a).total_cmp(&off(b))).unwrap_or(0.0)
    }

    /// As a point x of its piece has it, in the piece's units
    pub fn arc(&self, x: V3) -> Arc {
        let turn = self.place(x);
        let (sine, cosine) = turn.sin_cos();
        let out = add(times(self.start, cosine), times(self.ahead, sine));
        let ahead = less(times(self.ahead, cosine), times(self.start, sine));
        let w = times(less(x, self.at(turn)), 1.0 / self.circle);
        let (lean, thick) = (self.thicker / self.circle, (self.radii[0] + self.thicker * turn) / self.circle);
        let (side, along, high) = (dot(w, out), dot(w, ahead), dot(w, self.axis));
        Arc {
            out,
            axis: self.axis,
            circle: self.circle,
            thick,
            lean,
            above: (1.0 - lean * lean).sqrt() * side.hypot(high) - lean * along - thick,
            along: along + thick * lean,
            way: high.atan2(side),
            ends: if self.ring { [-PI, PI] } else { [-turn, self.turn - turn] },
            ring: self.ring,
        }
    }

    /// As an eye has it that's so near a part of it that floats wouldn't do, turn being the piece's: in whole numbers,
    /// rounded to floats at the end
    pub(super) fn exact(&self, eye: &Point, turn: M3) -> Exact {
        let bits = eye.bits + GUARD;
        let fixed = |x: f64| {
            let (mantissa, power) = float_parts(x);
            shifted(&mantissa, power + bits)
        };
        let vector = |v: V3| v.map(fixed);
        let sum = |a: &[IBig; 3], b: &[IBig; 3]| (0..3).map(|k| &a[k] * &b[k]).sum::<IBig>();
        let cut = |x: IBig| x >> bits as usize;
        let middle = vector(self.middle);
        let from = vector(self.from);
        let w: [IBig; 3] = std::array::from_fn(|k| shifted(&eye.center[k], GUARD) - &middle[k]);
        // The circle's own axes: from its middle to the start, across it, and on from the start
        let u: [IBig; 3] = std::array::from_fn(|k| &from[k] - &middle[k]);
        let square = sum(&u, &u);
        let circle = root(&square);
        let across = vector(self.across);
        let off = sum(&across, &u);
        let n: [IBig; 3] = std::array::from_fn(|k| &across[k] - &off * &u[k] / &square);
        let long = root(&sum(&n, &n));
        let v: [IBig; 3] = std::array::from_fn(|k| {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            cut(&n[i] * &u[j] - &n[j] * &u[i])
        });
        let wide = root(&sum(&v, &v));
        let [x, y, high] = [sum(&w, &u) / &circle, sum(&w, &v) / &wide, sum(&w, &n) / &long];
        // How far round it goes, and how much thicker it gets by the radian
        let end = self.end.map(fixed);
        let whole = if self.ring { None } else { Some(round_to(&end[0], &end[1], bits)) };
        let [first, last] = self.radii.map(fixed);
        let thicker = whole.as_ref().map_or(IBig::ZERO, |whole| ((&last - &first) << bits as usize) / whole);
        // Where the eye is nearest: leans(), its lengths squared in twice the bits
        let (far, round, flat) = (&x * &x + &y * &y, &circle * &circle, &thicker * &thicker);
        let under = (&far - &flat) * (&round - &flat) - &flat * (&high * &high);
        let mut place = None;
        if under >= IBig::ZERO && far >= flat {
            let rooted = root(&under);
            let apart = root(&(&far + &round + &high * &high - ((&flat + &rooted) << 1)));
            let (on, aside) = (&flat + &rooted, &thicker * &apart);
            let ways = [&x * &on - &y * &aside, &x * &aside + &y * &on];
            let size = root(&(&ways[0] * &ways[0] + &ways[1] * &ways[1]));
            if !size.is_zero() {
                let ways = ways.map(|way| (way << bits as usize) / &size);
                let turned = round_to(&ways[0], &ways[1], bits);
                if whole.as_ref().is_none_or(|whole| turned <= *whole) {
                    place = Some((turned, ways));
                }
            }
        }
        // (its ends, told in any case)
        let one = IBig::ONE << bits as usize;
        let reach = root(&(&end[0] * &end[0] + &end[1] * &end[1]));
        let ends = [[one.clone(), IBig::ZERO], end.each_ref().map(|part| (part << bits as usize) / &reach)];
        let float = |x: &IBig| eye.unit.under(x, bits);
        let axes = [(&u, &circle), (&v, &wide), (&n, &long)]
            .map(|(way, long)| turned(turn, way.each_ref().map(|part| quotient(part, long))));
        // The eye from the arc's middle line so far round: out from there, on along it, and along the axis
        let from_line = |ways: &[IBig; 2]| {
            let out = cut(&x * &ways[0] + &y * &ways[1]) - &circle;
            (out, cut(&y * &ways[0] - &x * &ways[1]))
        };
        let seen = [0, 1].map(|k| {
            let ((out, on), radius) = (from_line(&ends[k]), [&first, &last][k]);
            let far = root(&(&out * &out + &on * &on + &high * &high));
            let way = |x: &IBig| if far.is_zero() { 0.0 } else { quotient(x, &far) };
            let [cosine, sine] = ends[k].each_ref().map(|part| to_float(part, bits));
            let [out, on, high] = [way(&out), way(&on), way(&high)];
            let way: V3 = std::array::from_fn(|k| {
                (cosine * out - sine * on) * axes[0][k] + (sine * out + cosine * on) * axes[1][k] + high * axes[2][k]
            });
            (if far.is_zero() { axes[2] } else { way }, float(&(&far - radius)), float(&far))
        });
        // (the lean: how much thicker by the length of the arc)
        let lean = (&thicker << bits as usize) / &circle;
        let straight = root(&(&one * &one - &lean * &lean));
        let section = |(turned_to, ways): &(IBig, [IBig; 2])| {
            let (out, on) = from_line(ways);
            let thick = &first + cut(&thicker * turned_to);
            let aside = root(&(&out * &out + &high * &high));
            let above = cut(&straight * &aside - &lean * &on) - &thick;
            let along = &on + cut(&thick * &lean);
            (out, thick, above, along)
        };
        // (a thinner end may be nearer than where between them it's nearest)
        let last = seen[1].1 < seen[0].1;
        let nearer = |place: &(IBig, [IBig; 2])| self.ring || float(&section(place).2) <= seen[last as usize].1;
        let place = place.filter(nearer);
        let between = place.is_some();
        let (turned_to, ways) = place.unwrap_or_else(|| {
            (if last { whole.clone().unwrap_or(IBig::ZERO) } else { IBig::ZERO }, ends[last as usize].clone())
        });
        let (out, thick, above, along) = section(&(turned_to.clone(), ways.clone()));
        let of_circle = |x: &IBig| quotient(x, &circle);
        let angle = |x: &IBig| to_float(x, bits);
        let [cosine, sine] = ways.each_ref().map(|part| to_float(part, bits));
        let (out_way, lean) = (add(times(axes[0], cosine), times(axes[1], sine)), angle(&lean));
        let side = handed(&turn);
        let way = side * of_circle(&high).atan2(of_circle(&out));
        let arc = Arc {
            out: out_way,
            axis: times(axes[2], side),
            circle: float(&circle),
            thick: of_circle(&thick),
            lean,
            above: of_circle(&above),
            along: of_circle(&along),
            way,
            ends: whole.as_ref().map_or([-PI, PI], |whole| [-angle(&turned_to), angle(&(whole - &turned_to))]),
            ring: self.ring,
        };
        Exact { arc, ends: seen, side: between.then(|| (float(&above), arc.straight_out(way))) }
    }
}

/// A point as one place of an arc has it: how far it is out of the skin there, how far along the arc from where that's
/// nearest, and out from the middle line and along the axis
struct Section {
    above: f64,
    along: f64,
    out: f64,
    high: f64,
}

impl Arc {
    /// The way on along the arc from the place
    pub fn ahead(&self) -> V3 {
        let ([x, y, z], [a, b, c]) = (self.axis, self.out);
        [y * c - z * b, z * a - x * c, x * b - y * a]
    }

    fn straight(&self) -> f64 {
        (1.0 - self.lean * self.lean).sqrt()
    }

    /// Where the eye is as the place has it: out from the middle line, on along the arc and along the axis
    fn eye(&self) -> V3 {
        let on = self.along - self.thick * self.lean;
        let aside = (self.above + self.lean * self.along) / self.straight() + self.thick * self.straight();
        [aside * self.way.cos(), on, aside * self.way.sin()]
    }

    /// A point that's by from the eye (out, on and along the axis as the place has them) as the arc has it so far on from
    /// the place
    fn section(&self, by: V3, turn: f64) -> Section {
        let [out, on, high] = self.eye();
        let (half, sine) = ((0.5 * turn).sin(), turn.sin());
        let back = 2.0 * half * half;
        // (how much further out and on than the eye at the place)
        let more = by[0] - back * (1.0 + out + by[0]) + sine * (on + by[1]);
        let on_more = by[1] - back * (on + by[1]) - sine * (1.0 + out + by[0]);
        let aside = out.hypot(high);
        let now = (out + more).hypot(high + by[2]);
        let wider = (more * (2.0 * out + more) + by[2] * (2.0 * high + by[2])) / (aside + now).max(f64::MIN_POSITIVE);
        let leans = self.lean * (on_more + turn);
        Section {
            above: self.above + self.straight() * wider - leans,
            along: self.along + on_more + self.lean * self.lean * turn,
            out: out + more,
            high: high + by[2],
        }
    }

    /// How far a point that's by from the eye (map units and axes) is out of its skin where that's nearest between its
    /// ends, if it is anywhere, and the way straight out of it there
    pub fn away(&self, by: V3) -> Option<(f64, V3)> {
        let ahead = self.ahead();
        let by = [self.out, ahead, self.axis].map(|way| dot(by, way) / self.circle);
        let [out, on, high] = self.eye();
        let [x, y, high] = [1.0 + out + by[0], on + by[1], high + by[2]];
        let turn = y.atan2(x) + leans(x.hypot(y), high, self.lean)?;
        let [low, most] = self.ends;
        let turn = [turn, turn + TAU, turn - TAU].into_iter().find(|turn| self.ring || (low..=most).contains(turn))?;
        let there = self.section(by, turn);
        let (sine, cosine) = turn.sin_cos();
        // (straight out: from the ball's middle there)
        let radius = self.thick + self.lean * turn;
        let on = there.along - radius * self.lean;
        let far = there.out.hypot(there.high).hypot(on);
        let [a, b, c] = [there.out, on, there.high].map(|x| if far > 0.0 { x / far } else { 0.0 });
        let way = std::array::from_fn(|k| {
            (cosine * a - sine * b) * self.out[k] + (sine * a + cosine * b) * ahead[k] + c * self.axis[k]
        });
        Some((there.above * self.circle, way))
    }

    /// The way straight out of its skin at the place, so far round from `out` to the axis
    pub fn straight_out(&self, way: f64) -> V3 {
        let (sine, cosine) = way.sin_cos();
        let out = add(times(self.out, cosine), times(self.axis, sine));
        less(times(out, self.straight()), times(self.ahead(), self.lean))
    }

    /// How round it is at the place: as a ball of what radius (map units, endless past a float's range). It's no rounder
    /// than it's thick, or than the hole in the middle of its circle
    pub fn round(&self) -> f64 {
        if self.circle.is_finite() { self.thick.min(1.0 - self.thick) * self.circle } else { f64::INFINITY }
    }

    /// As a line that comes near it has it (map units)
    pub(super) fn hollow(&self) -> Hollow {
        let turn = if self.ring { TAU } else { self.ends[1] - self.ends[0] };
        Hollow::new(turn, self.ends.map(|turn| self.thick + self.lean * turn), self.lean).times(self.circle)
    }

    /// As its piece is turned and made so big
    pub fn placed(&self, turn: &M3, size: f64) -> Arc {
        let side = handed(turn);
        Arc {
            out: turned(*turn, self.out),
            axis: times(turned(*turn, self.axis), side),
            circle: self.circle * size,
            way: self.way * side,
            ..*self
        }
    }

    /// As an eye has it that's by further on (map units and axes), told from the same place
    pub fn moved(&self, by: V3) -> Arc {
        let by = [self.out, self.ahead(), self.axis].map(|way| dot(by, way) / self.circle);
        let there = self.section(by, 0.0);
        let way = if there.out == 0.0 && there.high == 0.0 { self.way } else { there.high.atan2(there.out) };
        Arc { above: there.above, along: there.along, way, ..*self }
    }

    /// How far the eye is from it (map units, under 0: inside)
    pub fn distance(&self) -> f64 {
        let side = self.away([0.0; 3]).map_or(f64::INFINITY, |(away, _)| away);
        if self.ring {
            return side;
        }
        // (a ball touches its skin where that's nearest: off it by so much out and so much along)
        let balls = self.ends.map(|turn| {
            let (there, radius) = (self.section([0.0; 3], turn), self.thick + self.lean * turn);
            let out = there.above + radius;
            let along = (there.along + self.lean * there.above) / self.straight();
            (there.above * (out + radius) + along * along) / (out.hypot(along) + radius)
        });
        (balls[0].min(balls[1]) * self.circle).min(side)
    }

    /// Of the ring of its skin so far on from the place: how far the eye's above it, where that's nearest, and how far
    /// from the arc's line there, and how far along that from it (of the circle's radius)
    pub fn seen(&self, turn: f64) -> [f64; 3] {
        let there = self.section([0.0; 3], turn);
        [there.above, there.out.hypot(there.high), there.along]
    }

    /// Where the middle of its ball is so far on from the place, from the eye (map units and axes), and how big that is
    pub fn ball(&self, turn: f64) -> (V3, f64) {
        let (there, radius) = (self.section([0.0; 3], turn), self.thick + self.lean * turn);
        let (sine, cosine) = turn.sin_cos();
        let (out, on) = (there.out, there.along - radius * self.lean);
        let way = add(times(self.out, sine * on - cosine * out), times(self.ahead(), -sine * out - cosine * on));
        (times(less(way, times(self.axis, there.high)), self.circle), radius * self.circle)
    }

    /// The ball at an end, as if a cone without a length began there and went on as the bend does: the way out from its
    /// axis to the eye, and the axis, into the bend; how far off its side the eye is, how far from the axis, and how far
    /// along the side (map units); and how much narrower that gets by the length
    pub fn end(&self, end: usize) -> (V3, V3, [f64; 3], f64) {
        let (turn, into) = (self.ends[end], if end == 0 { 1.0 } else { -1.0 });
        let there = self.section([0.0; 3], turn);
        let (sine, cosine) = turn.sin_cos();
        let (here, on) = (self.out, self.ahead());
        let (out, ahead) = (add(times(here, cosine), times(on, sine)), less(times(on, cosine), times(here, sine)));
        let aside = there.out.hypot(there.high);
        let way = if aside > 0.0 { [there.out / aside, there.high / aside] } else { [1.0, 0.0] };
        let up = into * (there.along - (self.thick + self.lean * turn) * self.lean);
        let along = up * self.straight() + into * aside * self.lean;
        let numbers = [there.above, aside, along].map(|x| x * self.circle);
        (add(times(out, way[0]), times(self.axis, way[1])), times(ahead, into), numbers, -into * self.lean)
    }

    /// Where the middle of its circle is from the eye (map units and axes)
    pub fn middle(&self) -> V3 {
        less(self.ball(0.0).0, times(self.out, self.circle))
    }

    /// A point of its skin from the eye (map units and axes), so far on from the place and so far round from where the
    /// ring of it there is nearest the eye: the shader's too
    pub fn skin(&self, turn: f64, round: f64) -> V3 {
        let (there, straight) = (self.section([0.0; 3], turn), self.straight());
        let (sine, cosine) = turn.sin_cos();
        let (here, on) = (self.out, self.ahead());
        let (out, ahead) = (add(times(here, cosine), times(on, sine)), less(times(on, cosine), times(here, sine)));
        let far = there.out.hypot(there.high);
        let [a, b] = if far > 0.0 { [there.out / far, there.high / far] } else { [1.0, 0.0] };
        let (toward, aside) = (add(times(out, a), times(self.axis, b)), less(times(self.axis, a), times(out, b)));
        let nearest =
            add(times(toward, -(there.above + self.lean * there.along) / straight), times(ahead, -there.along));
        let radius = (self.thick + self.lean * turn) * straight;
        let half = (0.5 * round).sin();
        let off = add(times(toward, -2.0 * half * half), times(aside, round.sin()));
        times(add(nearest, times(off, radius)), self.circle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Random(u64);

    impl Random {
        fn between(&mut self, a: f64, b: f64) -> f64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            a + (b - a) * ((self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64 / (1u64 << 53) as f64)
        }

        fn way(&mut self) -> V3 {
            loop {
                let v = [0; 3].map(|_| self.between(-1.0, 1.0));
                let r = length(v);
                if (0.1..1.0).contains(&r) {
                    return times(v, 1.0 / r);
                }
            }
        }

        fn bend(&mut self) -> Bend {
            loop {
                let (middle, out, circle) = (times(self.way(), 0.7), self.way(), self.between(0.2, 1.5));
                let other = self.way();
                let axis = less(other, times(out, dot(other, out)));
                let degrees = if self.between(0.0, 1.0) < 0.15 { 360.0 } else { self.between(5.0, 360.0) };
                let one = self.between(0.01, 0.9) * circle;
                let two = if degrees == 360.0 { one } else { self.between(0.01, 0.9) * circle };
                let from = add(middle, times(out, circle));
                if let Ok(bend) = Bend::new(middle, axis, from, degrees, [one, two]) {
                    return bend;
                }
            }
        }
    }

    /// The balls it's made of, looked through one by one and then closer about the nearest
    fn by_balls(bend: &Bend, x: V3) -> f64 {
        let off = |turn: f64| length(less(x, bend.at(turn))) - bend.radii[0] - bend.thicker * turn;
        let count = 720;
        let mut best =
            (0..=count).map(|k| bend.turn * k as f64 / count as f64).min_by(|a, b| off(*a).total_cmp(&off(*b)));
        let mut step = bend.turn / count as f64;
        while step > 1e-12 {
            let about = best.unwrap();
            best = [about - step, about, about + step]
                .into_iter()
                .map(|turn| turn.clamp(0.0, bend.turn))
                .min_by(|a, b| off(*a).total_cmp(&off(*b)));
            step *= 0.6;
        }
        off(best.unwrap())
    }

    #[test]
    fn a_bend_is_as_far_as_the_nearest_of_its_balls() {
        let mut random = Random(88172645463325252);
        for _ in 0..3000 {
            let bend = random.bend();
            let x = times(random.way(), random.between(0.0, 3.0));
            let (away, way) = bend.away(x);
            let balls = by_balls(&bend, x);
            assert!((away - balls).abs() < 1e-9, "{away} for {balls}: {bend:?} from {x:?}");
            // (straight out from it: a step that way is that much further, if it isn't from inside)
            if away > 1e-3 {
                let on = bend.away(add(x, times(way, 1e-4))).0;
                assert!((on - away - 1e-4).abs() < 1e-8, "{on} after {away}: {bend:?}");
            }
            let past = bend.past(x);
            assert!(bend.balls().all(|(center, radius)| length(less(x, center)) + radius <= past + 0.05 * bend.circle));
        }
    }

    #[test]
    fn an_arc_tells_points_beside_the_eye_as_the_bend_does() {
        let mut random = Random(0x9e3779b97f4a7c15);
        for _ in 0..3000 {
            let bend = random.bend();
            let (eye, by) =
                (times(random.way(), random.between(0.0, 3.0)), times(random.way(), random.between(0.0, 1.0)));
            let x = add(eye, by);
            let arc = bend.arc(eye);
            let moved = arc.moved(by);
            let (away, whole) = (moved.distance(), bend.away(x).0);
            assert!((away - whole).abs() < 1e-9, "{away} for {whole}: {bend:?} from {eye:?} by {by:?}");
            let turn = arc.ends[0] + random.between(0.0, bend.turn);
            let point = add(x, moved.skin(turn, random.between(-3.1, 3.1)));
            let off = bend.off_side(point);
            // (a ring has none)
            for (end, (center, radius)) in moved.ends.into_iter().zip(bend.ends()).filter(|_| !bend.ring) {
                let (middle, own) = moved.ball(end);
                assert!(length(less(add(x, middle), center)) < 1e-9 && (own - radius).abs() < 1e-12, "{bend:?}");
            }
            // (on it, or in it where it comes round through itself)
            assert!(off < 1e-9 && (off > -1e-9 || bend.thicker != 0.0), "{off} off its skin: {bend:?}");
            let side = bend
                .nearest(bend.inward(x))
                .map(|turn| length(less(x, bend.at(turn))) - bend.radii[0] - bend.thicker * turn);
            match (arc.away(by), side) {
                (Some((away, _)), Some(side)) => {
                    assert!((away - side).abs() < 1e-9, "{away} for {side}: {bend:?} from {eye:?} by {by:?}");
                }
                (None, None) => {}
                // (on the edge of its end either may be)
                (found, side) => {
                    let turn = bend.nearest(bend.inward(x)).unwrap_or(0.0);
                    let edge = turn.min(bend.turn - turn) < 1e-9;
                    let far = bend.inward(x);
                    let middle = leans(far[0].hypot(far[1]), far[2], bend.thicker / bend.circle).is_none();
                    assert!(edge || middle, "{found:?} for {side:?}: {bend:?}");
                }
            }
        }
    }

    #[test]
    fn whole_numbers_tell_an_arc_as_floats_do_and_go_on_past_them() {
        let mut random = Random(0xd1342543de82ef95);
        let same = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        for round in 0..600 {
            let bend = random.bend();
            // (in a piece as it is, or in a mirrored one)
            let turn = if round % 3 > 0 { same } else { [[0.0, -1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, -1.0]] };
            // An eye by its skin or an end, so many digits above it
            let about = bend.turn * random.between(-0.05, 1.05).clamp(0.0, 1.0);
            let off = times(random.way(), random.between(0.0, 2.0) * (bend.radii[0] + bend.thicker * about));
            let eye = add(bend.at(about), off);
            let digits = random.between(0.0, 200.0);
            let unit = 10f64.powf(-digits);
            let mut place = Point::new(["0", "0", "0"], unit).unwrap();
            place.center = place.at(times(eye, 1.0 / unit));
            let Exact { arc, ends, side } = bend.exact(&place, turn);
            let floats = bend.arc(eye).placed(&turn, 1.0);
            if let Some((away, way)) = side {
                let (there, its) = bend.away(eye);
                let its = turned(turn, its);
                assert!((away * unit - there).abs() < 1e-11, "{round}: {away} for {there}");
                assert!(length(less(way, its)) < 1e-8, "{round}: {way:?} for {its:?}");
            }
            let near = |a: f64, b: f64, name: &str| {
                assert!((a - b).abs() < 1e-11 * (1.0 + a.abs()), "{round} {name}: {a} for {b}, {bend:?} from {eye:?}");
            };
            near(arc.circle * unit, floats.circle, "circle");
            // (beside an end, one may tell it by the end and the other by a place a rounding off it)
            near(arc.above, floats.above, "above");
            near(arc.along, floats.along, "along");
            near(arc.thick, floats.thick, "thick");
            near(arc.lean, floats.lean, "lean");
            (0..3).for_each(|k| near(arc.out[k], floats.out[k], "out"));
            (0..3).for_each(|k| near(arc.axis[k], floats.axis[k], "axis"));
            (0..2).for_each(|k| near(arc.ends[k], floats.ends[k], "ends"));
            for ((way, away, far), (center, radius)) in ends.into_iter().zip(bend.ends()) {
                let out = turned(turn, less(eye, center));
                near(away * unit, length(out) - radius, "an end's ball");
                near(far * unit, length(out), "an end");
                (0..3).for_each(|k| near(way[k], out[k] / length(out), "the way from an end"));
            }
            // A point a tenth of a millionth of the unit beside it: the same told from there as from here
            let step = times(random.way(), 1e3);
            let mut beside = place.clone();
            beside.center = place.at(step);
            let step = turned(turn, step);
            let there = bend.exact(&beside, turn).arc;
            if let (Some((here, way)), Some((there, its))) = (arc.away(step), there.away([0.0; 3])) {
                let size = 1e3 + here.abs() * 1e-3;
                assert!((here - there).abs() < 1e-11 * size, "{round}: {here} for {there}, 1e{digits:.0} down");
                assert!(length(less(way, its)) < 1e-11, "{round}: {way:?} for {its:?}");
            }
        }
    }

    #[test]
    fn angles_in_whole_numbers_are_true_to_the_last_digit() {
        let mut random = Random(7);
        for _ in 0..200 {
            let angle = random.between(0.0, TAU);
            let [cosine, sine] = turned_by(angle, 900);
            let one = IBig::ONE << 1800usize;
            let square = &cosine * &cosine + &sine * &sine;
            assert!((square - one).bit_len() < 910);
            let back = round_to(&cosine, &sine, 900);
            let (mantissa, power) = float_parts(angle);
            assert!((back - shifted(&mantissa, power + 900)).bit_len() < 8);
        }
    }
}
