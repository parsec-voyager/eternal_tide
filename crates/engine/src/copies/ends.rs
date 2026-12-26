//! How far a solid's ends stand out of what's about them ([`Rules::bare`]): most of a tree's are in its other solids, a
//! branch's foot in its trunk, a leaf's in the twig, and where two parts of a bent branch meet, each one's in the
//! other's. Nobody outside sees such an end, so a host needn't draw it. It's worked out once, as the rules are made: of
//! a kind's own solids, and at each spot of those of the piece that holds the copy too.

use super::rules::{Kind, Rules, Solid, Spot, across};
use super::{add, columns, dot, length, less, times, turned};
use crate::chart::V3;
use std::f64::consts::PI;

/// An end is looked at in so many points, as evenly as the golden angle has them, and each stands for all that's within
/// this share of its radius
const POINTS: usize = 256;
const SPREAD: f64 = 0.1;
/// Two balls are one if they differ by less than this share of their radius
const SAME: f64 = 1.0e-9;

/// How far a solid's two ends stand out, in its piece's units (0: they're wholly in others)
pub(super) type Bare = [f64; 2];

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

impl Spot {
    /// A solid of the holder's as the copy has it
    fn solid_inward(&self, solid: &Solid) -> Solid {
        Solid {
            from: self.inward_floats(solid.from),
            to: self.inward_floats(solid.to),
            radii: solid.radii.map(|radius| radius / self.scale),
            axis: turned(columns(&self.turn), solid.axis),
            length: solid.length / self.scale,
            ..solid.clone()
        }
    }
}

/// How far an end stands out of some solids, each with whether it has the same ball there and leaves it to this one
fn out_of<'a>(solid: &Solid, end: usize, others: impl Iterator<Item = (&'a Solid, bool)>) -> f64 {
    let Some((sine, _)) = solid.lean else { return f64::INFINITY };
    let (center, radius) = solid.ends()[end];
    let mut about: Vec<(&Solid, bool)> = Vec::new();
    for (other, same) in others {
        let away = other.away(center).0;
        if !same && away <= -(1.0 - SAME) * radius {
            return 0.0;
        }
        if away < radius {
            about.push((other, same));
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
        let away = |&(other, same): &(&Solid, bool)| if same { other.off_side(x) } else { other.away(x).0 };
        about.iter().map(away).fold(f64::INFINITY, f64::min)
    });
    (stands.fold(f64::NEG_INFINITY, f64::max) + SPREAD * radius).clamp(0.0, 2.0 * radius)
}

/// Whether two solids' ends are one ball
fn same_ball(a: (V3, f64), b: (V3, f64)) -> bool {
    length(less(a.0, b.0)) <= SAME * a.1 && (a.1 - b.1).abs() <= SAME * a.1
}

/// Each solid's ends in a kind, held being the solids of what holds it in its own units
fn bare(kind: &Kind, held: &[Solid]) -> Vec<Bare> {
    let one = |k: usize, solid: &Solid, end: usize| {
        let ball = solid.ends()[end];
        // (of solids that share a ball the first has it: where it stands out of their sides)
        let own = kind.solids.iter().enumerate().filter(|(j, _)| *j != k).map(|(j, other)| {
            let shared = !other.flat && other.ends().iter().any(|&other| same_ball(ball, other));
            (other, shared && k < j)
        });
        out_of(solid, end, own.chain(held.iter().map(|other| (other, false))))
    };
    kind.solids.iter().enumerate().map(|(k, solid)| [one(k, solid, 0), one(k, solid, 1)]).collect()
}

impl Rules {
    /// Worked out for every kind, alone and at every spot that holds it
    pub(super) fn settle_ends(&mut self) {
        let own: Vec<Vec<Bare>> = self.kinds.iter().map(|kind| bare(kind, &[])).collect();
        let held: Vec<Vec<Vec<Vec<Bare>>>> = self
            .kinds
            .iter()
            .map(|holder| {
                let at = |spot: &Spot| {
                    let solids: Vec<Solid> = holder.solids.iter().map(|solid| spot.solid_inward(solid)).collect();
                    spot.kinds.iter().map(|&kind| bare(&self.kinds[kind], &solids)).collect()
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

    /// How far the ends of a kind's solids stand out, held at a spot of a kind (None: by nothing that's known)
    pub(super) fn bare(&self, kind: usize, held: Option<(usize, usize)>) -> &[Bare] {
        let spot = held.map(|(holder, spot)| &self.kinds[holder].spots[spot]);
        let there = spot.and_then(|spot| spot.bare.get(spot.kinds.iter().position(|&one| one == kind)?));
        there.unwrap_or(&self.kinds[kind].bare)
    }
}
