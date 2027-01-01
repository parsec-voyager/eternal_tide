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

/// What of a solid shows from outside the others
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Bare {
    /// How far its two ends stand out, in its piece's units (0: they're wholly in others)
    pub ends: [f64; 2],
    /// Of a box, whether its side at the high end of each axis lies wholly in another solid, and the one at the low end
    pub hidden: [[bool; 2]; 3],
}

/// Another solid, as the piece has it whose solid is looked at: one of its own, or of what holds it, at a spot there;
/// and whether that has the same ball at an end and leaves it to the one that's looked at
struct Other<'a> {
    solid: &'a Solid,
    held_at: Option<&'a Spot>,
    same: bool,
}

impl Other<'_> {
    /// How far a point of the piece is from it (under 0 in it)
    fn away(&self, x: V3) -> f64 {
        match self.held_at {
            None => self.solid.away(x).0,
            Some(spot) => self.solid.away(spot.out_floats(x)).0 / spot.scale,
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

/// Which sides of a box lie wholly in one of some solids: its corners are in it, and it goes on beyond the side's middle
fn hidden(half: V3, middle: V3, others: &[Other]) -> [[bool; 2]; 3] {
    let hair = SAME * length(half);
    let within = |k: usize, way: f64| {
        let [i, j] = [(k + 1) % 3, (k + 2) % 3];
        let at = |a: f64, b: f64, out: f64| {
            let mut x = middle;
            (x[k], x[i], x[j]) = (x[k] + way * (half[k] + out), x[i] + a * half[i], x[j] + b * half[j]);
            x
        };
        let corners = [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]].map(|[a, b]| at(a, b, 0.0));
        let beyond = at(0.0, 0.0, 10.0 * hair);
        others.iter().any(|other| other.away(beyond) < 0.0 && corners.iter().all(|&x| other.away(x) <= hair))
    };
    [0, 1, 2].map(|k| [1.0, -1.0].map(|way| within(k, way)))
}

/// What shows of each solid of a kind, held at a spot of a holder if it's that
fn bare(kind: &Kind, holder: Option<(&Kind, &Spot)>) -> Vec<Bare> {
    let (above, held_at): (&[Solid], _) = holder.map_or((&[], None), |(kind, spot)| (&kind.solids, Some(spot)));
    let others = |k: usize, same: &dyn Fn(usize, &Solid) -> bool| -> Vec<Other> {
        let own = kind.solids.iter().enumerate().filter(|(j, _)| *j != k);
        let own = own.map(|(j, solid)| Other { solid, held_at: None, same: same(j, solid) });
        own.chain(above.iter().map(|solid| Other { solid, held_at, same: false })).collect()
    };
    let end = |k: usize, solid: &Solid, end: usize| {
        let ball = solid.ends()[end];
        // (of solids that share a ball the first has it: where it stands out of their sides)
        let shared = |j: usize, other: &Solid| {
            k < j && other.form == Form::Cone && other.ends().iter().any(|&other| same_ball(ball, other))
        };
        out_of(solid, end, &others(k, &shared))
    };
    let solids = kind.solids.iter().enumerate();
    solids
        .map(|(k, solid)| match solid.form {
            Form::Block(half) => {
                Bare { hidden: hidden(half, solid.from, &others(k, &|_, _| false)), ..Bare::default() }
            }
            _ => Bare { ends: [end(k, solid, 0), end(k, solid, 1)], ..Bare::default() },
        })
        .collect()
}

impl Rules {
    /// Worked out for every kind, alone and at every spot that holds it
    pub(super) fn settle_ends(&mut self) {
        let own: Vec<Vec<Bare>> = self.kinds.iter().map(|kind| bare(kind, None)).collect();
        let held: Vec<Vec<Vec<Vec<Bare>>>> = self
            .kinds
            .iter()
            .map(|holder| {
                let at = |spot: &Spot| {
                    spot.kinds.iter().map(|&kind| bare(&self.kinds[kind], Some((holder, spot)))).collect()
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
