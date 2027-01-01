//! How far a solid's ends stand out of what's about them ([`Rules::bare`]): most of a tree's are in its other solids, a
//! branch's foot in its trunk, a leaf's in the twig, and where two parts of a bent branch meet, each one's in the
//! other's. Nobody outside sees such an end, so a host needn't draw it, nor the side of a box that lies on another solid
//! or in it. It's worked out once, as the rules are made: of a kind's own solids, and at each spot of those of the piece
//! that holds the copy too.

use super::rules::{Form, Kind, Rules, Solid, Spot, across};
use super::{add, dot, length, less, times};
use crate::chart::V3;
use std::f64::consts::PI;

/// An end is looked at in so many points, as evenly as the golden angle has them, and each stands for all that's within
/// this share of its radius
const POINTS: usize = 256;
const SPREAD: f64 = 0.1;
/// An end of a bend standing out by this share of its radius or less isn't drawn
const SEAMLESS: f64 = 1.0e-3;
/// Two balls are one if they differ by less than this share of their radius
const SAME: f64 = 1.0e-9;
/// How much of a box's side shows is told in so many parts, from as many points along it each way
pub const WHOLLY: u8 = 15;
const ALONG: usize = 16;

/// What of a solid shows from outside the others
#[derive(Clone, Copy, Debug)]
pub(super) struct Bare {
    /// How far its two ends stand out, in its piece's units (0: they're wholly in others)
    pub ends: [f64; 2],
    /// Of a box, how much shows of its side at the high end of each axis, and of the one at the low end: 0 if it lies
    /// wholly in another solid, or else 1 to [`WHOLLY`], what stands on it left out too
    pub shows: [[u8; 2]; 3],
}

/// Another solid, as the piece has it whose solid is looked at, and whether that has the same ball at an end and leaves
/// it to the one that's looked at
struct Other<'a> {
    solid: &'a Solid,
    whose: Whose<'a>,
    same: bool,
}

/// The piece's own, or of what holds it, at a spot there, or of what it holds at one of its own
enum Whose<'a> {
    Own,
    Holder(&'a Spot),
    Held(&'a Spot),
}

impl Other<'_> {
    /// How far a point of the piece is from it (under 0 in it)
    fn away(&self, x: V3) -> f64 {
        self.whose.told(x, |x| self.solid.away(x).0)
    }

    fn off_side(&self, x: V3) -> f64 {
        self.whose.told(x, |x| self.solid.off_side(x))
    }
}

impl Whose<'_> {
    /// How far a point of the piece is from something, as whose that is tells it
    fn told(&self, x: V3, away: impl Fn(V3) -> f64) -> f64 {
        match self {
            Whose::Own => away(x),
            Whose::Holder(spot) => away(spot.out_floats(x)) / spot.scale,
            Whose::Held(spot) => away(spot.inward_floats(x)) * spot.scale,
        }
    }
}

impl Solid {
    fn ends(&self) -> [(V3, f64); 2] {
        [(self.from, self.radii[0]), (self.to, self.radii[1])]
    }

    /// Of an end, the way out past it, and how much of a unit vector along that one has that goes out of the ball there
    /// where it goes over into the side (None: it has no side)
    fn past_end(&self, end: usize) -> Option<(V3, f64)> {
        let out = if end == 0 { -1.0 } else { 1.0 };
        if let Some(bend) = &self.bend {
            let (sine, cosine) = [0.0, bend.turn][end].sin_cos();
            let ahead = less(times(bend.ahead, cosine), times(bend.start, sine));
            return (!bend.ring).then(|| (times(ahead, out), -out * bend.thicker / bend.circle));
        }
        self.lean.map(|(sine, _)| (times(self.axis, out), out * sine))
    }

    /// How far x is from its side alone, without the balls at its ends (under 0 in it)
    fn off_side(&self, x: V3) -> f64 {
        if let Some(bend) = &self.bend {
            return bend.off_side(x);
        }
        let Some((sine, cosine)) = self.lean else { return f64::INFINITY };
        let out = less(x, self.from);
        let up = dot(out, self.axis);
        let far = length(less(out, times(self.axis, up)));
        let away = far * cosine + up * sine - self.radii[0];
        let along = up * cosine - far * sine;
        let past = (-along).max(along - self.length * cosine);
        if past > 0.0 { past.hypot(away.max(0.0)) } else { away }
    }
}

/// How far an end stands out of some solids
fn out_of(solid: &Solid, end: usize, others: &[Other]) -> f64 {
    if solid.bend.as_ref().is_some_and(|bend| bend.ring) {
        return 0.0;
    }
    let Some((past, least)) = solid.past_end(end) else { return f64::INFINITY };
    let (center, radius) = solid.ends()[end];
    let mut about: Vec<&Other> = Vec::new();
    for other in others {
        let away = other.away(center);
        if !other.same && away <= -(1.0 - SAME) * radius {
            return 0.0;
        }
        if away < radius {
            about.push(other);
        }
    }
    if about.is_empty() {
        return 2.0 * radius;
    }
    // The part of the ball that isn't the side's: past where it goes over into that, all round the axis
    let one = across(past);
    let two = [0, 1, 2].map(|k| {
        let [i, j] = [(k + 1) % 3, (k + 2) % 3];
        past[i] * one[j] - past[j] * one[i]
    });
    let golden = PI * (3.0 - 5.0f64.sqrt());
    let stands = (0..POINTS).map(|k| {
        let up = least + (1.0 - least) * (k as f64 + 0.5) / POINTS as f64;
        let (aside, (sin, cos)) = ((1.0 - up * up).max(0.0).sqrt(), (golden * k as f64).sin_cos());
        let way = add(times(past, up), add(times(one, aside * cos), times(two, aside * sin)));
        let x = add(center, times(way, radius));
        let away = |other: &&Other| if other.same { other.off_side(x) } else { other.away(x) };
        about.iter().map(away).fold(f64::INFINITY, f64::min)
    });
    let stands = stands.fold(f64::NEG_INFINITY, f64::max);
    // (a bend's goes on into the next one's without a seam: what stands out between two points then is next to nothing)
    if solid.bend.is_some() && stands <= SEAMLESS * radius {
        return 0.0;
    }
    (stands + SPREAD * radius).clamp(0.0, 2.0 * radius)
}

/// Whether two solids' ends are one ball
fn same_ball(a: (V3, f64), b: (V3, f64)) -> bool {
    length(less(a.0, b.0)) <= SAME * a.1 && (a.1 - b.1).abs() <= SAME * a.1
}

/// How much of each side of a box shows ([`Bare::shows`]): none if it lies wholly in one of some solids, its corners in
/// it, and it going on beyond the side's middle; or else what's in none of them, nor of those that stand on it
fn shows(half: V3, middle: V3, others: &[Other], on_it: &[Other]) -> [[u8; 2]; 3] {
    let hair = SAME * length(half);
    let side = |k: usize, way: f64| {
        let [i, j] = [(k + 1) % 3, (k + 2) % 3];
        let at = |a: f64, b: f64, out: f64| {
            let mut x = middle;
            (x[k], x[i], x[j]) = (x[k] + way * (half[k] + out), x[i] + a * half[i], x[j] + b * half[j]);
            x
        };
        let corners = [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]].map(|[a, b]| at(a, b, 0.0));
        let beyond = |a: f64, b: f64| at(a, b, 10.0 * hair);
        let middle = beyond(0.0, 0.0);
        // (those that reach it at all: a kind of hundreds of solids was minutes in the reading without)
        let wide = half[i].hypot(half[j]) + hair;
        let reaches = |other: &&Other| other.away(middle) <= wide;
        let others: Vec<&Other> = others.iter().filter(reaches).collect();
        if others.iter().any(|other| other.away(middle) < 0.0 && corners.iter().all(|&x| other.away(x) <= hair)) {
            return 0;
        }
        let along = |n: usize| (2 * n + 1) as f64 / ALONG as f64 - 1.0;
        let about: Vec<&Other> = others.into_iter().chain(on_it.iter().filter(reaches)).collect();
        let points = (0..ALONG * ALONG).map(|n| beyond(along(n / ALONG), along(n % ALONG)));
        let bare = points.filter(|&x| about.iter().all(|other| other.away(x) >= 0.0)).count();
        (bare * WHOLLY as usize).div_ceil(ALONG * ALONG).max(1) as u8
    };
    [0, 1, 2].map(|k| [1.0, -1.0].map(|way| side(k, way)))
}

/// What shows of each solid of one of some kinds, held at a spot of a holder if it's that
fn bare(kinds: &[Kind], kind: usize, holder: Option<(&Kind, &Spot)>) -> Vec<Bare> {
    let kind = &kinds[kind];
    let others = |k: usize, same: &dyn Fn(usize, &Solid) -> bool| -> Vec<Other> {
        let own = kind.solids.iter().enumerate().filter(|(j, _)| *j != k);
        let own = own.map(|(j, solid)| Other { solid, whose: Whose::Own, same: same(j, solid) });
        let above = holder.iter().flat_map(|(kind, spot)| {
            kind.solids.iter().map(|solid| Other { solid, whose: Whose::Holder(spot), same: false })
        });
        own.chain(above).collect()
    };
    // What goes on from a bend's end: the solids of a copy there, if it's always the same one's
    let below = |ball: (V3, f64)| {
        let spots = kind.spots.iter().filter(|spot| spot.kinds.len() == 1);
        spots.flat_map(move |spot| {
            kinds[spot.kinds[0]].solids.iter().map(move |solid| {
                let there = |(center, radius): (V3, f64)| (spot.out_floats(center), spot.scale * radius);
                let same = solid.lean.is_some() || solid.bend.is_some();
                let same = same && solid.ends().into_iter().any(|end| same_ball(ball, there(end)));
                Other { solid, whose: Whose::Held(spot), same }
            })
        })
    };
    let end = |k: usize, solid: &Solid, end: usize| {
        let ball = solid.ends()[end];
        // (of solids that share a ball the first has it: where it stands out of their sides)
        let shared = |j: usize, other: &Solid| {
            k < j
                && matches!(other.form, Form::Cone | Form::Bend(_))
                && other.ends().iter().any(|&other| same_ball(ball, other))
        };
        let mut others = others(k, &shared);
        if solid.bend.is_some() {
            others.extend(below(ball));
        }
        out_of(solid, end, &others)
    };
    // (a spot that holds one of several kinds may hold another)
    let on_it = kind.spots.iter().filter(|spot| spot.kinds.len() == 1).flat_map(|spot| {
        let held = &kinds[spot.kinds[0]];
        held.solids.iter().map(|solid| Other { solid, whose: Whose::Held(spot), same: false })
    });
    let on_it: Vec<Other> = on_it.collect();
    let solids = kind.solids.iter().enumerate();
    solids
        .map(|(k, solid)| match solid.form {
            Form::Block(half) => {
                Bare { ends: [0.0; 2], shows: shows(half, solid.from, &others(k, &|_, _| false), &on_it) }
            }
            _ => Bare { ends: [end(k, solid, 0), end(k, solid, 1)], shows: [[WHOLLY; 2]; 3] },
        })
        .collect()
}

impl Rules {
    /// Worked out for every kind, alone and at every spot that holds it
    pub(super) fn settle_ends(&mut self) {
        let own: Vec<Vec<Bare>> = (0..self.kinds.len()).map(|kind| bare(&self.kinds, kind, None)).collect();
        let held: Vec<Vec<Vec<Vec<Bare>>>> = self
            .kinds
            .iter()
            .map(|holder| {
                let at = |spot: &Spot| {
                    spot.kinds.iter().map(|&kind| bare(&self.kinds, kind, Some((holder, spot)))).collect()
                };
                holder.spots.iter().map(at).collect()
            })
            .collect();
        for ((kind, own), held) in self.kinds.iter_mut().zip(own).zip(held) {
            kind.bare = own;
            for (spot, held) in kind.spots.iter_mut().zip(held) {
                spot.bare = held;
            }
        }
    }

    /// What shows of a kind's solids, held at a spot of a kind (None: by nothing that's known)
    pub(super) fn bare(&self, kind: usize, held: Option<(usize, usize)>) -> &[Bare] {
        let spot = held.map(|(holder, spot)| &self.kinds[holder].spots[spot]);
        let there = spot.and_then(|spot| spot.bare.get(spot.kinds.iter().position(|&one| one == kind)?));
        there.unwrap_or(&self.kinds[kind].bare)
    }
}
