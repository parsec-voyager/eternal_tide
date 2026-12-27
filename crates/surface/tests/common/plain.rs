//! The surface round a point, looked at plainly: exact lattice points of every face round it, searched in ways of its own
//! that know nothing of the engine's. What the random dives and the random places hold the engine to.

#![allow(dead_code)]

use super::{Dice, V3, length, less};
use dashu::base::BitTest;
use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::below::{Below, World};
use eternal_return_engine::chart::Chart;
use eternal_return_engine::numbers::{integer_ratio, quotient};
use eternal_return_surface::Surface;

/// Lattice points the plain search looks at are this many halvings finer than the world's
pub const FINE: usize = 40;
/// Up to so many cells across a face (bits) the plain search looks in floats; with an open edge, or quads beside
/// triangles, anywhere on a smooth map only so many (they stop short of a corner there, sooner than the exact points)
pub const FLOATS: [usize; 2] = [24, 16];

/// The grid of a face's points the plain search of every face begins from, so many steps a side; how many of them at
/// most, and how many steps apart
const GRID: usize = 16;
const STARTS: usize = 8;
const STARTS_APART: usize = 3;

pub fn add(a: V3, b: V3) -> V3 {
    [0, 1, 2].map(|k| a[k] + b[k])
}
pub fn times(a: V3, by: f64) -> V3 {
    a.map(|x| x * by)
}
pub fn dot(a: V3, b: V3) -> f64 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

pub fn whole(x: f64) -> IBig {
    IBig::try_from(x.round()).unwrap_or(IBig::ZERO)
}

/// A point of a face's lattice
pub type Spot = (usize, IBig, IBig);

/// Whether a map is a smooth one with an open edge, or with quads beside triangles, somewhere
pub fn edged(map: &Surface) -> bool {
    let mesh = &map.mesh;
    let edge = |f: usize, s: usize| mesh.across(f, s).is_none_or(|g| mesh.sides(g) != mesh.sides(f));
    matches!(map.chart(), Chart::Smooth(_)) && (0..mesh.len()).any(|f| (0..mesh.sides(f)).any(|s| edge(f, s)))
}

/// The surface round a point, looked at plainly: exact lattice points of every face round it
pub struct Plain<'a> {
    pub map: &'a Surface,
    pub world: &'a World,
    pub m: IBig,
    /// Whether the map is a smooth one with an open edge, or with quads beside triangles, somewhere
    pub edged: bool,
}

impl<'a> Plain<'a> {
    /// A map's surface in a world so many levels deep (cells split in two a level)
    pub fn of(map: &'a Surface, world: &'a World) -> Plain<'a> {
        Plain { map, world, m: &world.n << FINE, edged: edged(map) }
    }

    /// A point's (u, v) on its face
    pub fn share(&self, (_, i, j): &Spot) -> [RBig; 2] {
        [i, j].map(|x| RBig::from(x.clone()) / RBig::from(self.m.clone()))
    }

    /// A point by dice: half the time any of any face, else up to `far` or so (map units) from a point of the world's
    /// lattice, on its own face or one round it, as likely a thousandth of that as all of it
    pub fn anywhere(&self, (f, i, j): &Spot, far: f64, dice: &mut Dice) -> Spot {
        if dice.roll() < 0.5 {
            let f = dice.below(self.map.mesh.len());
            let [i, j] = [0, 1].map(|_| (&self.m * whole(dice.roll() * 1e15)) / whole(1e15));
            return self.clipped((f, i, j));
        }
        let bases = self.round(&(*f, i << FINE, j << FINE));
        let base = &bases[dice.below(bases.len())];
        let (r, turn) = (far * 1e-3f64.powf(dice.roll()), dice.roll() * std::f64::consts::TAU);
        let steps = self.steps(base);
        let to = |x: f64, step: f64| whole(x * r / (self.world.rho * step) * (FINE as f64).exp2());
        self.clipped((base.0, &base.1 + to(turn.cos(), steps[0]), &base.2 + to(turn.sin(), steps[1])))
    }

    pub fn place(&self, (f, i, j): &Spot) -> V3 {
        // (in floats while they have the digits for it: exact points near a smooth map's corners take long)
        if self.world.n.bit_len() <= FLOATS[usize::from(self.edged)] {
            let (chart, w) = (self.map.chart(), self.world);
            let [u, v] = [i, j].map(|x| quotient(x, &self.m));
            let [a, b] = [&w.u, &w.v].map(|x| quotient(x, &w.n));
            let faces = [*f as i64, w.face as i64];
            let found = self.map.asked(|| match &chart {
                // (as near the exact ones as floats look: Chart::points() stops short of it by a border)
                Chart::Smooth(smooth) => Ok(smooth.evaluate(&faces, &[u, a], &[v, b], &[(0, 0)], None)?.remove(0)),
                Chart::Flat(_) => Ok(chart.points(&faces, &[u, a], &[v, b])?.concat()),
            });
            let found = found.unwrap();
            return times([0, 1, 2].map(|k| found[k] - found[3 + k]), quotient(&w.n, &IBig::ONE));
        }
        self.map.asked(|| self.world.offset_at(&self.map.chart(), *f, i, j, &self.m)).unwrap()
    }

    /// Every point of the lattice within `far` (map units) of one, in a straight line, and where it is: each face's
    /// squares cut in four again and again, those let go that are far off for their size
    pub fn within(&self, from: V3, far: f64) -> Vec<(Spot, V3)> {
        let two = IBig::from(2);
        let (mut found, mut known) = (Vec::new(), std::collections::HashSet::new());
        let mut left: Vec<(Spot, IBig)> =
            (0..self.map.mesh.len()).map(|f| ((f, IBig::ZERO, IBig::ZERO), self.m.clone())).collect();
        while let Some(((f, i, j), size)) = left.pop() {
            if self.map.mesh.sides(f) == 3 && &i + &j > self.m {
                continue;
            }
            let part = |x: &IBig, a: i32| x + &size * IBig::from(a) / IBig::from(4);
            let corner = |a, b| self.place(&self.clipped((f, part(&i, a), part(&j, b))));
            let middle = corner(2, 2);
            let half = [(0, 0), (4, 0), (0, 4), (4, 4)].map(|(a, b)| length(less(corner(a, b), middle)));
            // (a face's first squares are bent, or a crease goes through them: looked into anyway)
            if &size * IBig::from(8) <= self.m
                && length(less(middle, from)) > far + 1.5 * half.into_iter().fold(0.0, f64::max)
            {
                continue;
            }
            if size > IBig::from(4) {
                let half = &size / &two;
                for (a, b) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    left.push(((f, &i + &half * IBig::from(a), &j + &half * IBig::from(b)), half.clone()));
                }
                continue;
            }
            for (a, b) in (0..=4).flat_map(|a| (0..=4).map(move |b| (a, b))) {
                let spot = (f, &i + IBig::from(a), &j + IBig::from(b));
                if self.inside(&spot) && known.insert(self.map.mesh.key(f, &spot.1, &spot.2, &self.m)) {
                    let place = self.place(&spot);
                    if length(less(place, from)) <= far {
                        found.push((spot, place));
                    }
                }
            }
        }
        found
    }

    /// How long the sides of the lattice's cells are at a point of it, in the mean and the shortest
    pub fn cell(&self, (f, i, j): &Spot) -> [f64; 2] {
        let next = self.map.mesh.neighbors(&self.map.mesh.key(*f, i, j, &self.m), &self.m);
        let long = |(_, f, a, b): &(_, usize, (IBig, IBig), (IBig, IBig))| {
            let [a, b] = [a, b].map(|(i, j)| self.place(&(*f, i.clone(), j.clone())));
            length(less(a, b))
        };
        let sides: Vec<f64> = next.iter().map(long).collect();
        [sides.iter().sum::<f64>() / sides.len() as f64, sides.into_iter().fold(f64::INFINITY, f64::min)]
    }

    pub fn inside(&self, (f, i, j): &Spot) -> bool {
        let on = |x: &IBig| *x >= IBig::ZERO && *x <= self.m;
        on(i) && on(j) && (self.map.mesh.sides(*f) == 4 || i + j <= self.m)
    }

    pub fn clipped(&self, (f, i, j): Spot) -> Spot {
        let on = |x: IBig| x.max(IBig::ZERO).min(self.m.clone());
        let (i, j) = (on(i), on(j));
        if self.map.mesh.sides(f) == 3 && &i + &j > self.m {
            let over: IBig = (&i + &j - &self.m + IBig::ONE) / IBig::from(2);
            let i = on(i - over);
            let j = (&self.m - &i).min(j);
            return (f, i, j);
        }
        (f, i, j)
    }

    /// The point itself, and in every face that shares a side or a corner with its own, the nearest there by the
    /// parameters
    pub fn round(&self, at: &Spot) -> Vec<Spot> {
        let (f, i, j) = at;
        let (m, zero) = (&self.m, IBig::ZERO);
        let mut on: Vec<(IBig, IBig)> = if self.map.mesh.sides(*f) == 4 {
            vec![
                (i.clone(), zero.clone()),
                (m.clone(), j.clone()),
                (i.clone(), m.clone()),
                (zero.clone(), j.clone()),
                (m.clone(), m.clone()),
            ]
        } else {
            let i1 = ((i + m - j) / IBig::from(2)).max(IBig::ZERO).min(m.clone());
            let j1 = m - &i1;
            vec![(i.clone(), zero.clone()), (i1, j1), (zero.clone(), j.clone())]
        };
        on.extend([(zero.clone(), zero.clone()), (m.clone(), zero.clone()), (zero, m.clone())]);
        let mut found = vec![at.clone()];
        for (i, j) in on {
            for spot in self.map.mesh.params(&self.map.mesh.key(*f, &i, &j, m), m) {
                if !found.contains(&spot) {
                    found.push(spot);
                }
            }
        }
        found
    }

    /// How long a cell of the world's is each way at a point (map units)
    pub fn steps(&self, at: &Spot) -> [f64; 2] {
        let step = IBig::ONE << (FINE - 6);
        let here = self.place(at);
        [(1, 0), (0, 1)].map(|(a, b)| {
            let mut most: f64 = 0.0;
            for sign in [1, -1] {
                let next = (at.0, &at.1 + &step * IBig::from(a * sign), &at.2 + &step * IBig::from(b * sign));
                if self.inside(&next) {
                    most = most.max(length(less(self.place(&next), here)) * 64.0);
                }
            }
            if most > 0.0 { most } else { 1.0 }
        })
    }

    /// How long a tile so many cells long each way is about a point, the longest of its ways
    pub fn long(&self, at: &Spot, cells: f64) -> f64 {
        let step = whole(cells * (FINE as f64).exp2());
        let here = self.place(at);
        let ways = [(1, 0), (0, 1), (-1, 0), (0, -1)];
        let to =
            |(a, b): (i32, i32)| self.clipped((at.0, &at.1 + &step * IBig::from(a), &at.2 + &step * IBig::from(b)));
        ways.into_iter().map(|way| length(less(self.place(&to(way)), here))).fold(0.0, f64::max)
    }

    /// How big a tile so many cells long each way is, from a point on
    pub fn tile(&self, at: &Spot, cells: f64) -> f64 {
        let step = whole(cells * (FINE as f64).exp2());
        let here = self.place(at);
        // (along a triangle's third side too: by a corner of it only two of the three ways stay on it)
        let ways = [(1, 0), (0, 1), (1, -1)];
        let ways = &ways[..if self.map.mesh.sides(at.0) == 3 { 3 } else { 2 }];
        let long = ways.iter().map(|&(a, b)| {
            let on = [1, -1].map(|sign| [a, b].map(|x| &step * IBig::from(x * sign)));
            let on = on.map(|[i, j]| (at.0, &at.1 + i, &at.2 + j));
            on.iter().filter(|next| self.inside(next)).map(|on| length(less(self.place(on), here))).fold(0.0, f64::max)
        });
        let long: Vec<f64> = long.filter(|&x| x > 0.0).collect();
        long.iter().product::<f64>().powf(1.0 / long.len().max(1) as f64)
    }

    /// ... and how big one is across its longest side: by a corner on an open edge a tile may be thousands of times
    /// longer than that along the edge, and a level is drawn as far as its bars are wide enough to be seen
    pub fn across(&self, at: &Spot, cells: f64) -> f64 {
        let step = whole(cells * (FINE as f64).exp2());
        let here = self.place(at);
        // (two of its sides, each whichever way stays on the face: from a triangle's second or third corner its third
        // is one of them)
        let ways = [(1, 0), (0, 1), (1, -1)];
        let sides = ways[..if self.map.mesh.sides(at.0) == 3 { 3 } else { 2 }].iter().filter_map(|&(a, b)| {
            let on =
                [1, -1].map(|sign| (at.0, &at.1 + &step * IBig::from(a * sign), &at.2 + &step * IBig::from(b * sign)));
            on.iter().find(|next| self.inside(next)).map(|on| less(self.place(on), here))
        });
        let [a, b, ..] = sides.collect::<Vec<V3>>()[..] else { return self.tile(at, cells) };
        let area = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        length(area) / length(a).max(length(b)).max(length(less(a, b)))
    }

    /// The point itself, and the nearest to `from` in every face: down along its tangents again and again, till the
    /// lattice has no nearer one there, from the nearest of a grid of its points. From others of them too, no nearer each
    /// other than STARTS_APART, where they're about as near as the nearest of all the faces': a bent face comes near a
    /// point more than once. (From its middle alone this search ended in the farther dip, and a right answer was told as
    /// wrong: a random place's, 27 December 2026)
    pub fn all(&self, at: &Spot, from: V3) -> Vec<Spot> {
        let chart = self.map.chart();
        let on = |start: Spot| {
            let (f, mut spot) = (start.0, start);
            let mut off = f64::INFINITY;
            for _ in 0..60 {
                let r = less(from, self.place(&spot));
                if !(length(r) < off) {
                    break;
                }
                off = length(r);
                let [u, v] = [&spot.1, &spot.2].map(|x| quotient(x, &self.m));
                let found = self.map.asked(|| chart.derivatives(&[f as i64], &[u], &[v])).unwrap();
                let [ju, jv] = [0, 1].map(|k| [0, 1, 2].map(|c| found[k][c]));
                // Of the ways down: along both, or along a side it's on
                let (a, b, c) = (dot(ju, ju), dot(ju, jv), dot(jv, jv));
                let (p, q) = (dot(ju, r), dot(jv, r));
                let slant = less(ju, jv);
                let along = dot(slant, r) / dot(slant, slant);
                let steps = [
                    [(c * p - b * q) / (a * c - b * b), (a * q - b * p) / (a * c - b * b)],
                    [p / a, 0.0],
                    [0.0, q / c],
                    [along, -along],
                ];
                let to = |[x, y]: [f64; 2]| {
                    let by = |x: f64| whole(x * (FINE as f64).exp2());
                    self.clipped((f, &spot.1 + by(x), &spot.2 + by(y)))
                };
                let next = steps.into_iter().filter(|s| s.iter().all(|x| x.is_finite())).map(to);
                let next = next.map(|s| (length(less(self.place(&s), from)), s)).min_by(|x, y| x.0.total_cmp(&y.0));
                match next {
                    Some((there, next)) if there < off => spot = next,
                    _ => break,
                }
            }
            spot
        };
        let mut found = vec![at.clone()];
        for start in self.starts(from) {
            let end = on(start);
            if !found.contains(&end) {
                found.push(end);
            }
        }
        found
    }

    /// Where [`Plain::all`] goes down from: of a grid of every face's points the nearest, and those about as near as the
    /// nearest of all that are some way from it
    fn starts(&self, from: V3) -> Vec<Spot> {
        let (chart, w) = (self.map.chart(), self.world);
        // (in floats, in the mesh's own units: they only say where to begin)
        let points = |f: usize, uv: &[[f64; 2]]| {
            let [u, v] = [0, 1].map(|k| uv.iter().map(|uv| uv[k]).collect::<Vec<f64>>());
            self.map.asked(|| chart.points(&vec![f as i64; uv.len()], &u, &v)).unwrap()
        };
        let anchor = points(w.face, &[[&w.u, &w.v].map(|x| quotient(x, &w.n))])[0];
        let p = add(anchor, times(from, quotient(&IBig::ONE, &w.n)));
        // Each face's grid, row by row (a triangle's rows end on its long side, again and again): how far off its points
        // are, and how far apart two of them beside each other at most
        let on = |f: usize, i: usize, j: usize| [i, if self.map.mesh.sides(f) == 3 { j.min(GRID - i) } else { j }];
        let all = || (0..=GRID).flat_map(|i| (0..=GRID).map(move |j| (i, j)));
        let grids: Vec<(Vec<f64>, f64)> = (0..self.map.mesh.len())
            .map(|f| {
                let uv: Vec<[f64; 2]> = all().map(|(i, j)| on(f, i, j).map(|x| x as f64 / GRID as f64)).collect();
                let places = points(f, &uv);
                let at = |i: usize, j: usize| places[i.min(GRID) * (GRID + 1) + j.min(GRID)];
                let steps = all().flat_map(|(i, j)| [(i + 1, j), (i, j + 1)].map(|to| less(at(to.0, to.1), at(i, j))));
                let widest = steps.map(length).fold(0.0, f64::max);
                (places.iter().map(|&x| length(less(x, p))).collect(), widest)
            })
            .collect();
        let nearest = grids.iter().flat_map(|grid| &grid.0).copied().fold(f64::INFINITY, f64::min);
        let mut starts = Vec::new();
        for (f, (off, widest)) in grids.iter().enumerate() {
            let mut by_off: Vec<(f64, [usize; 2])> = off.iter().copied().zip(all().map(|(i, j)| on(f, i, j))).collect();
            by_off.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut taken: Vec<[usize; 2]> = Vec::new();
            for (off, at) in by_off {
                let apart = |b: &[usize; 2]| at[0].abs_diff(b[0]).max(at[1].abs_diff(b[1])) >= STARTS_APART;
                let near = off <= nearest + 2.0 * widest && taken.len() < STARTS;
                if taken.is_empty() || near && taken.iter().all(apart) {
                    taken.push(at);
                    let [i, j] = at.map(|x| &self.m * IBig::from(x) / IBig::from(GRID));
                    starts.push((f, i, j));
                }
            }
        }
        starts
    }

    /// The nearest point to one, from the point below it was said to have: from the nearest two of rings of points round
    /// that in each face round it, in ever smaller steps downhill
    pub fn nearest(&self, p: V3, foot: &Spot, bases: &[Spot]) -> (f64, Spot) {
        let far = |s: &Spot| length(less(self.place(s), p));
        let height = far(foot);
        let mut best = (height, foot.clone());
        for base in bases {
            let off = far(base);
            if off < best.0 {
                best = (off, base.clone());
            }
            if off > 300.0 * height {
                continue;
            }
            let steps = self.steps(base);
            let mut starts = vec![(off, 0.1 * height, base.clone())];
            for ring in -2..=6 {
                let r = height * 2f64.powi(ring);
                for turn in 0..8 {
                    let (s, c) = (turn as f64 * std::f64::consts::TAU / 8.0).sin_cos();
                    let to = |x: f64, step: f64| whole(x * r / step * (FINE as f64).exp2());
                    let spot = (base.0, &base.1 + to(c, steps[0]), &base.2 + to(s, steps[1]));
                    let spot = self.clipped(spot);
                    starts.push((far(&spot), 0.5 * r, spot));
                }
            }
            starts.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (off, r, spot) in starts.into_iter().take(2) {
                let found = self.walked(p, spot, off, r, steps);
                if found.0 < best.0 {
                    best = found;
                }
            }
        }
        best
    }

    /// The nearest point to one from a point on: the best of eight ways at a time, half as far once none is nearer
    pub fn walked(&self, p: V3, mut at: Spot, mut off: f64, mut r: f64, steps: [f64; 2]) -> (f64, Spot) {
        let least = 1e-4 * off;
        let mut rounds = 0;
        while r > least && rounds < 200 {
            rounds += 1;
            let mut better = None;
            for turn in 0..8 {
                let (s, c) = (turn as f64 * std::f64::consts::TAU / 8.0).sin_cos();
                let to = |x: f64, step: f64| whole(x * r / step * (FINE as f64).exp2());
                let spot = self.clipped((at.0, &at.1 + to(c, steps[0]), &at.2 + to(s, steps[1])));
                let there = length(less(self.place(&spot), p));
                if there < off * (1.0 - 1e-9) {
                    (off, better) = (there, Some(spot));
                }
            }
            match better {
                Some(spot) => at = spot,
                None => r *= 0.5,
            }
        }
        (off, at)
    }
}

/// The exact place of a point below: of the world's lattice made finer by `bits`
pub fn exact(world: &World, found: &Below, bits: usize) -> (Spot, IBig) {
    let of = |base: &IBig, d: f64| {
        let (over, halvings) = integer_ratio(d).unwrap();
        (base << bits) + ((over << bits) >> halvings)
    };
    ((found.face, of(&found.base.0, found.d[0]), of(&found.base.1, found.d[1])), &world.n << bits)
}
