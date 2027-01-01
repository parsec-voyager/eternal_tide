//! The point of a face nearest a point, in a level's steps (Smooth::nearest()): Newton's steps on the face's
//! expansion, held to its sides. Out of smooth.rs (the code review's split of 16 December 2026), moved as it was.

use super::*;
use crate::chart::cross;
use std::collections::VecDeque;

/// A face's sides in level-N steps from its point (I, J): each as (a point on it, its direction, the range of the
/// parameter along it), in the order walks number them (a quad's v = 0, u = 1, v = 1, u = 0; a triangle's v = 0,
/// u + v = 1, u = 0), and the box: lo_u, hi_u, lo_v, hi_v (a triangle's hi_u, hi_v its long side's room, N - I - J).
type Side = ([f64; 2], [f64; 2], f64, f64);

fn sides_in_steps(kind: Kind, i: &IBig, j: &IBig, n: &IBig) -> (Vec<Side>, [f64; 4]) {
    let (lo_u, lo_v) = (-int_float(i), -int_float(j));
    match kind {
        Kind::Quad => {
            let (hi_u, hi_v) = (int_float(&(n - i)), int_float(&(n - j)));
            (
                vec![
                    ([0.0, lo_v], [1.0, 0.0], lo_u, hi_u),
                    ([hi_u, 0.0], [0.0, 1.0], lo_v, hi_v),
                    ([0.0, hi_v], [1.0, 0.0], lo_u, hi_u),
                    ([lo_u, 0.0], [0.0, 1.0], lo_v, hi_v),
                ],
                [lo_u, hi_u, lo_v, hi_v],
            )
        }
        Kind::Triangle => {
            let room = int_float(&(n - i - j));
            (
                vec![
                    ([0.0, lo_v], [1.0, 0.0], lo_u, room - lo_v),
                    ([0.0, room], [1.0, -1.0], lo_u, room - lo_v),
                    ([lo_u, 0.0], [0.0, 1.0], lo_v, room - lo_u),
                ],
                [lo_u, room, lo_v, room],
            )
        }
    }
}

/// Offsets d (steps) onto the face. `along`: along a triangle's long side too. Without, as the add-on's Python
/// reference has it, each offset is held to the long side's room (N - I - J) by itself, and from a point on the side
/// there is no way along it (8.3 for 3 over the smooth Darb torus 12 units along one, from 2^40 cells down).
fn clip_steps(kind: Kind, d: [f64; 2], limits: [f64; 4], along: bool) -> [f64; 2] {
    let [lo_u, hi_u, lo_v, hi_v] = limits;
    let (most_u, most_v) = if kind == Kind::Triangle && along { (hi_u - lo_v, hi_v - lo_u) } else { (hi_u, hi_v) };
    let mut d = [d[0].max(lo_u).min(most_u), d[1].max(lo_v).min(most_v)];
    if kind == Kind::Triangle && d[0] + d[1] > hi_u {
        let over = d[0] + d[1] - hi_u;
        d = [(d[0] - over / 2.0).max(lo_u), (d[1] - over / 2.0).max(lo_v)];
        let over = d[0] + d[1] - hi_u;
        if over > 0.0 {
            d = if d[0] - lo_u > d[1] - lo_v { [d[0] - over, d[1]] } else { [d[0], d[1] - over] };
        }
    }
    d
}

/// How much of a step from offsets d (on the face) there is to the first side it goes out past, 1 where it stays
fn share_to_side(kind: Kind, d: [f64; 2], step: [f64; 2], limits: [f64; 4]) -> f64 {
    let [lo_u, hi_u, lo_v, hi_v] = limits;
    let low = [(d[0] - lo_u, -step[0]), (d[1] - lo_v, -step[1])];
    let high = match kind {
        Kind::Quad => [(hi_u - d[0], step[0]), (hi_v - d[1], step[1])],
        Kind::Triangle => [(hi_u - (d[0] + d[1]), step[0] + step[1]); 2],
    };
    let out = low.into_iter().chain(high).filter(|&(room, by)| by > room.max(0.0));
    out.fold(1.0, |share, (room, by)| share.min(room.max(0.0) / by))
}

/// Which sides offsets d (steps) is past, the furthest first. With a gradient (the step's derivatives of half the
/// distance squared to the target: the target nearer across a side if they point out), the sides d sits on with the
/// surface still nearer across them; without, by d alone (ju, jv: units a step). `slack`: how near a side is on it, in
/// steps: one along the parameters, and a triangle's long one.
fn past_sides_of(
    kind: Kind,
    d: [f64; 2],
    limits: [f64; 4],
    gradient: Option<[f64; 2]>,
    units: [f64; 2],
    [near, slack]: [f64; 2],
) -> Vec<usize> {
    let [lo_u, hi_u, lo_v, hi_v] = limits;
    let mut past: Vec<(usize, f64)> = Vec::new();
    match (kind, gradient) {
        (Kind::Quad, None) => {
            let values = [
                (lo_v - d[1]) * units[1],
                (d[0] - hi_u) * units[0],
                (d[1] - hi_v) * units[1],
                (lo_u - d[0]) * units[0],
            ];
            past.extend(values.iter().enumerate().filter(|(_, x)| **x > 0.0).map(|(s, x)| (s, *x)));
        }
        (Kind::Triangle, None) => {
            let values =
                [(lo_v - d[1]) * units[1], (d[0] + d[1] - hi_u) * units[0].min(units[1]), (lo_u - d[0]) * units[0]];
            past.extend(values.iter().enumerate().filter(|(_, x)| **x > 0.0).map(|(s, x)| (s, *x)));
        }
        (Kind::Quad, Some([gu, gv])) => {
            if d[1] <= lo_v + near && gv > 0.0 {
                past.push((0, gv));
            }
            if d[0] >= hi_u - near && gu < 0.0 {
                past.push((1, -gu));
            }
            if d[1] >= hi_v - near && gv < 0.0 {
                past.push((2, -gv));
            }
            if d[0] <= lo_u + near && gu > 0.0 {
                past.push((3, gu));
            }
        }
        (Kind::Triangle, Some([gu, gv])) => {
            if d[1] <= lo_v + near && gv > 0.0 {
                past.push((0, gv));
            }
            // (on the long side to within rounding: clipped onto it, d's two parts add up to its room or a last
            // bit less)
            // (slack: what d's own rounding is worth, where it comes of float parameters: steps)
            if d[0] + d[1] >= hi_u - (ON_LONG_SIDE * hi_u.abs().max(1.0)).max(slack) && gu + gv < 0.0 {
                past.push((1, -(gu + gv)));
            }
            if d[0] <= lo_u + near && gu > 0.0 {
                past.push((2, gu));
            }
        }
    }
    past.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    past.into_iter().map(|(s, _)| s).collect()
}

fn dot3(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Gauss-Newton's step: the t for which off + t_u by_u + t_v by_v is the least. By the way the one derivative leaves
/// the other's line, not by the determinant of their products: by an open edge's corner of one face the two are one way
/// but for 1e-8 of them 50 halvings down, whose square a determinant has no digits for, and what it had instead ended a
/// search 4.3 units over the surface for 0.7.
fn both_ways(by: [V3; 2], off: V3) -> [f64; 2] {
    let long = if dot3(by[0], by[0]) >= dot3(by[1], by[1]) { 0 } else { 1 };
    let k = patch::in_range(dot3(by[long], by[long])).sqrt();
    let [first, second, off] = [by[long], by[1 - long], off].map(|x| x.map(|x| k * x));
    let along = |x: V3| dot3(first, x) / dot3(first, first);
    let less = |x: V3, t: f64| [0, 1, 2].map(|i| x[i] - t * first[i]);
    // (twice: what the first leaves of the one along the other is a rounding of it)
    let once = less(second, along(second));
    let rest = less(once, along(once));
    let of_first = along(second) + along(once);
    let t = -dot3(rest, off) / dot3(rest, rest);
    let mut step = [t; 2];
    step[long] = -along(off) - t * of_first;
    step
}

/// By a corner of a face whose two sides there are one line, the way into the face that goes as far along the one as back
/// along the other, a cell's steps, and where it goes from (steps from the corner): where the line is nearest the target,
/// `off` the corner. None where they aren't one line, or go the same way. (by: the surface's derivatives at the corner)
fn between_edges(kind: Kind, corner: (f64, f64), by: [V3; 2], off: V3) -> Option<([f64; 2], [f64; 2])> {
    let sides = match (kind, corner) {
        (Kind::Triangle, (1.0, 0.0)) => [[-1.0, 0.0], [-1.0, 1.0]],
        (Kind::Triangle, (0.0, 1.0)) => [[0.0, -1.0], [1.0, -1.0]],
        _ => [[1.0 - 2.0 * corner.0, 0.0], [0.0, 1.0 - 2.0 * corner.1]],
    };
    let k = patch::in_range(dot3(by[0], by[0]).max(dot3(by[1], by[1]))).sqrt();
    let [first, second] = sides.map(|way: [f64; 2]| [0, 1, 2].map(|x| k * (way[0] * by[0][x] + way[1] * by[1][x])));
    let (a, b, c) = (dot3(first, first), dot3(first, second), dot3(second, second));
    if !(b < 0.0 && a * c - b * b <= LINED * a * c) {
        return None;
    }
    // (steps along the second side for each along the first)
    let share = (a / c).sqrt();
    let along = k * dot3(first, off) / a;
    let from = if along > 0.0 { sides[0].map(|x| x * along) } else { sides[1].map(|x| x * -along * share) };
    let way = [0, 1].map(|x| (sides[0][x] + share * sides[1][x]) / share.max(1.0));
    Some((way, from))
}

/// A step from offsets d (steps, on the face) that brings the surface nearer the target and doesn't leave the face:
/// Gauss-Newton's, or where that would cross a side d is on, the best of those along the parameters and along a
/// triangle's long side. None where there's none: d is the nearest there is about it. (by_u, by_v: the surface's
/// derivatives at d, by a step or a stride of them, as the step told is; off: its place there from the target.) With
/// `one_way`, never Gauss-Newton's: the best of those, and of the way the surface goes furthest by a step. (By an uneven
/// corner of an open edge steps one way may be nothing beside those another, 1e-13 of them: Gauss-Newton's goes 1e13 the
/// first way for want of a hair, and halved till it isn't too far it's nothing the second.)
fn step_nearer(
    kind: Kind,
    d: [f64; 2],
    limits: [f64; 4],
    [by_u, by_v]: [V3; 2],
    off: V3,
    one_way: bool,
) -> Option<[f64; 2]> {
    let [lo_u, hi_u, lo_v, hi_v] = limits;
    let stays = |w: [f64; 2]| {
        let low = (d[0] > lo_u || w[0] >= 0.0) && (d[1] > lo_v || w[1] >= 0.0);
        let high = match kind {
            Kind::Quad => (d[0] < hi_u || w[0] <= 0.0) && (d[1] < hi_v || w[1] <= 0.0),
            Kind::Triangle => {
                // (past 1,024 halvings a far long side is past a float's range)
                hi_u == f64::INFINITY
                    || d[0] + d[1] < hi_u - ON_LONG_SIDE * hi_u.abs().max(d[0].abs()).max(d[1].abs()).max(1.0)
                    || w[0] + w[1] <= 0.0
            }
        };
        low && high && w[0].is_finite() && w[1].is_finite()
    };
    let (guu, guv, gvv) = (dot3(by_u, by_u), dot3(by_u, by_v), dot3(by_v, by_v));
    let (gu, gv) = (dot3(by_u, off), dot3(by_v, off));
    let least = 1e-12 * dot3(off, off);
    let k = patch::in_range(guu.max(gvv));
    let (a, b, c) = (k * guu, k * guv, k * gvv);
    let whole = both_ways([by_u, by_v], off);
    if !one_way && stays(whole) {
        return (-(whole[0] * gu + whole[1] * gv) > least).then_some(whole);
    }
    // (the metric's own way: half the angle whose tangent is 2 b / (a - c))
    let furthest = (0.5 * (2.0 * b).atan2(a - c)).sin_cos();
    let along = [[1.0, 0.0], [0.0, 1.0], [1.0, -1.0], [furthest.1, furthest.0]];
    let along = along.into_iter().enumerate().filter(|(way, _)| match way {
        2 => kind == Kind::Triangle,
        3 => one_way,
        _ => true,
    });
    let mut best = None;
    let mut most = least;
    for (_, w) in along {
        let slope = w[0] * gu + w[1] * gv;
        let t = -slope / (w[0] * w[0] * guu + 2.0 * w[0] * w[1] * guv + w[1] * w[1] * gvv);
        let w = [t * w[0], t * w[1]];
        if stays(w) && -t * slope > most {
            (best, most) = (Some(w), -t * slope);
        }
    }
    best
}

impl Expansion {
    /// [`step_nearer`] on this patch, d steps from the base: the step in the level's
    fn step_nearer(
        &self,
        kind: Kind,
        order: usize,
        d: [f64; 2],
        limits: [f64; 4],
        r: V3,
        one_way: bool,
    ) -> Result<Option<[f64; 2]>, Stop> {
        let x = self.point(order, d)?;
        let by = [self.derivative(order, d, 1, 0)?, self.derivative(order, d, 0, 1)?];
        let step = step_nearer(kind, d, limits, by, [0, 1, 2].map(|k| x[k] - r[k]), one_way);
        // (found in the patch's own strides, as the derivatives are)
        Ok(step.map(|step| step.map(|x| self.stride * x)))
    }
}

/// By an extraordinary vertex, a search from the vertex goes on to a finer level while a cell there is more than this
/// share of the target's distance from the vertex (Smooth::halvings_beside_vertex())
const VERTEX_CELL: f64 = 1e-3;
/// ... to one a multiple of so many halvings down (a camera that moves a little, or a world a loop further down, asks
/// the same level again: each level's base and expansions are exact arithmetic once)
const VERTEX_HALVINGS: usize = 16;
/// ... and so many halvings at most at a time
const MOST_HALVINGS: usize = 960;
/// A patch further off a deep search's base than this many times its own size is expanded about its own middle
/// (Smooth::steps_expansion())
const PATCH_OFF: f64 = 8.0;
/// By a border, the piece standing in for a point's own is half a step in from it, or this share of the point's distance
/// from the base (Smooth::steps_expansion()): what the surface leaves the piece's patch by goes as its square, so by some
/// 1e-7 of that distance. (Always half a step, a walk by a corner of an open edge went down some 30 levels anew for each
/// point along it)
const BORDER_SHARE: f64 = 1.0 / 4096.0;

/// How many steps in from a point d steps from the base the piece is that stands in for its own (BORDER_SHARE)
fn stand_in(d: [f64; 2]) -> f64 {
    0.5f64.max(BORDER_SHARE * d[0].abs().max(d[1].abs()))
}

/// Once a float walk (Smooth::nearest()) has gone on for so many rounds, half of each step and twice it are tried too
const SLOW_ROUNDS: usize = 5;

/// By a corner on a border, a search's floats look so many levels further down for each level the point is nearer the
/// corner (Smooth::depth_by()): where cells there grow as the power p of how far the corner is, how much they bend goes
/// as the power p - 2 of it, and what a piece k levels down is off by as 2^-2k of that: 1 - p / 2 of a level, p from
/// 1/2
const CORNER_SHARE: f64 = 0.75;

/// How many patches' expansions a deep search's base keeps, the newest (Base::patches): a search takes some tens
const PATCHES_KEPT: usize = 256;
/// By a corner, a deep search's step cut under this share of itself is a poor one (Smooth::nearest())
const SMALL_SHARE: f64 = 1.0 / 16.0;
/// ... as is by an open edge's corner one that brings the surface no nearer the target than by this share of the way: of
/// two ways that are one line but for a hair the leaf's own search went the wrong one, some thousand cells of 2.5e12, for
/// 4e-11 of the way a pass, all 12 of them
const HARDLY: f64 = 1e-6;
/// ... and a step along a valley is brought back into it by so many at most
const BACK_STEPS: usize = 3;
/// A point of the surface has the target straight over it, for a search by a face's corner to end there, if the way to
/// the target goes along the surface by less than this share of itself (its height then right to one part in 2 million)
const STRAIGHT_OVER: f64 = 1e-3;
/// A face's two ways at a point are one line where the square of the sine between them is no more than this (some 6
/// degrees)
const LINED: f64 = 1e-2;
/// A target no further to the side of a point's normal than this share of its distance is straight over it (its
/// distance is then the surface's to 5e-5 of itself)
const STRAIGHT: f64 = 1e-2;

/// The walk's steps down a face's tree, on a level of n cells across: 2^low of the level's (Smooth::walked())
fn low_of(n: &IBig) -> usize {
    n.bit_len().saturating_sub(WALK_BITS)
}

/// A deep search's base in a node's own parameters, and a step of its walk: a point d steps from the base is at
/// (a + b d / 2^low) / N there (Smooth::steps_expansion())
struct Inside {
    a: [IBig; 2],
    b: IBig,
}

impl Inside {
    fn of(place: &ExactPlace, (i, j, n): (&IBig, &IBig, &IBig), low: usize) -> Inside {
        let turned = |x: IBig| if place.sign < 0 { -x } else { x };
        Inside {
            a: [(i, &place.u0), (j, &place.v0)].map(|(at, from)| turned((at << place.levels) - from * n)),
            b: turned(IBig::ONE << (place.levels + low)),
        }
    }

    /// In a child of the node (Kind::children())
    fn down(self, ((ou, ov), turn): ((f64, f64), f64), n: &IBig) -> Inside {
        let turned = |x: IBig| if turn < 0.0 { -x } else { x };
        let [a_s, a_t] = self.a;
        let along = |a: IBig, o: f64| turned(if o == 0.0 { a << 1 } else { (a << 1) - n });
        Inside { a: [along(a_s, ou), along(a_t, ov)], b: turned(self.b << 1) }
    }

    /// The node as one its points go on down from
    fn split(&self, kind: Kind, n: &IBig) -> Passed {
        let Inside { a, b } = self;
        let positive = *b > IBig::ZERO;
        // (the middle's offset in steps: (1/2 - A) / B = (N - 2 a) / 2b; + 0.0, a zero's sign as a fraction's)
        let twice_b = b << 1;
        let middle = [&a[0], &a[1]].map(|a| quotient(&(n - (a << 1)), &twice_b) + 0.0);
        let half = if kind == Kind::Triangle { quotient(n, &if positive { twice_b } else { -twice_b }) } else { 0.0 };
        Passed { sign: if positive { 1.0 } else { -1.0 }, half, way: Way::On { middle }, children: [0; 4] }
    }
}

impl Passed {
    /// Which child the point d of the walk's steps from the base is in; None where the walk ends
    fn toward(&self, kind: Kind, d: [f64; 2]) -> Option<usize> {
        let Way::On { middle: [ms, mt] } = &self.way else { return None };
        let (ds, dt) = (self.sign * (d[0] - ms), self.sign * (d[1] - mt));
        Some(match kind {
            Kind::Quad => match (ds >= 0.0, dt >= 0.0) {
                (true, true) => 2,
                (true, false) => 1,
                (false, true) => 3,
                (false, false) => 0,
            },
            Kind::Triangle => {
                if ds >= 0.0 {
                    1
                } else if dt >= 0.0 {
                    2
                } else if ds + dt < -self.half {
                    0
                } else {
                    3
                }
            }
        })
    }
}

impl Smooth {
    fn newton_error(error: patch::BadShape) -> Stop {
        Stop::Bad(error.0)
    }

    /// The leaf an irregular face's lattice point (U, V) is in; right at an extraordinary vertex, the one half a
    /// step h in toward the face's middle (its patch stands in for the vertex's expansion, which there isn't). None by
    /// a border ([`Smooth::stands_in`]).
    fn leaf_near(&self, face: usize, u: &RBig, v: &RBig, h: &RBig) -> Result<Option<ExactLeaf>, Stop> {
        if let (Some(leaf), _) = self.exact_at(face, u, v)? {
            return Ok(Some(leaf));
        }
        let (mu, mv) = self.kinds[face].middle();
        let inward = |x: &RBig, m: f64| -> Result<RBig, Stop> {
            Ok(if *x < of_float(m)? { x + h / whole(2) } else { x - h / whole(2) })
        };
        Ok(self.exact_at(face, &inward(u, mu)?, &inward(v, mv)?)?.0)
    }

    /// Whether, by a border and by a corner, the piece just in from each point stands in for the one it hasn't
    /// ([`Smooth::steps_expansion`]): on a chart with pieces no split makes regular, as every map flown has it (without
    /// vertex_fix the search is the add-on's old one, to the letter, which had no answer there)
    fn stands_in(&self) -> bool {
        self.rough && self.vertex_fix
    }

    /// How many steps the point d steps from the base (I, J) is from the nearest of its face's sides between a quad and a
    /// triangle, and its open ones too if asked; infinite with none
    fn off_border(&self, face: usize, (i, j, n): (&IBig, &IBig, &IBig), d: [f64; 2], open: bool) -> f64 {
        let kind = self.kinds[face];
        let off = match kind {
            Kind::Quad => {
                [int_float(j) + d[1], int_float(&(n - i)) - d[0], int_float(&(n - j)) - d[1], int_float(i) + d[0]]
            }
            Kind::Triangle => {
                [int_float(j) + d[1], int_float(&(n - i - j)) - d[0] - d[1], int_float(i) + d[0], f64::INFINITY]
            }
        };
        let border = |beyond: i64| if beyond < 0 { open } else { self.kinds[beyond as usize] != kind };
        let sides = self.sides.beyond[face].iter().take(kind.corners().len());
        sides.zip(off).filter(|(beyond, _)| border(**beyond)).fold(f64::INFINITY, |least, (_, off)| least.min(off))
    }

    /// How far in the piece is to be that stands in by a border for the point d steps from the base (I, J), if the point
    /// is so near one that it has none of its own (by a side between a quad and a triangle)
    fn by_border(&self, face: usize, base: (&IBig, &IBig, &IBig), d: [f64; 2]) -> Option<f64> {
        let least = stand_in(d);
        (self.stands_in() && self.off_border(face, base, d, false) < 0.5 * least).then_some(least)
    }

    /// The point d steps from the base (I, J), moved `by` steps toward its face's middle: off whichever of the face's
    /// sides it's on by half that at least. (Toward the middle, not as far in both parameters: from a triangle's corner
    /// at u = 1 that goes along its long side.)
    fn inward(&self, face: usize, (i, j, n): (&IBig, &IBig, &IBig), d: [f64; 2], by: f64) -> [f64; 2] {
        let (mu, mv) = self.kinds[face].middle();
        let inverse = quotient(&IBig::ONE, n);
        let way = [mu - (quotient(i, n) + d[0] * inverse), mv - (quotient(j, n) + d[1] * inverse)];
        let by = by / way[0].abs().max(way[1].abs()).max(f64::MIN_POSITIVE);
        [d[0] + by * way[0], d[1] + by * way[1]]
    }

    /// Down an irregular face's tree to where the point d steps from the base (I, J) comes to its end
    /// ([`Smooth::node_at`]): that node's number among the search's, its path, and the base inside it if this walk was
    /// the first to come to it
    fn walked(
        &self,
        face: usize,
        (i, j, n): (&IBig, &IBig, &IBig),
        d: [f64; 2],
        known: &mut Expansions,
    ) -> Result<(usize, Vec<u8>, Option<Inside>), Stop> {
        let kind = self.kinds[face];
        // Down the tree toward the point d steps out, while the nodes are bigger than a quarter step: a node's own
        // parameters of it are A + B d, kept as whole numbers over N (A = (a_s, a_t) / N, B = b / N): each level
        // a shift and a subtraction, and the two middles' offsets in steps two divisions to the nearest float, where
        // fractions took a gcd at each of their operations (with vertex_fix a search by an extraordinary vertex
        // walks down here some hundreds of times, through as many levels as the level's bits: 400 levels deep a
        // walk down took some milliseconds). The same floats as the fractions' to the bit: a quotient is the exact
        // one's nearest float however it's written. And each node the once: none of that depends on d but which child
        // a node's point is in, told from its floats, and a search's points part from one another a few nodes from the
        // end of their walks (straight over a vertex of five faces of the smooth monkey, 700 levels deep, walking each
        // down from the top was most of a frame of 150 ms, 24 December 2026)
        // (Past 2^WALK_BITS cells across a face the walk's steps are 2^low of the level's, b with them: in the level's
        // the biggest nodes' middles are past a float's range, and which child a point is in was told from infinities:
        // 1 place in 3 inside the smooth Darb torus's faces had no point below past 1,015 halvings, 23 December 2026)
        let low = low_of(n);
        let share = ldexp(1.0, -(low as i64));
        let four_n = (IBig::from(4) * n) << low;
        let mut path = Vec::new();
        // (the base in the node the walk is at, while the walk is the first through it)
        let mut base = None;
        if known.nodes.is_empty() {
            let root = Inside::of(&ExactPlace::root(), (i, j, n), low);
            known.nodes.push(self.node_at(face, &path, &root, n, &four_n)?);
            base = Some(root);
        }
        let mut at = 0;
        loop {
            let node = &known.nodes[at];
            let Some(c) = node.toward(kind, d.map(|d| d * share)) else { return Ok((at, path, base)) };
            path.push(c as u8);
            at = match node.children[c] {
                0 => {
                    let inside = match base.take() {
                        Some(above) => Inside::down(above, kind.children()[c], n),
                        None => Inside::of(&ExactPlace::at(kind, &path), (i, j, n), low),
                    };
                    let child = self.node_at(face, &path, &inside, n, &four_n)?;
                    base = Some(inside);
                    let next = known.nodes.len();
                    known.nodes[at].children[c] = next;
                    known.nodes.push(child);
                    next
                }
                child => child,
            };
        }
    }

    /// An irregular face's expansion in steps of h about its lattice point (U, V) (its exact point s0), from the patch
    /// the point d steps further is in, about the base or, for a patch far off it, about its own middle. The expansion
    /// depends on the patch alone, not on where in it d is: worked out only for a patch not in known (by its path in
    /// the tree; None, the one by an extraordinary vertex), and added to it. A deep point below on an irregular face
    /// took 130 us, most of it the base's exact point and the same expansion again every Newton round. The lattice
    /// point is also given as whole numbers (I, J, N): U = I / N, V = J / N, h = 1 / N.
    ///
    /// By a side between a quad and a triangle no piece is ever regular: the piece just in from the point stands in for
    /// it there, each point's own ([`Smooth::inward`], [`BORDER_SHARE`]): on a level of 2^32 cells and more the surface
    /// leaves its patch by less than anything drawn there.
    /// (Till 25 December 2026 the search had no answer there, nor by a corner of such a chart whose half step in lies on
    /// a side: a dive onto one stopped the map at 32 halvings, and a flight over such a line below that.)
    #[allow(clippy::too_many_arguments)]
    fn steps_expansion(
        &self,
        face: usize,
        (u, v, h): (&RBig, &RBig, &RBig),
        (i, j, n): (&IBig, &IBig, &IBig),
        s0: &[RBig; 3],
        d: [f64; 2],
        known: &mut Expansions,
    ) -> Result<Expansion, Stop> {
        let kind = self.kinds[face];
        let to = match self.by_border(face, (i, j, n), d) {
            Some(least) => self.inward(face, (i, j, n), d, least),
            None => d,
        };
        let (asked, mut path, mut base) = self.walked(face, (i, j, n), to, known)?;
        let mut at = asked;
        if self.stands_in() && matches!(known.nodes[at].way, Way::End { leaf: None, patch: None }) {
            let to = self.inward(face, (i, j, n), d, stand_in(d));
            (at, path, base) = self.walked(face, (i, j, n), to, known)?;
        }
        let Way::End { leaf, patch } = &known.nodes[at].way else { return bad("a walk that didn't end") };
        let (leaf, found) = (leaf.clone(), *patch);
        let key = leaf.as_ref().map(|_| path.clone());
        let found = found.or_else(|| known.patches.iter().position(|(path, _)| *path == key));
        let ended = |known: &mut Expansions, patch: usize| {
            for at in [asked, at] {
                if let Way::End { patch: found, .. } = &mut known.nodes[at].way {
                    *found = Some(patch);
                }
            }
            known.patches[patch].1.clone()
        };
        if let Some(patch) = found {
            return Ok(ended(known, patch));
        }
        let low = low_of(n);
        let leaf = match leaf {
            // (the leaf's place in its face, exactly: only for a patch not worked out yet)
            Some(patch) => Some(ExactPlace::at(kind, &path).leaf(patch)),
            None if self.stands_in() => None,
            None => self.leaf_near(face, u, v, h)?,
        };
        let Some(leaf) = leaf else { return bad(format!("face {face}: no regular piece by a point of it")) };
        // (A patch many times its own size off the base is expanded about its own middle: from the base its terms are
        // that many times that to their powers, and what's left of a float's digits after them was nothing. By a
        // vertex of four faces 2^102 cells across, from a base 5e9 cells from it, the patches a few hundred cells from
        // the vertex came out nearer the camera than the surface under it: 1.6 for 5.1, in a dive, 22 December 2026)
        let about = if self.vertex_fix && key.is_some() {
            let Inside { a, b } = base.unwrap_or_else(|| Inside::of(&ExactPlace::at(kind, &path), (i, j, n), low));
            let b = b >> low;
            let twice_b = &b << 1;
            let middle = [&a[0], &a[1]].map(|a| quotient(&(n - (a << 1)), &twice_b));
            let size = quotient(n, &b).abs();
            let off = middle[0].abs().max(middle[1].abs());
            if off.is_finite() && off > PATCH_OFF * size { middle } else { [0.0, 0.0] }
        } else {
            [0.0, 0.0]
        };
        let strides = self.vertex_fix && key.is_some();
        let (e, c, stride) = leaf.expansion(self.order, u, v, h, s0, about, strides)?;
        known.patches.push((key, Expansion { e, c, about, stride }));
        Ok(ended(known, known.patches.len() - 1))
    }

    /// The node of an irregular face's tree a path leads to, as a search's points come through it, its base inside it:
    /// whether they go on down from it, and by what. They end at a leaf, and at a node under h / 4 with a child that
    /// isn't regular: there the point is taken as by an extraordinary vertex, whichever child it's in.
    fn node_at(&self, face: usize, path: &[u8], inside: &Inside, n: &IBig, four_n: &IBig) -> Result<Passed, Stop> {
        let b = &inside.b;
        let positive = *b > IBig::ZERO;
        let sign = if positive { 1.0 } else { -1.0 };
        let ended = |leaf| Passed { sign, half: 0.0, way: Way::End { leaf, patch: None }, children: [0; 4] };
        if let Some(leaf) = self.exact_leaf(face, path)? {
            return Ok(ended(Some(leaf)));
        }
        let size = if positive { b.clone() } else { -b.clone() };
        if size > *four_n {
            let mut all = true;
            for c in 0..4u8 {
                let down: Vec<u8> = path.iter().copied().chain([c]).collect();
                all &= self.exact_leaf(face, &down)?.is_some();
            }
            if !all {
                return Ok(ended(None));
            }
        }
        Ok(inside.split(self.kinds[face], n))
    }

    /// How many halvings finer a level the point nearest a target `away` units from an extraordinary vertex, the base
    /// (a corner of the face), is to be searched on, and whether the target is nearer the vertex than a cell; None if
    /// this level will do: a cell by the vertex is small beside the target's distance, or the base isn't such a vertex.
    ///
    /// By a vertex of many faces a cell is a great many units deep down (its size goes as a power of the cells across
    /// a face, the vertex's own: by the smooth Darb torus's vertex of thirteen 4e3 units at 2^33 cells, 4e13 at 2^159),
    /// and inside the first one the search has neither a rung nor the surface's own leaves, only the stand-in: a camera
    /// anywhere over the cell got the vertex for its foot (8.4 for 3 a mere 10 units beside it at 2^59 cells). A level
    /// finer has the same points and smaller cells, so the search as it is does there.
    fn halvings_beside_vertex(
        &self,
        face: usize,
        (u, v, h): (&RBig, &RBig, &RBig),
        (i, j, n): (&IBig, &IBig, &IBig),
        s0: &[RBig; 3],
        away: f64,
        known: &mut Expansions,
    ) -> Result<Option<(usize, bool)>, Stop> {
        let order = self.order;
        let length = |[x, y, z]: V3| x.hypot(y).hypot(z);
        // (the stand-in's Jacobian, half a step in: the cell's size, worked out for the search anyway; a base with a
        // leaf of its own isn't an extraordinary vertex)
        let e = self.steps_expansion(face, (u, v, h), (i, j, n), s0, [0.0, 0.0], known)?.e;
        if self.off_border(face, (i, j, n), [0.0, 0.0], false) > 0.0 {
            let (end, ..) = self.walked(face, (i, j, n), [0.0, 0.0], known)?;
            if !matches!(known.nodes[end].way, Way::End { leaf: None, .. }) {
                return Ok(None);
            }
        }
        let cell = length([e[order * 3], e[order * 3 + 1], e[order * 3 + 2]]) + length([e[3], e[4], e[5]]);
        if !(away > 0.0 && cell.is_finite() && cell > VERTEX_CELL * away) {
            return Ok(None);
        }
        // The power: how much further from the vertex the point two steps in is than the one a step in
        let inward = |x: &IBig| if *x == IBig::ZERO { 1.0 } else { -1.0 };
        let mut far = |steps: f64| -> Result<f64, Stop> {
            let d = [steps * inward(i), steps * inward(j)];
            Ok(length(self.steps_expansion(face, (u, v, h), (i, j, n), s0, d, known)?.point(order, d)?))
        };
        let power = (far(2.0)? / far(1.0)?).log2().clamp(0.5, 1.0);
        if power.is_nan() {
            return Ok(None);
        }
        // (by their logarithms: the share itself may be past a float's range)
        let halvings = (cell.log2() - VERTEX_CELL.log2() - away.log2()) / power;
        // (down to a level that's a multiple of them from the top, whichever this one is: a dive's next loops ask the
        // same one, and find its base and expansions made)
        let down = n.trailing_zeros().unwrap_or(0);
        let halvings = (down + halvings.ceil().max(1.0) as usize).next_multiple_of(VERTEX_HALVINGS) - down;
        // (a float's range: what's left goes the next time round)
        let halvings = halvings.min(MOST_HALVINGS);
        Ok(Some((halvings, away < cell)))
    }

    /// The ways along the face's open sides (no face beyond) a point is on, those a step from it goes out past or `all`
    fn open_sides(&self, face: usize, (u, v): (f64, f64), (du, dv): (f64, f64), all: bool) -> Vec<(f64, f64)> {
        if !self.border {
            return Vec::new();
        }
        // (how far in from each side the point is, how far out past it the step goes, and the way along it)
        let sides = match self.kinds[face] {
            Kind::Quad => {
                vec![(v, -dv, (1.0, 0.0)), (1.0 - u, du, (0.0, 1.0)), (1.0 - v, dv, (1.0, 0.0)), (u, -du, (0.0, 1.0))]
            }
            Kind::Triangle => vec![(v, -dv, (1.0, 0.0)), (1.0 - u - v, du + dv, (-1.0, 1.0)), (u, -du, (0.0, 1.0))],
        };
        let open = self.sides.beyond[face].iter().map(|&beyond| beyond < 0);
        let on = |(off, out): (f64, f64)| off <= 1e-15 && (all || out > 0.0);
        let held = sides.into_iter().zip(open).filter(|&((off, out, _), open)| open && on((off, out)));
        held.map(|((_, _, way), _)| way).collect()
    }

    /// How many levels down a search's floats look for a regular piece by a point: so many (depth) by a border, and
    /// more where the point is nearest, of its face's corners, an extraordinary one. By one no border comes to the
    /// pieces about it are regular ones as they are on a chart without borders, and as deep as BELOW_DEPTH a walk ends
    /// on one. (As deep as by a border only, 24 splits, what stands in for the surface at a walk's end was many cells
    /// wide 25 to 32 levels down: one open edge anywhere on a map, and the point below by every such corner of it was
    /// up to 3% of the height off the surface, and told cells away from where it is; found by crates/surface's random
    /// dives, 25 December 2026.)
    ///
    /// By a corner on a border a level further down for each the point is nearer it, or most of one: toward some of
    /// them cells grow without end, and bend with them. (With quads and triangles round the corner of a house's roof
    /// the height was 1 part in 600 out 25 levels down, a few cells from it.)
    fn depth_by(&self, face: usize, u: f64, v: f64, depth: usize) -> usize {
        let most = if self.rough { depth } else { FLOAT_DEPTH };
        let Some(off) = self.off_corners.as_ref().filter(|_| self.vertex_fix) else { return most };
        let away = |c: &(f64, f64)| (u - c.0).abs() + (v - c.1).abs();
        let corners = self.kinds[face].corners().iter().map(away).enumerate();
        let Some((c, away)) = corners.min_by(|a, b| a.1.total_cmp(&b.1)) else { return most };
        if off.shrink[face][c] > 0.0 {
            BELOW_DEPTH
        } else if self.rough {
            BELOW_DEPTH.min(depth + (CORNER_SHARE * -away.max(1e-300).log2()).max(0.0) as usize)
        } else {
            most
        }
    }

    /// A point's place and Jacobian in its face (not past its sides), as a walk's Newton steps want them.
    fn point_frame(&self, face: usize, u: f64, v: f64, depth: usize) -> Result<(V3, V3, V3), Stop> {
        let mut found = [[0.0; 3]; 3];
        let depth = self.depth_by(face, u, v, depth);
        self.at(face, u, v, &[(0, 0), (1, 0), (0, 1)], depth, &mut found)?;
        Ok((found[0], found[1], found[2]))
    }

    /// Newton's step in the parameters toward the point of the face nearest where e is from (its point at (s, t), of
    /// slopes ju and jv, less that): None where the distance has no least there
    fn newton_step(
        &self,
        face: usize,
        (s, t): (f64, f64),
        depth: usize,
        (ju, jv): (V3, V3),
        e: V3,
    ) -> Result<Option<(f64, f64)>, Stop> {
        let mut bends = [[0.0; 3]; 3];
        self.at(face, s, t, &[(2, 0), (1, 1), (0, 2)], self.depth_by(face, s, t, depth), &mut bends)?;
        let (h11, h12) = (dot3(ju, ju) + dot3(bends[0], e), dot3(ju, jv) + dot3(bends[1], e));
        let (h22, c1, c2) = (dot3(jv, jv) + dot3(bends[2], e), dot3(ju, e), dot3(jv, e));
        let det = h11 * h22 - h12 * h12;
        if !(h11 > 0.0 && det > 1e-12 * h11 * h22) {
            return Ok(None);
        }
        let step = (-(h22 * c1 - h12 * c2) / det, -(h11 * c2 - h12 * c1) / det);
        Ok((step.0.is_finite() && step.1.is_finite()).then_some(step))
    }

    /// Face f's point nearest r (units from its point (I, J) of a level of N cells across): Newton's steps on the
    /// patch's expansion there, then, if that's past the face's sides, the best point along the sides it's past. An
    /// irregular face's patch is piecewise: from the surface itself in the face's parameters where the level's steps
    /// are big enough for floats to tell apart (N < 2^40), else on the leaf the point is in, in steps.
    pub fn nearest(&self, face: usize, i: &IBig, j: &IBig, n: &IBig, r: V3) -> Result<Nearest, Stop> {
        if face >= self.len() || *n <= IBig::ZERO {
            return bad("a face the chart hasn't, or a level of no cells");
        }
        let (kind, order) = (self.kinds[face], self.order);
        let (u, v, h) = (
            RBig::from(i.clone()) / RBig::from(n.clone()),
            RBig::from(j.clone()) / RBig::from(n.clone()),
            RBig::ONE / RBig::from(n.clone()),
        );
        let (sides, limits) = sides_in_steps(kind, i, j, n);
        if self.regular[face] {
            let size = order * order * 3;
            let mut e = shifted(&self.patches[face * size..(face + 1) * size], order, to_float(&u), to_float(&v));
            let inverse = to_float(&h);
            for a in 0..order {
                for b in 0..order {
                    let k = if a + b > 0 { inverse.powf((a + b) as f64 - 1.0) } else { 0.0 };
                    for x in 0..3 {
                        e[(a * order + b) * 3 + x] *= k;
                    }
                }
            }
            let free = patch::newton(&e, order, r, [0.0, 0.0]).map_err(Self::newton_error)?;
            let mut d = free;
            let length = |x: V3| dot3(x, x).sqrt();
            let units = [length([e[order * 3], e[order * 3 + 1], e[order * 3 + 2]]), length([e[3], e[4], e[5]])];
            let past = past_sides_of(kind, d, limits, None, units, [0.0; 2]);
            if !past.is_empty() {
                let mut best: Option<([f64; 2], f64)> = None;
                for (origin, direction, low, high) in &sides {
                    // (past 1,023 halvings a side by the point can be so long that its other end is past a float's range:
                    // endless, for one so near)
                    if !(origin[0].is_finite() && origin[1].is_finite()) {
                        continue;
                    }
                    // (from under the free point on the side's line, and from under the base: a side of a long face that
                    // bends may come near twice, and the free point, past it, says nothing of which is nearer. From
                    // that alone the height was up to 3% too far, though the search began in the right one. 31 December
                    // 2026)
                    let starts = [free, [0.0; 2]];
                    for from in &starts[..if self.vertex_fix { 2 } else { 1 }] {
                        let along = ((from[0] - origin[0]) * direction[0] + (from[1] - origin[1]) * direction[1])
                            / (direction[0] * direction[0] + direction[1] * direction[1]);
                        let along = along.max(*low).min(*high);
                        let t = patch::side_newton(&e, order, r, *origin, *direction, *low, *high, along)
                            .map_err(Self::newton_error)?;
                        let candidate = [origin[0] + t * direction[0], origin[1] + t * direction[1]];
                        let at = patch::evaluate(&e, order, candidate, 0, 0).map_err(Self::newton_error)?;
                        let square = (at[0] - r[0]).powi(2) + (at[1] - r[1]).powi(2) + (at[2] - r[2]).powi(2);
                        if square.is_finite() && best.is_none_or(|(_, least)| square < least) {
                            best = Some((candidate, square));
                        }
                    }
                }
                if let Some((candidate, _)) = best {
                    d = candidate;
                }
            }
            let place = patch::evaluate(&e, order, d, 0, 0).map_err(Self::newton_error)?;
            let straight = past.is_empty();
            return Ok(Nearest { d, free, past, place, straight });
        }
        // By a border, the float walks as deep as the level's steps need: half the level's bits and some
        let depth = BORDER_DEPTH.min(COARSE_DEPTH.max(n.bit_len() / 2 + 12));
        // (vertex_fix: the floats' stand-in for the surface is good to 3e-5 of a height at 2^33 cells across a face, 7e-4
        // at 2^37 and 1e-2 at 2^39, by a corner or 2e-2 of the face from one, where the exact leaves' answer is right:
        // the exact search from CORNER_BITS, wherever the base is in the face. Up to 2^40 the floats' search is still
        // made first, and the exact one starts from its point: the exact search alone goes a leaf at a time, and from
        // a base millions of cells off (a search of every face's start, a host's last foot) it ended far short)
        let floats = n.bit_len() <= 40;
        let shallow = n.bit_len() <= if self.vertex_fix { CORNER_BITS } else { 40 };
        let (uf, vf, count) = (to_float(&u), to_float(&v), int_float(n));
        let mut d = [0.0, 0.0];
        let mut uv = [uf, vf];
        let mut base = [0.0; 3];
        if floats {
            base = self.point_frame(face, uf, vf, depth)?.0;
            let target = [base[0] + r[0] / count, base[1] + r[1] / count, base[2] + r[2] / count];
            let mut best: Option<(f64, [f64; 2])> = None;
            // Where the face's point is by one of its corners (an extraordinary vertex of the chart is at one: the surface
            // there goes as a power of the distance from it, its derivatives at the corner itself a stand-in), or where
            // the search from it ends by one, a start more: of points a level's cell off the corner, then three, nine,
            // ... cells, into the face, the one nearest the target. From the corner itself or from the face's middle,
            // Newton's 24 steps didn't reach a target a few cells off it (the smooth Darb torus over a vertex, depth 15
            // and down: the point below was the vertex, 7 units off, with the drone on the surface a few cells from it:
            // held still above a floor it was in)
            let corners: &[(f64, f64)] = match kind {
                Kind::Quad => &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)],
                Kind::Triangle => &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)],
            };
            // (within a hundredth of the face: the window this start is tried in, and its points go out to)
            let corner_by = |s: f64, t: f64| {
                let off = |c: &(f64, f64)| (s - c.0).abs() + (t - c.1).abs();
                corners.iter().copied().min_by(|a, b| off(a).total_cmp(&off(b))).filter(|c| off(c) < 1e-2)
            };
            let by_corner = |corner: (f64, f64)| -> Result<Option<(f64, f64)>, Stop> {
                let (du, dv) = (if corner.0 < 0.5 { 1.0 } else { -1.0 }, if corner.1 < 0.5 { 1.0 } else { -1.0 });
                let mut nearest_start: Option<(f64, (f64, f64))> = None;
                let mut cells = 1.0;
                while cells <= 1e-2 * count {
                    for (a, b) in [(1.0, 1.0), (1.0, 0.0), (0.0, 1.0)] {
                        let (cs, ct) = kind.clamp(corner.0 + du * a * cells / count, corner.1 + dv * b * cells / count);
                        let x = self.point_frame(face, cs, ct, depth)?.0;
                        let square =
                            (x[0] - target[0]).powi(2) + (x[1] - target[1]).powi(2) + (x[2] - target[2]).powi(2);
                        if square.is_finite() && nearest_start.is_none_or(|(least, _)| square < least) {
                            nearest_start = Some((square, (cs, ct)));
                        }
                    }
                    cells *= 3.0;
                }
                Ok(nearest_start.map(|(_, start)| start))
            };
            let mut starts = VecDeque::from([(true, (uf, vf)), (false, kind.middle())]);
            while let Some((first, start)) = starts.pop_front() {
                let (mut s, mut t) = kind.clamp(start.0, start.1);
                for round in 0..24 {
                    let (x, ju, jv) = self.point_frame(face, s, t, depth)?;
                    let e = [x[0] - target[0], x[1] - target[1], x[2] - target[2]];
                    let (g11, g12, g22) = (dot3(ju, ju), dot3(ju, jv), dot3(jv, jv));
                    let (c1, c2) = (dot3(ju, e), dot3(jv, e));
                    let det = g11 * g22 - g12 * g12;
                    let none = !(det > 1e-300);
                    if none && !(self.vertex_fix && self.border) {
                        break;
                    }
                    let gauss = (-(g22 * c1 - g12 * c2) / det, -(g11 * c2 - g12 * c1) / det);
                    // (Where the target is nearly as high over the surface as that curves, these steps are ever shorter
                    // than the way there: Newton's own then, by how the surface bends, if that has a nearest point)
                    let bent = self.vertex_fix && round >= SLOW_ROUNDS && !none;
                    let newton = if bent { self.newton_step(face, (s, t), depth, (ju, jv), e)? } else { None };
                    let (du, dv) = if none { (0.0, 0.0) } else { newton.unwrap_or(gauss) };
                    // A step is taken only if it brings the surface no further from the target, halved till it does (where
                    // the derivatives are a stand-in, by an extraordinary vertex, a whole step went far off the surface and
                    // was kept: the smooth Darb torus's point below 5e5 units for 3, 9 December 2026; checked only from the
                    // start by the corner, the other starts' runs still ended there). A step too small to move the
                    // parameters ends the search, and a rounding's worth further is no further
                    let mut moved = None;
                    if self.vertex_fix {
                        let here = dot3(e, e);
                        // (held at an open edge the step goes out past, it goes along the edge: brought back to the
                        // nearest parameters on it, as below, it ended far short of the nearest point there, where the
                        // face's two ways aren't square to each other: heights up to 4 times too much off the rim of an
                        // open mesh, 25 December 2026. Where its two ways are one line, by a corner the open edge runs
                        // straight on through, no step tells which way along it to go: both are tried, and taken if
                        // that brings it nearer. It ended on the corner, up to a tenth too far, 26 December 2026)
                        let lined = none || det <= LINED * g11 * g22;
                        let mut least = here * (1.0 + 1e-12);
                        for way in self.open_sides(face, (s, t), (du, dv), lined) {
                            let along = [0, 1, 2].map(|k| way.0 * ju[k] + way.1 * jv[k]);
                            let mut by = -dot3(along, e) / dot3(along, along);
                            while (by * way.0).abs().max((by * way.1).abs()) > 1e-15 {
                                let (cs, ct) = kind.clamp(s + by * way.0, t + by * way.1);
                                let y = self.point_frame(face, cs, ct, depth)?.0;
                                let off = [y[0] - target[0], y[1] - target[1], y[2] - target[2]];
                                if dot3(off, off) <= least {
                                    (least, moved) = (dot3(off, off), Some((cs, ct)));
                                    break;
                                }
                                by *= 0.5;
                            }
                        }
                        if lined && least > here * (1.0 - 1e-6) {
                            moved = None;
                        }
                        let mut share = if moved.is_some() { 0.0 } else { 1.0 };
                        while (share * du).abs().max((share * dv).abs()) > 1e-15 {
                            let (cs, ct) = kind.clamp(s + share * du, t + share * dv);
                            let y = self.point_frame(face, cs, ct, depth)?.0;
                            let there =
                                (y[0] - target[0]).powi(2) + (y[1] - target[1]).powi(2) + (y[2] - target[2]).powi(2);
                            if there <= here * (1.0 + 1e-12) {
                                (least, moved) = (there, Some((cs, ct)));
                                break;
                            }
                            share *= 0.5;
                        }
                        // (Where the target is about as high over the surface as that curves, a step is up to twice as long
                        // as the way there, or ever shorter than it: the walk went back and forth over the nearest point
                        // and ended up to 0.35% too far, 26 December 2026. Not where the two ways are as good as one,
                        // and not out to a side: from either the walk may find no way on)
                        let turns: &[f64] = if round < SLOW_ROUNDS || lined { &[] } else { &[0.5, 2.0] };
                        for turn in turns {
                            let mut by = share * turn;
                            while (by * du).abs().max((by * dv).abs()) > 1e-15 {
                                let to = (s + by * du, t + by * dv);
                                if kind.clamp(to.0, to.1) != to {
                                    break;
                                }
                                let y = self.point_frame(face, to.0, to.1, depth)?.0;
                                let off = [y[0] - target[0], y[1] - target[1], y[2] - target[2]];
                                if dot3(off, off) < least {
                                    (least, moved) = (dot3(off, off), Some(to));
                                    by *= turn;
                                } else {
                                    break;
                                }
                            }
                        }
                    } else {
                        moved = Some(kind.clamp(s + du, t + dv));
                    }
                    let Some((nu, nv)) = moved else { break };
                    let done = !((nu - s).abs().max((nv - t).abs()) > 1e-15);
                    (s, t) = (nu, nv);
                    if done {
                        break;
                    }
                }
                let (x, ju, jv) = self.point_frame(face, s, t, depth)?;
                let e = [x[0] - target[0], x[1] - target[1], x[2] - target[2]];
                let square = dot3(e, e);
                if best.is_none_or(|(least, _)| square < least) {
                    best = Some((square, [s, t]));
                }
                // From the base it came out on the surface's own point, with the target over it: no need of another
                let inside = match kind {
                    Kind::Quad => 0.0 < s && s < 1.0 && 0.0 < t && t < 1.0,
                    Kind::Triangle => s > 0.0 && t > 0.0 && s + t < 1.0,
                };
                // (by a corner, straight over it: steps shrink toward a vertex of three faces as the way to it does,
                // and a search from the far side of the face, or from a hair off the vertex, stopped there for want of
                // steps; the smooth Darb torus from 10 halvings to 32, the height 1,190 for 5.6)
                let vertex = if self.vertex_fix { corner_by(uf, vf).or_else(|| corner_by(s, t)) } else { None };
                let straight = vertex.is_none() || {
                    let rounding = 64.0 * f64::EPSILON * dot3(target, target).sqrt();
                    [ju, jv]
                        .iter()
                        .all(|j| dot3(*j, e).abs() <= dot3(*j, *j).sqrt() * (STRAIGHT_OVER * square.sqrt() + rounding))
                };
                if square <= 1e-24 * (1.0 + dot3(target, target)) || (inside && first && straight) {
                    break;
                }
                if let Some(corner) = vertex.filter(|_| first)
                    && let Some(start) = by_corner(corner)?
                {
                    starts.push_front((false, start));
                }
            }
            uv = best.map(|(_, at)| at).unwrap_or(uv);
            let steps = |x: f64, from: &RBig| -> Result<f64, Stop> {
                Ok(to_float(&((of_float(x)? - from) * RBig::from(n.clone()))))
            };
            d = [steps(uv[0], &u)?, steps(uv[1], &v)?];
        }
        // Deep down, polished on the leaf it's in (again if a step crosses into the next leaf); shallower, the
        // surface's own point stands
        let mut free = d;
        // (Deep: the base's exact point and its patches' expansions, each once, and kept for the next search from it)
        let base_key = (face, i.clone(), j.clone(), n.clone());
        let kept = if shallow {
            None
        } else {
            let found = self.trees.read().unwrap().searches.get(&base_key).cloned();
            match found {
                Some(kept) => Some(kept),
                None => Some(Base { s0: self.exact_point(face, &u, &v)?, patches: Vec::new(), answers: Vec::new() }),
            }
        };
        // (The same question again, the answer it had: a call that stops for what the trees haven't been given is
        // made again whole, and below() asks each face round a vertex in turn, so each node a later face's search
        // asks for made every face's search before it again, to the end; 400 levels down over a vertex of three
        // faces, two thirds of the first point below's time)
        let target = (r.map(f64::to_bits), self.vertex_fix);
        if let Some((_, found)) = kept.as_ref().and_then(|kept| kept.answers.iter().find(|(bits, _)| *bits == target)) {
            return Ok(found.clone());
        }
        let (s0, patches, mut answers) = match kept {
            Some(Base { s0, patches, answers }) => (Some(s0), patches, answers),
            None => (None, Vec::new(), Vec::new()),
        };
        let had = patches.len();
        let mut known = Expansions { patches, nodes: Vec::new() };
        let answer = |answers: &mut Vec<(([u64; 3], bool), Nearest)>, found: &Nearest| {
            if answers.len() >= ANSWERS_KEPT {
                answers.remove(0);
            }
            answers.push((target, found.clone()));
        };
        // (Kept also when the search stops for what the trees haven't been given: the call is made again whole once
        // it's given, and each expansion is exact arithmetic deep down; by an extraordinary vertex a search asks for
        // a node at each new leaf it tries, and worked every expansion before it out again each time)
        let keep = |mut known: Expansions, answers: Vec<(([u64; 3], bool), Nearest)>| {
            if let Some(s0) = &s0 {
                // (along a border every point has a piece of its own, and a base a dive holds to had more each tick)
                known.patches.drain(..known.patches.len().saturating_sub(PATCHES_KEPT));
                let mut trees = self.trees.write().unwrap();
                if trees.searches.len() >= SEARCHES_KEPT {
                    trees.searches.clear();
                }
                trees.searches.insert(base_key.clone(), Base { s0: s0.clone(), patches: known.patches, answers });
            }
        };
        if self.vertex_fix && !shallow && r == [0.0; 3] {
            // (The base itself, or nearer it than a float tells: 1,150 halvings and more from there a coarser level has
            // nothing else of a target. By a corner the search would end a part of a cell off it)
            return Ok(Nearest { d: [0.0; 2], free: [0.0; 2], past: Vec::new(), place: [0.0; 3], straight: true });
        }
        if let Some(s0) = &s0 {
            // (Some: the point to be searched on a level so many halvings finer instead)
            let searched = (|| -> Result<Option<usize>, Stop> {
                let on_corner = |x: &IBig| *x == IBig::ZERO || x == n;
                let finer = if self.vertex_fix && on_corner(i) && on_corner(j) {
                    // (not by its square, which is nothing for a target 620 halvings nearer than a unit is long: the
                    // search was held to end well there, a face of a corner of many was lost, and the floor was bare)
                    let away = r[0].hypot(r[1]).hypot(r[2]);
                    self.halvings_beside_vertex(face, (&u, &v, &h), (i, j, n), s0, away, &mut known)?
                } else {
                    None
                };
                if let Some((halvings, true)) = finer {
                    return Ok(Some(halvings));
                }
                // How far the surface d steps out is from the target (squared), on the leaf it's in
                let far = |d: [f64; 2], known: &mut Expansions| -> Result<f64, Stop> {
                    let x = self.steps_expansion(face, (&u, &v, &h), (i, j, n), s0, d, known)?.point(order, d)?;
                    Ok((x[0] - r[0]).powi(2) + (x[1] - r[1]).powi(2) + (x[2] - r[2]).powi(2))
                };
                let mut passes = 3;
                // (where the passes go on from: by a border's corner from two, each to its end)
                let mut starts = vec![d];
                // By a corner (vertex_fix), as on the shallow side: a start from the points 3^k cells off it into
                // the face (along its diagonal and its two sides), each on its own leaf (the corner's own expansion
                // is a stand-in where an extraordinary vertex is: Newton from it went millions of units off, the
                // smooth Darb torus's point below over such a vertex from depth 32), with more passes, each step
                // only taken if it brings the surface no further from the target.
                //
                // The rung whose points come nearest the target, found by a golden-section search over k, not by
                // trying every rung from a cell to a hundredth of the face: that was 3 log3(n / 100) points, each a
                // leaf of its own to ask the trees for and expand exactly, for each face round the vertex (the smooth
                // Darb torus 2^50 levels down over a valence-3 vertex: 5.5 s for the first point below, 42 s at
                // 2^100, none within minutes at 2^200; and past 2^1024 cells the ladder's top, n / 100 as a float,
                // was infinite: no end). Which rung is nearest the target can't be told from the cell count alone:
                // by an extraordinary vertex the surface goes as a power of the distance from it in cells, the power
                // the vertex's own (the camera 3 units over that vertex at 2^50: the nearest point 10^7 cells off
                // it). But along the rungs the distance to the target is one valley: about the vertex's point while
                // the rungs are well inside the target's distance, least about where they reach it, then growing as
                // the rungs leave it behind, so a search of the valley finds the rung in some log1.6(top) rungs.
                // Ties go to the farther rung: inside the target's distance the rungs' points are the vertex's to the
                // last bit, and the valley is further out
                if self.vertex_fix {
                    let (uf, vf) = (to_float(&u), to_float(&v));
                    let corners: &[(f64, f64)] = match kind {
                        Kind::Quad => &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)],
                        Kind::Triangle => &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)],
                    };
                    let corner = corners
                        .iter()
                        .copied()
                        .min_by(|a, b| {
                            ((uf - a.0).abs() + (vf - a.1).abs()).total_cmp(&((uf - b.0).abs() + (vf - b.1).abs()))
                        })
                        .unwrap();
                    if (uf - corner.0).abs() + (vf - corner.1).abs() < 1e-2 {
                        // (the corner in steps from the base: exact, a whole number of steps, n - i or -i)
                        let at_corner = [
                            if corner.0 < 0.5 { quotient(&-i, &IBig::ONE) } else { quotient(&(n - i), &IBig::ONE) },
                            if corner.1 < 0.5 { quotient(&-j, &IBig::ONE) } else { quotient(&(n - j), &IBig::ONE) },
                        ];
                        let (du, dv) =
                            (if corner.0 < 0.5 { 1.0 } else { -1.0 }, if corner.1 < 0.5 { 1.0 } else { -1.0 });
                        // (the rungs out to a hundredth of the face, as before; a float's range past 2^1024 cells)
                        let top = (1e-2 * count.min(1e300)).max(1.0).log(3.0).floor() as usize;
                        // (Three ways into the face from the corner, in one valley. By a border each its own: along an
                        // open edge steps are as long by the corner as elsewhere, into the face by one of many faces
                        // they grow without end toward it, so the foot along the edge was past a second valley: 4.7
                        // for 3 by a corner of five on the triangle monkey's, 25 December 2026)
                        // (each way a cell's steps, and from where: the corner's own steps and so many)
                        let mut ways = vec![([du, dv], [0.0; 2]), ([du, 0.0], [0.0; 2]), ([0.0, dv], [0.0; 2])];
                        // (how many of the ways, the first, go into the face, by a border; and whether the very first
                        // is the one between two edges that are one line)
                        let (mut inner, mut between) = (0, false);
                        if self.border {
                            // (from a triangle's corner at u = 1 or v = 1, (1, 1) is along its long side)
                            let (mu, mv) = kind.middle();
                            let (a, b) = ((mu - corner.0).abs(), (mv - corner.1).abs());
                            ways[0].0 = [du * a / a.max(b), dv * b / a.max(b)];
                            // (By a corner of one face, whose edges are one line, the points about as near the target
                            // are one line into the face, 1e10 cells long and hardly one wide 67 halvings down: between
                            // the edges as they're long, and from over the target. With the face's own middle alone,
                            // which it is by a corner as long one way as the other, nearly every fourth search from 67
                            // halvings on ended short, up to a thousand times too far, till 26 December 2026)
                            let here =
                                self.steps_expansion(face, (&u, &v, &h), (i, j, n), s0, at_corner, &mut known)?;
                            let by = [(1, 0), (0, 1)].map(|(a, b)| here.derivative(order, at_corner, a, b));
                            let [by_u, by_v] = by;
                            let x = here.point(order, at_corner)?;
                            let off = [0, 1, 2].map(|k| (r[k] - x[k]) * here.stride);
                            let way = between_edges(kind, corner, [by_u?, by_v?], off);
                            between = way.is_some();
                            ways.splice(0..0, way);
                            inner = ways.len() - 2;
                        }
                        // The nearest point of all tried, the base's own first
                        let mut best = (far(d, &mut known)?, d);
                        let (mut into, mut along) = (Vec::new(), None);
                        for (which, ways) in ways.chunks(if self.border { 1 } else { ways.len() }).enumerate() {
                            let mut rungs: Vec<Option<(f64, [f64; 2])>> = vec![None; top + 1];
                            let mut rung = |k: usize, known: &mut Expansions| -> Result<f64, Stop> {
                                if let Some((square, _)) = rungs[k] {
                                    return Ok(square);
                                }
                                let cells = 3f64.powi(k as i32);
                                let mut nearest = (f64::INFINITY, at_corner);
                                for (way, from) in ways {
                                    let at = [0, 1].map(|k| at_corner[k] + from[k] + way[k] * cells);
                                    let mut start = clip_steps(kind, at, limits, self.vertex_fix);
                                    if between && which == 0 {
                                        // (back over the line the edges bend away from by there)
                                        let here =
                                            self.steps_expansion(face, (&u, &v, &h), (i, j, n), s0, start, known)?;
                                        if let Some(step) = here.step_nearer(kind, order, start, limits, r, true)? {
                                            let to = [start[0] + step[0], start[1] + step[1]];
                                            start = clip_steps(kind, to, limits, true);
                                        }
                                    }
                                    let square = far(start, known)?;
                                    if square.is_finite() && square < nearest.0 {
                                        nearest = (square, start);
                                    }
                                }
                                rungs[k] = Some(nearest);
                                Ok(nearest.0)
                            };
                            // Golden section over [low, high] (rounded to rungs), then every rung left between them
                            let (mut low, mut high) = (0.0f64, top as f64);
                            let golden = 0.381_966_011_250_105_1;
                            while high - low > 3.0 {
                                let (x1, x2) = (low + golden * (high - low), high - golden * (high - low));
                                let nearer = rung(x1.round() as usize, &mut known)?;
                                let farther = rung(x2.round() as usize, &mut known)?;
                                // (a rung whose distance squared is past a float's range is past the valley)
                                if nearer < farther || farther == f64::INFINITY {
                                    high = x2;
                                } else {
                                    low = x1;
                                }
                            }
                            for k in (low.floor() as usize)..=(high.ceil() as usize).min(top) {
                                rung(k, &mut known)?;
                            }
                            let nearest = rungs.iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0));
                            if let Some(&(square, start)) = nearest {
                                if square < best.0 {
                                    best = (square, start);
                                }
                                if which < inner {
                                    into.push(start);
                                }
                                let off = |open: bool| self.off_border(face, (i, j, n), start, open);
                                if self.border && off(true) < 0.5 && off(false) >= 0.5 {
                                    along = Some(start);
                                }
                            }
                        }
                        // (By a border from the way into the face too, though a point of an edge is nearer: into it by
                        // a corner of one face, whose edges are one line, steps shrink as the way to it does, to 1e-17
                        // of those along the edges by it 61 halvings down, and from there a search finds no way in: it
                        // ended at the corner, 0.55 over the surface for 0.11)
                        starts = vec![best.1];
                        // (And from the way along an open edge, though a point into the face is nearer: right by a
                        // corner of many faces the surface bends as it does further off, and may have two dips there,
                        // one by the edge and one into the face)
                        for start in into.into_iter().chain(along) {
                            if !starts.contains(&start) {
                                starts.push(start);
                            }
                        }
                        passes = 12;
                    }
                }
                let mut ends: Option<(f64, [f64; 2], [f64; 2])> = None;
                for start in starts {
                    d = start;
                    // (with vertex_fix, the distance at d: the last step's, once one's taken)
                    let mut here: Option<f64> = None;
                    for _ in 0..passes {
                        let patch_here = self.steps_expansion(face, (&u, &v, &h), (i, j, n), s0, d, &mut known)?;
                        free = patch_here.nearest(order, r, d)?;
                        let mut aim = free;
                        let mut moved = clip_steps(kind, aim, limits, self.vertex_fix);
                        // (Along a border the foot nearest the target isn't the free one pushed back onto the side, where
                        // the face's parameters aren't square to each other: with that alone each pass's step was halved
                        // again and again, and all of them left it 1 part in 500 too far. There's no face beyond to go on
                        // in. Over any other side there is, but the walk goes on in it from a point on the side alone: in
                        // long thin faces the search ended a few halvings short of it, and the height was told up to 20
                        // times too far, till 27 December 2026)
                        if moved != free && self.vertex_fix {
                            // (And where the step from d leaves the face, on from the side where it's brought back to:
                            // that may be further off than d is, where the face's two ways are nearly one, and with three
                            // passes, each half of the way there, the search ended up to 6 times too far by the open
                            // edges of long thin faces, till 26 December 2026)
                            let mut from = d;
                            for _ in 0..2 {
                                let patch =
                                    self.steps_expansion(face, (&u, &v, &h), (i, j, n), s0, from, &mut known)?;
                                let Some(step) = patch.step_nearer(kind, order, from, limits, r, false)? else {
                                    if from == moved {
                                        aim = moved;
                                    }
                                    break;
                                };
                                aim = [from[0] + step[0], from[1] + step[1]];
                                moved = clip_steps(kind, aim, limits, true);
                                if moved == aim {
                                    break;
                                }
                                from = moved;
                            }
                        }
                        if self.vertex_fix {
                            let now = match here {
                                Some(square) => square,
                                None => far(d, &mut known)?,
                            };
                            let mut share = 1.0;
                            let mut there = far(moved, &mut known)?;
                            // (A step on along the side may go too far: the point the first was brought back to, if
                            // that's nearer. Without, by a corner of very thin faces 1 search in 6,000 crept toward
                            // the first by halved steps, and ended inside the face)
                            let side = clip_steps(kind, free, limits, true);
                            if !(there <= now * (1.0 + 1e-12)) && side != moved {
                                let square = far(side, &mut known)?;
                                if square < now {
                                    (moved, there) = (side, square);
                                }
                            }
                            while !(there <= now * (1.0 + 1e-12)) {
                                share *= 0.5;
                                if share < 1e-9 {
                                    (moved, there) = (d, now);
                                    break;
                                }
                                moved = clip_steps(
                                    kind,
                                    [d[0] + share * (aim[0] - d[0]), d[1] + share * (aim[1] - d[1])],
                                    limits,
                                    self.vertex_fix,
                                );
                                there = far(moved, &mut known)?;
                            }
                            // (No step toward the leaf's own nearest point, or hardly one: it may lie leaves away, where
                            // the leaf isn't the surface. A step nearer where d is, if there is any. By an uneven corner of
                            // an open edge steps one way may be hundreds of times those another, and the points as near the
                            // target one bent valley: each step along it is brought back into it before it's told; or the
                            // derivatives are one way to the last digit, and tell nothing of the other)
                            let ended = |there: f64| !(now - there > 1e-12 * now);
                            if passes > 3 && (share < SMALL_SHARE || self.border && !(now - there > HARDLY * now)) {
                                for one_way in [false, true] {
                                    let step = patch_here.step_nearer(kind, order, d, limits, r, one_way)?;
                                    let Some(step) = step.filter(|_| !one_way || self.border) else { continue };
                                    let nearest = there;
                                    let mut share = 1.0;
                                    while share
                                        > if one_way || !self.border { SMALL_SHARE * SMALL_SHARE } else { 1e-12 }
                                    {
                                        let to = [d[0] + share * step[0], d[1] + share * step[1]];
                                        let mut to = clip_steps(kind, to, limits, true);
                                        let mut square = far(to, &mut known)?;
                                        for _ in 0..if self.border { BACK_STEPS } else { 0 } {
                                            if square < there {
                                                break;
                                            }
                                            let patch = self.steps_expansion(
                                                face,
                                                (&u, &v, &h),
                                                (i, j, n),
                                                s0,
                                                to,
                                                &mut known,
                                            )?;
                                            let Some(back) = patch.step_nearer(kind, order, to, limits, r, true)?
                                            else {
                                                break;
                                            };
                                            to = clip_steps(kind, [to[0] + back[0], to[1] + back[1]], limits, true);
                                            square = far(to, &mut known)?;
                                        }
                                        if square < there {
                                            (moved, there) = (to, square);
                                            break;
                                        }
                                        share *= if one_way || !self.border { 0.5 } else { 0.25 };
                                    }
                                    // (From close by a side it goes out past, up to the side: brought back onto the
                                    // face the longer ones go along the side too, which may be the wrong way. The walk
                                    // stayed on the face, 40 cells or a millionth of one from its side, and the height
                                    // was told up to 50 times too far, till 28 December 2026)
                                    let share = share_to_side(kind, d, step, limits) * (1.0 + 1e-9);
                                    if there == nearest && share < 1.0 {
                                        let to = [d[0] + share * step[0], d[1] + share * step[1]];
                                        let to = clip_steps(kind, to, limits, true);
                                        let square = far(to, &mut known)?;
                                        if square < there {
                                            (moved, there) = (to, square);
                                        }
                                    }
                                }
                            }
                            here = Some(there);
                            // (By a corner, the passes end where a step no longer brings the surface nearer the target
                            // by more than a rounding: one held at a face's side crept along it by halved steps, all 12
                            // passes of some 15 points each, each point a leaf of its own)
                            if passes > 3 && ended(there) {
                                d = moved;
                                break;
                            }
                        }
                        let room = 1e-12 * (1.0 + d[0].abs().max(d[1].abs()));
                        let same = (moved[0] - d[0]).abs() <= room && (moved[1] - d[1]).abs() <= room;
                        d = moved;
                        // (not by a border's corner: a hair of the way into the face can be some cells, each a unit
                        // along the edge)
                        if same && !(passes > 3 && self.border) {
                            break;
                        }
                    }
                    let square = here.unwrap_or(0.0);
                    if ends.is_none_or(|(least, ..)| square < least) {
                        ends = Some((square, d, free));
                    }
                }
                if let Some((_, at, from)) = ends {
                    (d, free) = (at, from);
                }
                // (a target further off than a cell, its foot within the first one all the same: right over the vertex)
                Ok(finer.filter(|_| d[0].abs().max(d[1].abs()) <= 1.0).map(|(halvings, _)| halvings))
            })();
            let searched = searched.and_then(|finer| {
                let Some(halvings) = finer else { return Ok(None) };
                let scale = 2f64.powi(halvings as i32);
                let found =
                    self.nearest(face, &(i << halvings), &(j << halvings), &(n << halvings), r.map(|x| x * scale))?;
                Ok(Some(Nearest {
                    d: found.d.map(|x| x / scale),
                    free: found.free.map(|x| x / scale),
                    past: found.past,
                    place: found.place.map(|x| x / scale),
                    straight: found.straight,
                }))
            });
            match searched {
                Ok(None) => {}
                Ok(Some(found)) => {
                    answer(&mut answers, &found);
                    keep(known, answers);
                    return Ok(found);
                }
                Err(stop) => {
                    if matches!(stop, Stop::Need(_)) && known.patches.len() > had {
                        keep(known, answers);
                    }
                    return Err(stop);
                }
            }
        }
        let (place, by_u, by_v) = if shallow {
            // From the surface's own point (the leaf's expansion about the base, stretched to a far leaf, cancels)
            let (p, ju, jv) = self.point_frame(face, uv[0], uv[1], depth)?;
            let x = [(p[0] - base[0]) * count, (p[1] - base[1]) * count, (p[2] - base[2]) * count];
            (x, ju, jv)
        } else {
            let s0 = s0.as_ref().ok_or_else(|| Stop::Bad("a deep search without its base".into()))?;
            let at = self.steps_expansion(face, (&u, &v, &h), (i, j, n), s0, d, &mut known)?;
            (at.point(order, d)?, at.derivative(order, d, 1, 0)?, at.derivative(order, d, 0, 1)?)
        };
        let off = [place[0] - r[0], place[1] - r[1], place[2] - r[2]];
        let gradient = [dot3(by_u, off), dot3(by_v, off)];
        // (how far the target is to the side of the point's normal, against how far it is; the derivatives made units
        // first: by a vertex they are anything from 1e-60 to 1e60 units deep down)
        let length = |x: V3| dot3(x, x).sqrt();
        let unit = |x: V3| x.map(|c| c / length(x));
        let normal = cross(unit(by_u), unit(by_v));
        let straight = dot3(normal, off).abs() >= (1.0 - STRAIGHT * STRAIGHT).sqrt() * length(normal) * length(off);
        // (Shallow, d is the float parameters' difference in steps: good to the face's 2^-53, a few of them. A search
        // held at a side comes to it by halved steps, and may end that near it, not on it)
        let past = past_sides_of(
            kind,
            d,
            limits,
            Some(gradient),
            [0.0, 0.0],
            if shallow {
                let rounding = count * (0.5f64).powi(50);
                [if self.vertex_fix { rounding } else { 0.0 }, rounding]
            } else if self.vertex_fix {
                // (deep, d's two parts can be 1e20 steps and more along a long side from a base on it)
                [0.0, ON_LONG_SIDE * d[0].abs().max(d[1].abs())]
            } else {
                [0.0; 2]
            },
        );
        let found = Nearest { d, free, past, place, straight };
        if !shallow {
            answer(&mut answers, &found);
            keep(known, answers);
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A node's place in its face, and a search's base in it, put together from the path's digits are those come to a
    /// child at a time from the root; the fractions too
    #[test]
    fn a_nodes_place_by_its_path_is_its_place_a_child_at_a_time() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        for kind in [Kind::Quad, Kind::Triangle] {
            let n: IBig = (IBig::ONE << 130) * 3 + 7;
            let (i, j) = (&n / IBig::from(5), &n - 2);
            let (mut path, mut place, low) = (Vec::new(), ExactPlace::root(), 9);
            let mut inside = Inside::of(&place, (&i, &j, &n), low);
            assert_eq!((&inside.a, &inside.b), (&[i.clone(), j.clone()], &(IBig::ONE << low)));
            for _ in 0..200 {
                seed = seed.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
                let c = (seed >> 62) as usize;
                path.push(c as u8);
                place = place.child(kind.children()[c]);
                inside = inside.down(kind.children()[c], &n);
                let at = ExactPlace::at(kind, &path);
                assert_eq!((&at.u0, &at.v0, at.levels, at.sign), (&place.u0, &place.v0, place.levels, place.sign));
                let of = Inside::of(&at, (&i, &j, &n), low);
                assert_eq!((&of.a, &of.b), (&inside.a, &inside.b));
                let leaf = at.leaf(Arc::new(ExactPatch { d: IBig::ONE, c: Vec::new() }));
                let whole = RBig::from(IBig::ONE << path.len());
                assert_eq!([&leaf.u0 * &whole, &leaf.size * &whole], [RBig::from(place.u0.clone()), RBig::ONE]);
                assert_eq!(&leaf.v0 * whole, RBig::from(place.v0.clone()));
            }
        }
    }
}
