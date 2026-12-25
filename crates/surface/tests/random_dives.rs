//! Random short dives over odd shapes (the whole code's review of 25 December 2026, change A): each seed makes a shape
//! (known ones, sheets, fans, prisms and lumps of boxes with faces missing, some of them stretched and shaken), a flat
//! or a smooth map on it, and a start over one of its corners, its sides or its faces' insides, up to 130 levels down;
//! then a drone goes 20 frames up, down and sideways over it as a host flies it, and after every frame:
//!
//! - the world's loops and recenters have kept the drone over the same point of the surface;
//! - the point below is on the surface where it's said to be, and no other point round there is nearer to the drone,
//!   by a search of its own ([`Plain`]) that knows nothing of the engine's;
//! - every level drawn holds the ground it's needed for, and random bars of it, their places worked out exactly, are in
//!   its mesh.
//!
//! `DIVES="600 on from 100"` makes 600 dives from seed 100 on (200 from 0 on without it), and a failed one says its
//! seed. What isn't looked at, for a fault known, says so and names it in TODO.md.

mod common;

use common::{
    Dice, Gap, Joined, Mesh, V3, cells, cube, fan, house, icosahedron, length, less, octahedron, prism, regular, sheet,
};
use dashu::base::BitTest;
use dashu::integer::IBig;
use eternal_return_engine::below::{Below, World, below};
use eternal_return_engine::chart::Chart;
use eternal_return_engine::numbers::{integer_ratio, quotient};
use eternal_return_surface::floor::Look;
use eternal_return_surface::flown::{Ask, Flown};
use eternal_return_surface::laid::Laid;
use eternal_return_surface::{Surface, world_text};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Lattice points the plain search looks at are this many halvings finer than the world's
const FINE: usize = 40;
/// Up to so many cells across a face (bits) the plain search looks in floats; with an open edge, or quads beside
/// triangles, anywhere on a smooth map only so many (they stop short of a corner there, sooner than the exact points)
const FLOATS: [usize; 2] = [24, 16];

/// Down to this level a drone is about as high as the whole map's folds and curves are wide
const TOP: i64 = 6;

fn add(a: V3, b: V3) -> V3 {
    [0, 1, 2].map(|k| a[k] + b[k])
}
fn times(a: V3, by: f64) -> V3 {
    a.map(|x| x * by)
}
fn dot(a: V3, b: V3) -> f64 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

fn whole(x: f64) -> IBig {
    IBig::try_from(x.round()).unwrap_or(IBig::ZERO)
}

/// 0..1, half the time a multiple of a quarter
fn part(dice: &mut Dice) -> f64 {
    if dice.roll() < 0.5 { dice.below(5) as f64 / 4.0 } else { dice.roll() }
}

/// One to five boxes side by side, their sides quads or triangles, some of them with a few faces missing
fn lump(dice: &mut Dice) -> Mesh {
    let (n, triangles, holes) =
        (1 + dice.below(5), dice.roll() < 0.5, if dice.roll() < 0.4 { 1 + dice.below(3) } else { 0 });
    let mut boxes = BTreeSet::from([[0i64; 3]]);
    while boxes.len() < n {
        let mut next = *boxes.iter().nth(dice.below(boxes.len())).unwrap();
        next[dice.below(3)] += if dice.roll() < 0.5 { 1 } else { -1 };
        boxes.insert(next);
    }
    let mut points: BTreeMap<[i64; 3], usize> = BTreeMap::new();
    let mut faces = Vec::new();
    for at in &boxes {
        for (axis, side) in (0..3).flat_map(|axis| [(axis, 0), (axis, 1)]) {
            let mut beside = *at;
            beside[axis] += 2 * side - 1;
            if boxes.contains(&beside) {
                continue;
            }
            let mut face: Vec<usize> = [(0, 0), (1, 0), (1, 1), (0, 1)]
                .map(|(x, y)| {
                    let mut p = *at;
                    p[axis] += side;
                    p[(axis + 1) % 3] += x;
                    p[(axis + 2) % 3] += y;
                    let next = points.len();
                    *points.entry(p).or_insert(next)
                })
                .to_vec();
            if side == 0 {
                face.reverse();
            }
            face.rotate_left(dice.below(4));
            if triangles {
                faces.extend([vec![face[0], face[1], face[2]], vec![face[0], face[2], face[3]]]);
            } else {
                faces.push(face);
            }
        }
    }
    for _ in 0..holes {
        if faces.len() > 3 {
            faces.remove(dice.below(faces.len()));
        }
    }
    let mut places = vec![[0.0; 3]; points.len()];
    points.iter().for_each(|(at, &k)| places[k] = at.map(|x| x as f64));
    (places, faces)
}

/// A shape and its name, stretched or not, its points shaken out of place or not
fn shape(dice: &mut Dice) -> (String, Mesh) {
    let (name, mut mesh) = match dice.below(10) {
        0 => ("cube".into(), cube()),
        1 => ("octahedron".into(), octahedron()),
        2 => ("icosahedron".into(), icosahedron()),
        3 => ("house".into(), house()),
        4 => {
            let n = 1 + dice.below(4);
            (format!("sheet {n}"), sheet(n))
        }
        5 | 6 => {
            let (n, half) = (3 + dice.below(6), dice.roll() < 0.4);
            (format!("fan {n} {half}"), fan(n, half))
        }
        7 => {
            let (n, open) = (3 + dice.below(2), dice.roll() < 0.4);
            (format!("prism {n} {open}"), prism(&regular(n), open))
        }
        _ => ("lump".into(), lump(dice)),
    };
    // Bent and stretched
    let mut name: String = name;
    if dice.roll() < 0.5 {
        let stretch = [0, 1, 2].map(|_| [1.0, 1.0, 0.25, 0.5, 2.0, 4.0][dice.below(6)]);
        name += &format!(" stretched {stretch:?}");
        mesh.0.iter_mut().for_each(|p| *p = [0, 1, 2].map(|k| p[k] * stretch[k]));
    }
    if dice.roll() < 0.4 {
        name += " shaken";
        mesh.0.iter_mut().for_each(|p| *p = p.map(|x| (x + 0.25 * (dice.roll() - 0.5)) as f32 as f64));
    }
    (name, mesh)
}

/// A shape's map, flat or smooth, split in two a level or in three; every fifth seed's with some of the shape's faces
/// turned inside out (by dice of its own: the other seeds are the dives they were before that)
fn map(dice: &mut Dice, seed: u64) -> (String, Surface) {
    let mut turns = (seed % 5 == 0).then(|| Dice::new(!seed));
    loop {
        let (mut name, mut mesh) = shape(dice);
        if let Some(turns) = &mut turns {
            name += " turned";
            let share = [0.1, 0.5][turns.below(2)];
            mesh.1.iter_mut().filter(|_| turns.roll() < share).for_each(|face| face.reverse());
        }
        let sides = |n: usize| mesh.1.iter().any(|f| f.len() == n);
        let smooth = dice.roll() < 0.5;
        let chart = match (smooth, sides(4), sides(3)) {
            (false, ..) => "bilinear",
            (_, true, true) => "stam_loop",
            (_, true, false) => "catmull_clark",
            _ => "loop",
        };
        let k = if chart == "bilinear" && dice.roll() < 0.3 { 3 } else { 2 };
        let first = mesh.1[0][0];
        if let Ok(map) = Surface::completed(cells(&mesh, chart, &format!("0 0 {first:x} 0 0"), k)) {
            return (format!("{name}, {chart} {k}"), map);
        }
    }
}

/// A narrow gap's map, and a start inside it: over either wall, so many levels down, the walls so many cells apart there
fn gap(dice: &mut Dice) -> (String, Surface, Begin) {
    let joined = [Joined::Wedge, Joined::Bottle, Joined::Case][dice.below(3)];
    let (smooth, triangles) = (dice.roll() < 0.4, dice.roll() < 0.4);
    let depth = [2, 3, 5, 8, 14, 20, 27, 33, 60, 130][dice.below(if smooth { 7 } else { 10 })];
    let wide = [1.5, 3.0, 8.0, 20.0][dice.below(4)];
    let gap = Gap { joined, smooth, triangles, rule: None, depth, wide };
    let (right, uv) = (dice.below(2) == 1, [0.3 + 0.1 * dice.roll(), 0.25 + 0.35 * dice.roll()]);
    let (map, face, uv) = gap.made(right, uv);
    let text = map.text.clone();
    let (sides, chart) = (if triangles { 3 } else { 4 }, if smooth { "smooth" } else { "flat" });
    let name = format!("{joined:?} {wide} cells wide of {sides} sides, {chart}");
    (name, map, (text, face, uv, format!("inside, {depth} down")))
}

type Spot = (usize, IBig, IBig);
/// Where a dive begins ([`start`])
type Begin = (String, usize, [f64; 2], String);

/// Whether a map is a smooth one with an open edge, or with quads beside triangles, somewhere
fn edged(map: &Surface) -> bool {
    let mesh = &map.mesh;
    let edge = |f: usize, s: usize| mesh.across(f, s).is_none_or(|g| mesh.sides(g) != mesh.sides(f));
    matches!(map.chart(), Chart::Smooth(_)) && (0..mesh.len()).any(|f| (0..mesh.sides(f)).any(|s| edge(f, s)))
}

/// The surface round a point, looked at plainly: exact lattice points of every face round it
struct Plain<'a> {
    map: &'a Surface,
    world: &'a World,
    m: IBig,
    /// Whether the map is a smooth one with an open edge, or with quads beside triangles, somewhere
    edged: bool,
}

impl Plain<'_> {
    fn place(&self, (f, i, j): &Spot) -> V3 {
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

    fn inside(&self, (f, i, j): &Spot) -> bool {
        let on = |x: &IBig| *x >= IBig::ZERO && *x <= self.m;
        on(i) && on(j) && (self.map.mesh.sides(*f) == 4 || i + j <= self.m)
    }

    fn clipped(&self, (f, i, j): Spot) -> Spot {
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
    fn round(&self, at: &Spot) -> Vec<Spot> {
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
    fn steps(&self, at: &Spot) -> [f64; 2] {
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

    /// How big a tile so many cells long each way is, from a point on
    fn tile(&self, at: &Spot, cells: f64) -> f64 {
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

    /// The point itself, and the nearest to it in every other face: down along its tangents again and again, till the
    /// lattice has no nearer one there
    fn all(&self, at: &Spot, from: V3) -> Vec<Spot> {
        let chart = self.map.chart();
        let on = |f: usize| {
            let mut spot = self.clipped((f, &self.m / IBig::from(3), &self.m / IBig::from(3)));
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
        found.extend((0..self.map.mesh.len()).filter(|f| *f != at.0).map(on));
        found
    }

    /// The nearest point to one, from the point below it was said to have: from the nearest two of rings of points round
    /// that in each face round it, in ever smaller steps downhill
    fn nearest(&self, p: V3, foot: &Spot) -> (f64, Spot) {
        let far = |s: &Spot| length(less(self.place(s), p));
        let height = far(foot);
        let mut best = (height, foot.clone());
        for base in self.round(foot) {
            let off = far(&base);
            if off < best.0 {
                best = (off, base.clone());
            }
            if off > 300.0 * height {
                continue;
            }
            let steps = self.steps(&base);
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
    fn walked(&self, p: V3, mut at: Spot, mut off: f64, mut r: f64, steps: [f64; 2]) -> (f64, Spot) {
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
fn exact(world: &World, found: &Below, bits: usize) -> (Spot, IBig) {
    let of = |base: &IBig, d: f64| {
        let (over, halvings) = integer_ratio(d).unwrap();
        (base << bits) + ((over << bits) >> halvings)
    };
    ((found.face, of(&found.base.0, found.d[0]), of(&found.base.1, found.d[1])), &world.n << bits)
}

/// What of the floor is to be seen, few levels of it: they're all built at every frame
fn look(dice: &mut Dice) -> Look {
    Look {
        focal: 20.0,
        half_width: 0.05,
        outline: 0.2,
        radius: [2.0, 4.0, 8.0][dice.below(3)],
        min_bar_px: [2.0, 4.0, 8.0][dice.below(3)],
        fade: vec![1.5, 3.0],
    }
}

/// A drone over a map, and what a host keeps of it from frame to frame
struct Host {
    map: Arc<Surface>,
    flown: Flown,
    text: String,
    at: V3,
    look: Look,
    view: f64,
    now: f64,
    first: bool,
    levels: BTreeMap<i64, Laid>,
    places: Vec<(i64, V3, f64)>,
    /// Whether it's in a [`gap`]
    gap: bool,
}

impl Host {
    fn depth(&self) -> i64 {
        self.text.split(' ').next().unwrap().parse().unwrap()
    }

    fn height(&mut self) -> Result<f64, String> {
        Ok(length(self.flown.way_down(&self.text, self.at)?))
    }

    /// The world looped and recentered till the drone is 0.5 to 1 high, as a host does
    fn looped(&mut self) -> Result<(), String> {
        let k = self.map.k as f64;
        for _ in 0..2000 {
            let height = self.height()?;
            if !height.is_finite() {
                return Err(format!("a height of {height}"));
            }
            if height < 1.0 / k {
                let text = self.flown.dived(&self.text, 1)?;
                self.moved(text, [0.0; 3], k)?;
            } else if height >= 1.0 && self.depth() > 0 {
                let (text, step) = self.flown.climbed(&self.text, 1, self.at)?;
                self.moved(text, step, 1.0 / k)?;
            } else {
                break;
            }
        }
        if let Some((text, step)) = self.flown.recentered(&self.text, self.at)? {
            self.moved(text, step, 1.0)?;
        }
        Ok(())
    }

    /// Another world taken: the drone over the same point of the surface, as high
    fn moved(&mut self, text: String, step: V3, grow: f64) -> Result<(), String> {
        let (_, was) = self.flown.world(&self.text)?;
        let (_, world) = self.flown.world(&text)?;
        let height = grow * self.height()?;
        let at = times(less(self.at, step), grow);
        let chart = self.map.chart();
        let say = |e| format!("{e:?}");
        let foot =
            self.map.asked(|| below(&self.map.mesh, &chart, &self.map.search, &was, self.at, None)).map_err(say)?;
        // (as exactly as check() has it told, before and after)
        let (spot, m) = exact(&was, &foot, FINE);
        let room = 2.0 * grow * self.room(&Plain { map: &self.map, world: &was, m, edged: edged(&self.map) }, &spot);
        let ((f, i, j), m) = exact(&was, &foot, 60);
        let place = self.map.asked(|| world.offset_at(&chart, f, &i, &j, &m)).map_err(say)?;
        let want = times(less(foot.foot, step), grow);
        let (off, far) = (length(less(place, want)), length(want) + length(times(step, grow)) + length(less(at, want)));
        let from = std::mem::replace(&mut self.text, text);
        self.at = at;
        if !(off <= self.sure() * 10.0 * far + room) {
            return Err(format!("moved from {from}: the point below {off} off, {far} away"));
        }
        let now = self.height()?;
        // (lower is another part of the map come to: a search from the last foot goes no further than the faces beside it)
        // (... nor does the walk from the anchor's point: near the top a fold it sees from one world it may not from
        // another. TODO.md, "The point below too far, high over a map")
        if now / height > 1.06 && self.depth() > TOP {
            return Err(format!("moved from {from}: {now} high for {height}"));
        }
        Ok(())
    }

    /// A frame: what's drawn of the floor brought up to where the drone is, all of it built at once
    fn tick(&mut self) -> Result<(), String> {
        self.now += 1.0 / 60.0;
        let ask = Ask {
            text: &self.text,
            camera: self.at,
            view: self.view,
            window: 1.25,
            cells: 4.0,
            look: Some(&self.look),
            now: self.now,
            first: self.first,
            workers: false,
            budget: 60.0,
        };
        self.first = false;
        let tick = self.flown.tick(&ask)?;
        let drawn = tick.levels.unwrap();
        for d in drawn.freed {
            self.levels.remove(&d);
        }
        for (d, _, laid) in drawn.written {
            match laid {
                Some(laid) => self.levels.insert(d, laid),
                None => self.levels.remove(&d),
            };
        }
        self.places = drawn.places;
        Ok(())
    }

    /// What has to hold after every frame (the file's head)
    fn check(&mut self, dice: &mut Dice) -> Result<(), String> {
        let map = self.map.clone();
        let (depth, world) = self.flown.world(&self.text)?;
        let chart = map.chart();
        let height = self.height()?;
        let found =
            map.asked(|| below(&map.mesh, &chart, &map.search, &world, self.at, None)).map_err(|e| format!("{e:?}"))?;
        // The point below is where it's said to be
        let (spot, m) = exact(&world, &found, FINE);
        let plain = Plain { map: &map, world: &world, m, edged: edged(&map) };
        let off = length(less(plain.place(&spot), found.foot));
        if !(off <= self.sure() * (height + length(found.foot)) + self.room(&plain, &spot)) {
            return Err(format!("OFF the point below is {off} off the surface, {height} down"));
        }
        let own = length(less(found.foot, self.at));
        // ... and the nearest there is
        let (nearest, there) = plain.nearest(self.at, &spot);
        // (not high over a smooth map, where the drone is about as high as the surface curves: no face that only shares a
        // corner is looked at there, nor one again: TODO.md, "The point below too far, high over a map")
        let smooth = matches!(chart, Chart::Smooth(_));
        if !(smooth && depth <= TOP) && own > nearest * if smooth { 1.02 } else { 1.003 } + 1e-9 {
            return Err(format!(
                "FAR {own} down (x{:.3}) on face {} at {:?}, {nearest} on {}",
                own / nearest,
                spot.0,
                found.d,
                there.0
            ));
        }
        // (within six levels of the top another of the map's folds may be nearer yet, if the last frame's foot was on it:
        // the search come to fresh looks no further than round the anchor's point. The levels are drawn over that fold
        // then, and there's nothing here to hold them to)
        let another = height < nearest * 0.99 - 1e-9;
        if height > own.max(nearest) * 1.055 + 1e-9 || another && depth > TOP {
            return Err(format!("FLOWN {height} down, {own} come to fresh, {nearest} at the nearest"));
        }
        if another {
            return Ok(());
        }
        // The levels: what's to be seen of each is there
        let k = map.k as f64;
        let sight = 1.25 * self.view;
        // (the faces there: all of them where that's soon looked at, or it's a gap)
        let bases = if depth <= 5 || self.gap { plain.all(&spot, self.at) } else { plain.round(&spot) };
        // (they're round the frames' own foot, which between two walls as near as each other may be on the other one)
        let foot = add(self.at, self.flown.way_down(&self.text, self.at)?);
        let drawn: Vec<(i64, V3, f64)> = self.places.clone();
        for (d, middle, scale) in drawn {
            let cells = k.powf((depth - d) as f64);
            let tile = plain.tile(&spot, cells);
            let window = scale * self.flown.levels.window(d).ok_or("a level placed and not drawn")?;
            // (a level's tiles are measured by the whole map's: on a stretched face they may be a few times these, and by
            // a corner of many faces many times: TODO.md, "The floor's pattern too coarse straight over a smooth map's
            // corner of many faces")
            let reach = sight.min(self.look.radius * tile.min(2.0 * map.rho * cells));
            let away = length(less(middle, foot));
            if away + 0.4 * reach.min(window) > window || window < 0.15 * reach {
                return Err(format!(
                    "SHORT level {d} (tiles {tile:.3}) holds {window:.3} of {reach:.3}, {away:.3} away"
                ));
            }
            let reach = 0.98 * window;
            let near: Vec<&Spot> = bases.iter().filter(|b| length(less(plain.place(b), middle)) <= reach).collect();
            for _ in 0..if near.is_empty() { 0 } else { 4 } {
                let base = near[dice.below(near.len())];
                let steps = plain.steps(base);
                let (r, turn) = (reach * dice.roll(), dice.roll() * std::f64::consts::TAU);
                let to = |x: f64, step: f64| whole(x * r / step * (FINE as f64).exp2());
                let spot =
                    plain.clipped((base.0, &base.1 + to(turn.cos(), steps[0]), &base.2 + to(turn.sin(), steps[1])));
                let Some((q, bar)) = self.bar_at(&plain, &spot, d, dice) else { continue };
                // (a bar that comes into the window by no more than a 25th of it may be left out: bars.rs's IN_WINDOW)
                if length(less(q, middle)) > 0.95 * window {
                    continue;
                }
                let near = self.levels.get(&d).map_or(f64::INFINITY, |laid| nearest_polygon(laid, middle, scale, q));
                let away = length(less(q, self.at));
                if !(near <= 0.04 * away + 0.01 * tile) {
                    return Err(format!(
                        "BAR level {d} (tiles {tile:.3}, height {height:.3}, reach {reach:.3}): a bar on face {} {:.3} from the foot on {}, {bar:?} isn't there: {near} off",
                        spot.0,
                        length(less(q, found.foot)),
                        found.face
                    ));
                }
            }
        }
        Ok(())
    }

    /// How exactly the point below is told, a share of how far things are
    fn sure(&self) -> f64 {
        match self.map.chart() {
            Chart::Smooth(_) => 1e-4,
            Chart::Flat(_) => 1e-6,
        }
    }

    /// ... and on a smooth map a share of a cell more: by a corner of many faces a cell is a great many units
    fn room(&self, plain: &Plain, spot: &Spot) -> f64 {
        if matches!(self.map.chart(), Chart::Smooth(_)) { plain.tile(spot, 1e-5) } else { 0.0 }
    }

    /// A point of one of the bars of level d's cell a point is in, anywhere along it, and which bar it is
    fn bar_at(&self, plain: &Plain, (f, i, j): &Spot, d: i64, dice: &mut Dice) -> Option<(V3, (i64, usize))> {
        let across = IBig::from(self.map.k).pow(usize::try_from(d).ok()?);
        let cell = |x: &IBig| ((x * &across) / &plain.m).min(&across - IBig::ONE);
        let (a, b) = (cell(i), cell(j));
        let rest = |x: &IBig, c: &IBig| x * &across - c * &plain.m;
        let kind = if self.map.mesh.sides(*f) == 4 {
            0
        } else if &a + &b >= across {
            return None;
        } else if rest(i, &a) + rest(j, &b) < plain.m {
            1
        } else {
            2
        };
        let bars = self.map.cores.as_ref().unwrap_or(&self.map.outlined).iter().find(|bars| bars.kind == kind)?;
        if bars.counts.is_empty() {
            return None;
        }
        let bar = dice.below(bars.counts.len());
        let count = bars.counts[bar] as usize;
        let corners: Vec<&[f64]> = bars.polygons[2 * bar * bars.width..][..2 * count].chunks(2).collect();
        let place = |at: [f64; 2]| {
            let [x, y] = [(&a, at[0]), (&b, at[1])].map(|(c, x)| (c << 30) + whole(x * (1u64 << 30) as f64));
            let found = self.map.asked(|| plain.world.offset_at(&self.map.chart(), *f, &x, &y, &(&across << 30)));
            found.unwrap()
        };
        // (from its middle toward a point of one of its sides: never right on its rim)
        let middle = [0, 1].map(|k| corners.iter().map(|c| c[k]).sum::<f64>() / count as f64);
        let (side, along, out) = (dice.below(count), dice.roll(), 0.98 * dice.roll().sqrt());
        let rim = [0, 1].map(|k| corners[side][k] + along * (corners[(side + 1) % count][k] - corners[side][k]));
        let q = place([0, 1].map(|k| middle[k] + out * (rim[k] - middle[k])));
        Some((q, (kind, bar)))
    }
}

/// Which of its face's sides a point is on (as Mesh::across() counts them)
fn sides_at(sides: usize, i: &IBig, j: &IBig, n: &IBig) -> Vec<usize> {
    let on = if sides == 4 {
        vec![*j == IBig::ZERO, i == n, j == n, *i == IBig::ZERO]
    } else {
        vec![*j == IBig::ZERO, &(i + j) == n, *i == IBig::ZERO]
    };
    (0..sides).filter(|&s| on[s]).collect()
}

/// How far a point is from a level's mesh, drawn at a place and a scale
fn nearest_polygon(laid: &Laid, middle: V3, scale: f64, q: V3) -> f64 {
    // (in the mesh's own units)
    let q = times(less(q, middle), 1.0 / scale);
    let point = |v: i32| [0, 1, 2].map(|k| laid.vertices[3 * v as usize + k] as f64);
    let mut best = f64::INFINITY;
    for (n, &start) in laid.face_starts.iter().enumerate() {
        let end = laid.face_starts.get(n + 1).map_or(laid.corner_verts.len(), |&end| end as usize);
        let corners: Vec<V3> = laid.corner_verts[start as usize..end].iter().map(|&v| point(v)).collect();
        for k in 2..corners.len() {
            best = best.min(off_triangle(q, corners[0], corners[k - 1], corners[k]));
        }
    }
    best * scale
}

/// How far a point is from a triangle
fn off_triangle(p: V3, a: V3, b: V3, c: V3) -> f64 {
    let (ab, ac, ap) = (less(b, a), less(c, a), less(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let (aa, bb, cc) = (dot(ab, ab), dot(ac, ac), dot(ab, ac));
    let den = aa * bb - cc * cc;
    if den > 0.0 {
        let (v, w) = ((bb * d1 - cc * d2) / den, (aa * d2 - cc * d1) / den);
        if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
            return length(less(ap, add(times(ab, v), times(ac, w))));
        }
    }
    let segment = |a: V3, b: V3| {
        let (ab, ap) = (less(b, a), less(p, a));
        let t = if dot(ab, ab) > 0.0 { (dot(ab, ap) / dot(ab, ab)).clamp(0.0, 1.0) } else { 0.0 };
        length(less(ap, times(ab, t)))
    };
    segment(a, b).min(segment(b, c)).min(segment(c, a))
}

/// A place to begin: a text, the point's face and place in it, and what it is. On a smooth map no more than 5 levels down
/// by a corner with an open edge, or where quads meet triangles: deep down there levels are chosen far too fine (TODO.md,
/// "Levels far too fine by a smooth map's corner on an open edge")
fn start(map: &Surface, dice: &mut Dice) -> Begin {
    let depth = [0, 1, 2, 5, 10, 20, 27, 33, 40, 60, 130][dice.below(11)];
    let n = IBig::from(map.k).pow(depth);
    let f = dice.below(map.mesh.len());
    let share = |x: f64| (&n * whole(x * 1e15)) / whole(1e15);
    let near = |dice: &mut Dice| IBig::from(dice.below(4)).min(n.clone());
    let sides = map.mesh.sides(f);
    let (mut i, mut j, what) = match dice.below(5) {
        0 => (IBig::ZERO, IBig::ZERO, "a corner"),
        1 => (near(dice), near(dice), "by a corner"),
        2 => (share(part(dice)), IBig::ZERO, "a side"),
        3 => (share(part(dice)), near(dice), "by a side"),
        _ => (share(part(dice)), share(part(dice)), "inside"),
    };
    if sides == 3 && &i + &j > n {
        (i, j) = (&n - i, &n - j);
    }
    // (any of its corners and sides)
    for _ in 0..dice.below(sides) {
        (i, j) = if sides == 4 { (&n - j, i) } else { (&n - &i - &j, i) };
    }
    if depth > 5 && matches!(map.chart(), Chart::Smooth(_)) && by_borders_corner(&map.mesh, f, [&i, &j], &n) {
        return start(map, dice);
    }
    let float = |x: &IBig| (x * whole(1e9) / &n).to_string().parse::<f64>().unwrap() / 1e9;
    let uv = [float(&i), float(&j)];
    (world_text(depth as i64, &map.mesh.key(f, &i, &j, &n)), f, uv, format!("{what}, {depth} down"))
}

/// Whether a point is within a few cells of a corner with an open edge or where quads meet triangles
fn by_borders_corner(mesh: &eternal_return_engine::mesh::Mesh, f: usize, [i, j]: [&IBig; 2], n: &IBig) -> bool {
    let few = IBig::from(8);
    let snapped = |x: &IBig| {
        if *x < few {
            IBig::ZERO
        } else if n - x < few {
            n.clone()
        } else {
            x.clone()
        }
    };
    let (i, mut j) = (snapped(i), snapped(j));
    if mesh.sides(f) == 3 && n - &i - &j < few {
        j = n - &i;
    }
    if ![&i, &j].iter().all(|x| **x == IBig::ZERO || *x == n) {
        return false;
    }
    let border = |g: usize, s: usize| mesh.across(g, s).is_none_or(|h| mesh.sides(h) != mesh.sides(g));
    let faces = mesh.params(&mesh.key(f, &i, &j, n), n);
    faces.iter().any(|(g, a, b)| sides_at(mesh.sides(*g), a, b, n).into_iter().any(|s| border(*g, s)))
}

/// One dive, all a seed's own: why it failed, if it did. Every tenth is in a gap
fn dive(seed: u64, ticks: usize) -> Result<(), String> {
    let mut dice = Dice::new(seed + 1);
    let dice = &mut dice;
    let (name, map, (text, f, uv, what)) = if seed % 10 == 9 {
        gap(dice)
    } else {
        let (name, map) = map(dice, seed);
        let begin = start(&map, dice);
        (name, map, begin)
    };
    let map = Arc::new(map);
    // (a little into the face)
    let middle = if map.mesh.sides(f) == 3 { 1.0 / 3.0 } else { 0.5 };
    let [u, v] = uv.map(|x| x + 1e-6 * (middle - x));
    let normal = map.asked(|| map.chart().normals(&[f as i64], &[u], &[v])).unwrap()[0];
    let any = |dice: &mut Dice| [0, 1, 2].map(|_| 2.0 * dice.roll() - 1.0);
    let way = match dice.below(4) {
        0 => normal,
        1 => add(normal, times(any(dice), 0.5)),
        2 => add(normal, any(dice)),
        _ => any(dice),
    };
    let at = times(way, 0.8 / length(way));
    let look = look(dice);
    let view = [3.0, 6.0, 12.0][dice.below(3)];
    let mut host = Host {
        flown: Flown::new(map.clone()),
        map,
        text,
        at,
        look,
        view,
        now: 0.0,
        first: true,
        levels: BTreeMap::new(),
        places: Vec::new(),
        gap: seed % 10 == 9,
    };
    let said = |host: &Host, tick: usize, why: String| {
        format!("seed {seed}, tick {tick}: {name}, {what}; {} at {:?}: {why}", host.text, host.at)
    };
    // (over a fold it may begin on another face, or through it: a drone on the surface is another test's, in flown.rs)
    if !(host.height().map_err(|e| said(&host, 0, e))? > 1e-3) {
        return Ok(());
    }
    let sink = [0.0, 0.3, 1.0, 2.0][dice.below(4)];
    for tick in 0..ticks {
        host.looped().map_err(|e| said(&host, tick, e))?;
        host.tick().map_err(|e| said(&host, tick, e))?;
        host.check(dice).map_err(|e| said(&host, tick, e))?;
        // The next move
        let down = host.flown.way_down(&host.text, host.at).map_err(|e| said(&host, tick, e))?;
        let height = length(down);
        let foot = add(host.at, down);
        let (aim, sink) = match dice.below(6) {
            0 => ([0.0; 3], sink),
            1 => (add(foot, times(any(dice), 0.5 * height)), sink),
            2 => (foot, -dice.roll()),
            _ => (foot, sink * dice.roll()),
        };
        let mut next = add(aim, times(less(host.at, aim), (-sink).exp()));
        match dice.below(4) {
            0 => next = add(next, times(any(dice), height)),
            1 => next = add(next, times(any(dice), 0.1 * height)),
            _ => {}
        }
        let was = std::mem::replace(&mut host.at, next);
        let now = host.height().map_err(|e| said(&host, tick, e))?;
        if !(now > 1e-3 * height) {
            host.at = was;
        }
    }
    Ok(())
}

/// The seeds asked for by DIVES
fn seeds() -> std::ops::Range<u64> {
    let asked = std::env::var("DIVES").unwrap_or("200".into());
    let mut numbers = asked.split(" on from ").filter_map(|n| n.parse::<u64>().ok());
    let (count, from) = (numbers.next().unwrap_or(200), numbers.next().unwrap_or(0));
    from..from + count
}

#[test]
fn dives() {
    let next = std::sync::atomic::AtomicU64::new(seeds().start);
    let found = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed >= seeds().end {
                        break;
                    }
                    let what = std::panic::catch_unwind(|| dive(seed, 20));
                    let what = match what {
                        Ok(Ok(())) => None,
                        Ok(Err(why)) => Some(why),
                        Err(why) => Some(format!("seed {seed}: PANIC {:?}", why.downcast_ref::<String>())),
                    };
                    if let Some(why) = what {
                        // (at once: a long run is looked at while it goes)
                        eprintln!("{why}");
                        found.lock().unwrap().push(why);
                    }
                }
            });
        }
    });
    let found = found.into_inner().unwrap();
    assert!(found.is_empty(), "{} of {} dives failed:\n{}", found.len(), seeds().count(), found.join("\n"));
}
