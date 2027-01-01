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
        match self.whose {
            Whose::Own => self.solid.away(x).0,
            Whose::Holder(spot) => self.solid.away(spot.out_floats(x)).0 / spot.scale,
            Whose::Held(spot) => self.solid.away(spot.inward_floats(x)).0 * spot.scale,
        }
    }
}

impl Solid {
    fn ends(&self) -> [(V3, f64); 2] {
        [(self.from, self.radii[0]), (self.to, self.radii[1])]
    }

    /// How far x is from its side alone, without the balls at its ends (under 0 in it)
    fn off_side(&self, x: V3) -> f64 {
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
    let Some((sine, _)) = solid.lean else { return f64::INFINITY };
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
    let [low, high] = if end == 0 { [-1.0, sine] } else { [sine, 1.0] };
    let one = across(solid.axis);
    let two = [0, 1, 2].map(|k| {
        let [i, j] = [(k + 1) % 3, (k + 2) % 3];
        solid.axis[i] * one[j] - solid.axis[j] * one[i]
    });
    let golden = PI * (3.0 - 5.0f64.sqrt());
    let stands = (0..POINTS).map(|k| {
        let up = low + (high - low) * (k as f64 + 0.5) / POINTS as f64;
        let (aside, (sin, cos)) = ((1.0 - up * up).max(0.0).sqrt(), (golden * k as f64).sin_cos());
        let way = add(times(solid.axis, up), add(times(one, aside * cos), times(two, aside * sin)));
        let x = add(center, times(way, radius));
        let away = |other: &&Other| if other.same { other.solid.off_side(x) } else { other.away(x) };
        about.iter().map(away).fold(f64::INFINITY, f64::min)
    });
    (stands.fold(f64::NEG_INFINITY, f64::max) + SPREAD * radius).clamp(0.0, 2.0 * radius)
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
fn bare(kinds: &[Kind], kind: &Kind, holder: Option<(&Kind, &Spot)>) -> Vec<Bare> {
    let others = |k: usize, same: &dyn Fn(usize, &Solid) -> bool| -> Vec<Other> {
        let own = kind.solids.iter().enumerate().filter(|(j, _)| *j != k);
        let own = own.map(|(j, solid)| Other { solid, whose: Whose::Own, same: same(j, solid) });
        let above = holder.iter().flat_map(|(kind, spot)| {
            kind.solids.iter().map(|solid| Other { solid, whose: Whose::Holder(spot), same: false })
        });
        own.chain(above).collect()
    };
    let end = |k: usize, solid: &Solid, end: usize| {
        let ball = solid.ends()[end];
        // (of solids that share a ball the first has it: where it stands out of their sides)
        let shared = |j: usize, other: &Solid| {
            k < j && other.form == Form::Cone && other.ends().iter().any(|&other| same_ball(ball, other))
        };
        out_of(solid, end, &others(k, &shared))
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
        let own: Vec<Vec<Bare>> = self.kinds.iter().map(|kind| bare(&self.kinds, kind, None)).collect();
        let held: Vec<Vec<Vec<Vec<Bare>>>> = self
            .kinds
            .iter()
            .map(|holder| {
                let at = |spot: &Spot| {
                    spot.kinds.iter().map(|&kind| bare(&self.kinds, &self.kinds[kind], Some((holder, spot)))).collect()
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
