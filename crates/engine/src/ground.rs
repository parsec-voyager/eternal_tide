//! A cells map's floor levels where they need no build: the lattice under the drone, level by level.
//!
//! Deep in a face a level's cells are one prototile's pattern on a lattice, the same at every level but for its size:
//! each level's point nearest the drone, and a cell's two sides there, place a patch of cells a host has made once
//! (the cells' motif in their own units) as that level, this frame, whatever the drone's speed. A level's build is
//! a window of its cells round where the drone was expected when it was asked for, a fraction of a second before: in
//! the user's fastest dives (16 levels a second while crossing 40 of the drone's heights a second, 10 December 2026)
//! no fine level was ever where the drone was, and the floor showed the coarse levels' flat colors, or nothing.
//!
//! [`Ground`] is the face under the drone as one tick sees it: the point below (its base, a point of the world's own
//! level, and the foot from it in steps), the foot's place, and the chart's first derivatives at the foot, a step of
//! the world's level along each of the face's parameters. (At the foot, not the base: a walk keeps its base for as
//! long as it can, the foot up to a million steps from it, and a frame taken there put the levels a height off on
//! the smooth monkey.) [`Ground::level`] is a level's lattice there by that one frame: its point nearest the foot, a cell's
//! sides, how far the face's sides are, and how far a patch of so many cells strays from the surface (the chart's
//! second derivatives: a bilinear face's twist, a smooth chart's bend). Every level from the one frame, so the levels'
//! lattices nest exactly whatever the chart: a host draws a level this way only where the patch stays on the
//! surface, and builds it as before elsewhere.
//!
//! Near a side of the face the faces across it are in sight as well, round a corner every face there:
//! [`grounds`] is the drone's face and those, each a [`Ground`] of its own (its frame where it's nearest the foot,
//! the foot as its own parameters have it, off the face), and a level is each one's patch cut at its face's sides
//! ([`Lattice::sides`]): a dive down a mesh's edge, where a torus of flat faces starts its drone, needs no builds
//! either. What limits a level then is a side with a face across it that isn't among them (`open`).
//!
//! A mesh may be of several parts that share no side (the monkey's head and its two eyes) and cross each other, or be
//! folded back over itself (the far wall of a narrow gap): each such surface in sight has a point below of its own
//! ([`crate::below::Others`]) with its own grounds, a level drawn on each.

use crate::below::{Below, World};
use crate::chart::{Chart, HIGH, V3};
use crate::mesh::Mesh;
use crate::numbers::quotient;
use crate::smooth::{Stop, of_float};
use dashu::base::DivRemEuclid;
use dashu::integer::IBig;
use dashu::rational::RBig;

/// The face under the drone for the levels' lattices: see the module's notes. `place`: the foot's, map units from
/// the anchor's point; `eu` and `ev` a step of the world's level along the face's u and v there; `bend` the most the
/// surface strays from the frame a step out, over the step's square (map units).
#[derive(Debug, Clone)]
pub struct Ground {
    pub face: usize,
    /// The face's sides: 4 (square cells) or 3 (the cells' two halves, up and down)
    pub sides: usize,
    pub base: (IBig, IBig),
    /// The foot from the base, in steps
    pub foot: [f64; 2],
    pub place: V3,
    pub eu: V3,
    pub ev: V3,
    pub bend: f64,
    /// The surface's second order at the foot, a step squared (map units): along u twice, u and v, v twice. A patch
    /// bent by it ([`Lattice::curve`]) strays from the surface only by the third order, `third` (map units a step
    /// cubed: the most of the chart's third derivatives, from its second a little way off)
    pub curve: [V3; 3],
    pub third: f64,
    /// The rest of the surface's polynomial there, in the face's own parameters (the mesh's units:
    /// [`Chart::polynomial`]), and how far round there it's the surface (the face's parameters, [`away`]). None so close
    /// by an extraordinary corner that floats blur: the second order alone, by the exact derivatives there, and its
    /// stray by their third
    pub high: [V3; HIGH.len()],
    pub piece: Option<f64>,
    /// That place in the face's parameters, and the world's rho (a step's map units are rho times a derivative)
    pub at: [f64; 2],
    pub rho: f64,
    /// Where they were taken, in steps from `place`: the foot itself on the drone's face, the frame's point on its
    /// rim on a face beside it (its derivatives are that point's)
    pub curve_from: [f64; 2],
    /// The world's level and its cells across a face (k to the level), and k
    pub levels: i64,
    pub n: IBig,
    pub k: i64,
    /// Each side of the face (the mesh's order): whether what's across it is drawn too, by a ground of its own (or
    /// nothing is there, the mesh's rim). A level reaching past a side that isn't wants a face nobody draws.
    pub open: [bool; 4],
}

/// A level's lattice under the drone ([`Ground::level`]): its point nearest the foot (`origin`, map units from the
/// anchor's point), a cell's sides from there (`eu`, `ev`), the foot from that point in cells, how many cells each
/// of the face's sides is from the point (`sides`, the mesh's order of sides; under 0 where the point is past it,
/// off the face; a triangle's fourth infinite) and from the foot (`foot_sides`), the least of those among the sides
/// that aren't open (`room`, `foot_room`: infinite if all are), and how far the surface strays from the frame a cell
/// out (`bend`, map units: times the square of how many cells out), the surface's second order a cell squared
/// (`curve`: the patch bent by it, [`Ground::curve`]) and its third a cell cubed (`third`).
///
/// The face in the point's own cells (x along `eu`, y along `ev`): a square's y >= -sides[0], x <= sides[1],
/// y <= sides[2], x >= -sides[3]; a triangle's y >= -sides[0], x + y <= sides[1], x >= -sides[2].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lattice {
    pub origin: V3,
    pub eu: V3,
    pub ev: V3,
    pub foot: [f64; 2],
    pub sides: [f64; 4],
    pub foot_sides: [f64; 4],
    pub room: f64,
    pub foot_room: f64,
    pub bend: f64,
    pub curve: [V3; 3],
    pub third: f64,
    /// The rest of the surface's polynomial, a cell to each order (map units: x^a y^b times each, [`HIGH`]'s a and b;
    /// None where it has no more, or the cells are too small in the face for it to show: nearly every level of a deep
    /// dive), and how many cells round where the curve was taken it's the surface exactly ([`Ground::piece`])
    pub high: Option<[V3; HIGH.len()]>,
    pub piece: Option<f64>,
    /// Where the curve was taken, in cells from the point (a patch is bent about it: [`Ground::curve_from`])
    pub curve_at: [f64; 2],
}

impl Lattice {
    /// The surface `x`, `y` cells from where the curve was taken, off the frame's plane there (map units), and a cell's
    /// sides there: all of its polynomial, so on the surface itself as far as the piece it's of goes
    pub fn bent(&self, x: f64, y: f64) -> (V3, [V3; 2]) {
        let [xx, xy, yy] = &self.curve;
        let mut off = [0, 1, 2].map(|c| 0.5 * (x * x * xx[c] + 2.0 * x * y * xy[c] + y * y * yy[c]));
        let mut along_x = [0, 1, 2].map(|c| self.eu[c] + x * xx[c] + y * xy[c]);
        let mut along_y = [0, 1, 2].map(|c| self.ev[c] + x * xy[c] + y * yy[c]);
        if let Some(high) = &self.high {
            let powers = |x: f64| [1.0, x, x * x, x * x * x, x * x * x * x];
            let (px, py) = (powers(x), powers(y));
            for ((a, b), h) in HIGH.into_iter().zip(high) {
                let by_x = if a > 0 { a as f64 * px[a - 1] * py[b] } else { 0.0 };
                let by_y = if b > 0 { b as f64 * px[a] * py[b - 1] } else { 0.0 };
                for c in 0..3 {
                    off[c] += px[a] * py[b] * h[c];
                    along_x[c] += by_x * h[c];
                    along_y[c] += by_y * h[c];
                }
            }
        }
        (off, [along_x, along_y])
    }

    /// The most what's drawn `r` cells round `middle` (cells from the point: a patch's [0, 0], round the lattice
    /// point; a near cut's `foot`, cut round the foot) could stray from the surface bent by its curve alone: the third
    /// order's remainder about where the curve was taken, a sixth of it times (|x| + |y|) cubed, x and y up to r and that
    /// place's own distance from the middle. (A near cut measured round the lattice point, as a patch, counted the
    /// foot's place in its cell: up to a cell, where its box was a few hundredths of one, so a coarse level was left
    /// to its build or not by where in its cell the drone was, and flew back and forth between the two, 17 December
    /// 2026.) Quick, and some 6 times what's measured on the smooth monkeys: what [`Ground::strays`] asks first.
    pub fn stray(&self, r: f64, middle: [f64; 2]) -> f64 {
        self.stray_to(2.0 * r, middle)
    }

    /// ... of what's drawn round there out to where |x| + |y| is `sum`
    fn stray_to(&self, sum: f64, middle: [f64; 2]) -> f64 {
        let off = (self.curve_at[0] - middle[0]).abs() + (self.curve_at[1] - middle[1]).abs();
        self.third * (sum + off).powi(3) / 6.0
    }

    /// ... of what's drawn round the lattice point as far each way as `round`
    pub fn stray_in(&self, round: &Square) -> f64 {
        let [x, y] = round.out_to();
        self.stray_to(x + y, [0.0; 2])
    }

    /// The square round the foot (cells) a level's bars are cut to there: `reach` of the map's units each way, and no
    /// more cells than one `most` of the longer side's each way ([`Square::on_map`])
    pub fn square(&self, reach: f64, most: f64) -> Square {
        Square::on_map(&[self.eu, self.ev], reach, most)
    }
}

fn norm(a: V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// The ground under the drone: the point below (of `world`, whose level is `levels`: k to it cells across a face)
/// and the chart's derivatives at its base.
pub fn ground(mesh: &Mesh, chart: &Chart, world: &World, levels: i64, k: i64, below: &Below) -> Result<Ground, Stop> {
    let Orders { eu, ev, curve, third, high, piece, at } = orders(chart, world, below.face, &below.base, below.d)?;
    Ok(Ground {
        face: below.face,
        sides: mesh.sides(below.face),
        base: below.base.clone(),
        foot: below.d,
        place: below.foot.map(|x| world.rho * x),
        eu,
        ev,
        bend: bent(&curve),
        curve,
        third,
        high,
        piece,
        at,
        rho: world.rho,
        curve_from: [0.0, 0.0],
        levels,
        n: world.n.clone(),
        k,
        open: [false; 4],
    })
}

/// The ground under the drone and the faces beside it there: [`ground`]'s, and one for each face across a side
/// of it that's within `reach` (map units) of the foot, and for every face round the corner between two such
/// sides. Each of those has its base where it's nearest the foot (the point of the shared side nearest it, or the
/// corner), its frame there, and the foot as that frame has it: off the face, past the shared side. `open` is set
/// on them all: a side with one of the others across it, or nothing.
pub fn grounds(
    mesh: &Mesh,
    chart: &Chart,
    world: &World,
    levels: i64,
    k: i64,
    below: &Below,
    reach: f64,
) -> Result<Vec<Ground>, Stop> {
    let first = ground(mesh, chart, world, levels, k, below)?;
    let (f, sides, n) = (first.face, first.sides, &world.n);
    // How far the foot is from each side, in steps, and a step's size (the lesser: a side counts as near sooner); or
    // straight across to the side, at half the reach: where a face's sides meet at less than 30 degrees that's the
    // sooner. (By the steps alone a side so close that no level could be cut near it was found only then, and the
    // levels cut there were drawn by nothing till their builds were made: a review's find, 1 January 2027)
    let from = first.steps_to_sides(below.d[0], below.d[1]);
    let step = norm(first.eu).min(norm(first.ev));
    let apart = first.across_sides();
    let (by_steps, across) = (|s: usize| from[s] * step <= reach, |s: usize| from[s] * apart[s]);
    let near: Vec<usize> = (0..sides).filter(|&s| by_steps(s) || across(s) <= 0.5 * reach).collect();
    let mut out = vec![first];
    if !near.is_empty() {
        // The foot's own lattice point, kept on the face
        let whole = |x: f64| IBig::from(x.round().clamp(-9.0e18, 9.0e18) as i64);
        let clamp = |x: IBig| x.max(IBig::ZERO).min(n.clone());
        let (i, j) = (clamp(&below.base.0 + whole(below.d[0])), clamp(&below.base.1 + whole(below.d[1])));
        let place = out[0].place;
        // The face across each near side, its frame at the side's point nearest the foot (along the lattice). By
        // that point and no other: a foot on one side has the corner for its nearest point of the next, and a
        // face framed from there, a sight or more along the side, had its cells a few of the fine ones off
        // where the face isn't a parallelogram (a torus's: one half of the floor changed when the faces drawn did).
        for &s in &near {
            let Some(g) = mesh.across(f, s) else { continue };
            if out.iter().any(|ground| ground.face == g) {
                continue;
            }
            let (pi, pj) = match (sides, s) {
                (4, 0) => (i.clone(), IBig::ZERO),
                (4, 1) => (n.clone(), j.clone()),
                (4, 2) => (i.clone(), n.clone()),
                (4, _) => (IBig::ZERO, j.clone()),
                (_, 0) => (i.clone(), IBig::ZERO),
                (_, 1) => {
                    let t = clamp((&j - &i + n) / IBig::from(2));
                    (n - &t, t)
                }
                _ => (IBig::ZERO, j.clone()),
            };
            if let Some(base) = mesh.param_in(&mesh.key(f, &pi, &pj, n), n, g) {
                out.push(beside(mesh, chart, world, levels, k, g, base, place)?);
            }
        }
        // And every other face round the corner between two near sides (side s runs from corner s to the next),
        // its frame at the corner. By a sharp one that's far off only where the face is so thin there that what's in
        // sight goes on past the next: the frame at a corner of many faces says little of them that far from it
        for &s in &near {
            let next = (s + 1) % sides;
            let round = by_steps(s) && by_steps(next) || across(s) + across(next) <= THIN * reach;
            if !(near.contains(&next) && round) {
                continue;
            }
            let (ci, cj) = Mesh::corner_point(sides, (s + 1) % sides, n);
            for (g, gi, gj) in mesh.params(&mesh.key(f, &ci, &cj, n), n) {
                if out.iter().any(|ground| ground.face == g) {
                    continue;
                }
                out.push(beside(mesh, chart, world, levels, k, g, (gi, gj), place)?);
            }
        }
    }
    let faces: Vec<usize> = out.iter().map(|ground| ground.face).collect();
    for ground in &mut out {
        for s in 0..ground.sides {
            ground.open[s] = mesh.across(ground.face, s).is_none_or(|g| faces.contains(&g));
        }
    }
    Ok(out)
}

/// Face g as a ground beside the drone's: its frame at its point `base` (a point of the world's level on its rim),
/// and the foot (`foot_place`, map units from the anchor's point) as that frame has it, dropped on the frame's plane.
fn beside(
    mesh: &Mesh,
    chart: &Chart,
    world: &World,
    levels: i64,
    k: i64,
    g: usize,
    base: (IBig, IBig),
    foot_place: V3,
) -> Result<Ground, Stop> {
    let Orders { eu, ev, curve, third, high, piece, at: on_face } = orders(chart, world, g, &base, [0.0; 2])?;
    let at = world.offset(chart, g, &base.0, &base.1)?.map(|x| world.rho * x);
    // The foot in steps along the frame (least squares: what's off the plane dropped)
    let dot = |p: V3, q: V3| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let r = [foot_place[0] - at[0], foot_place[1] - at[1], foot_place[2] - at[2]];
    let (a11, a12, a22, b1, b2) = (dot(eu, eu), dot(eu, ev), dot(ev, ev), dot(eu, r), dot(ev, r));
    let det = (a11 * a22 - a12 * a12).max(1e-300);
    let foot = [(a22 * b1 - a12 * b2) / det, (a11 * b2 - a12 * b1) / det];
    Ok(Ground {
        face: g,
        sides: mesh.sides(g),
        base,
        foot,
        place: [0, 1, 2].map(|c| at[c] + foot[0] * eu[c] + foot[1] * ev[c]),
        eu,
        ev,
        bend: bent(&curve),
        curve,
        third,
        high,
        piece,
        at: on_face,
        rho: world.rho,
        // (the frame's point, its derivatives': the foot dropped on the frame is `foot` steps from it)
        curve_from: [-foot[0], -foot[1]],
        levels,
        n: world.n.clone(),
        k,
        open: [false; 4],
    })
}

/// The surface about a point of a face in the world's steps along its parameters (map units): a step along each, its
/// second order a step squared (along u twice, u and v, v twice) and the most of its third a step cubed; the rest of
/// its polynomial there and how far it's the surface's, in the face's own parameters ([`Ground::high`], `piece`), and
/// that place in them
struct Orders {
    eu: V3,
    ev: V3,
    curve: [V3; 3],
    third: f64,
    high: [V3; HIGH.len()],
    piece: Option<f64>,
    at: [f64; 2],
}

/// The most the second order strays from a frame a step out each way: the three second derivatives' most, twice over,
/// halved
fn bent(curve: &[V3; 3]) -> f64 {
    curve.iter().map(|&c| norm(c)).fold(0.0, f64::max)
}

/// Face g's orders at a point of it, `d` steps from its point `base` of the world's level: the chart's derivatives there
/// as floats, or, closer by an extraordinary corner than those are good for, the exact ones ([`Smooth::orders`]). (A
/// step is 1 / n of the face's parameter: a derivative a step to the j is the parameter's times n to the -j, the map's
/// units rho n.)
///
/// [`Smooth::orders`]: crate::smooth::Smooth::orders
fn orders(chart: &Chart, world: &World, g: usize, base: &(IBig, IBig), d: [f64; 2]) -> Result<Orders, Stop> {
    let inv_n = quotient(&IBig::ONE, &world.n);
    let rho = world.rho;
    let u = (quotient(&base.0, &world.n) + d[0] * inv_n).clamp(0.0, 1.0);
    let v = (quotient(&base.1, &world.n) + d[1] * inv_n).clamp(0.0, 1.0);
    if let Chart::Smooth(smooth) = chart
        && smooth.floats_blur(g, u, v)
    {
        let h = RBig::ONE / RBig::from(world.n.clone());
        let along = |x: &IBig, d: f64| -> Result<RBig, Stop> { Ok((RBig::from(x.clone()) + of_float(d)?) * &h) };
        let found = smooth.orders(g, &along(&base.0, d[0])?, &along(&base.1, d[1])?, &h)?;
        let scaled = |a: V3| a.map(|x| rho * x);
        return Ok(Orders {
            eu: scaled(found.first[0]),
            ev: scaled(found.first[1]),
            curve: found.second.map(scaled),
            third: rho * found.third.into_iter().map(norm).fold(0.0, f64::max),
            high: [[0.0; 3]; HIGH.len()],
            piece: None,
            at: [u, v],
        });
    }
    let found = chart.polynomial(g, u, v)?;
    // (HIGH's first four, over their factorials: the third order's)
    let most = found.high.iter().zip([6.0, 2.0, 2.0, 6.0]).map(|(d, over)| over * norm(*d)).fold(0.0, f64::max);
    Ok(Orders {
        eu: found.first[0].map(|x| rho * x),
        ev: found.first[1].map(|x| rho * x),
        curve: found.second.map(|d| d.map(|x| rho * x * inv_n)),
        third: rho * most * inv_n * inv_n,
        high: found.high,
        piece: Some(found.piece),
        at: [u, v],
    })
}

impl Ground {
    /// Whether any of the face is in a square round the foot, cells of a level's `lattice`
    pub fn in_square(&self, lattice: &Lattice, square: &Square) -> bool {
        square.holds_any(&face_lines(&lattice.foot_sides, self.sides == 3))
    }

    /// Whether any of the face is in a patch of a level's cells round its lattice point, as far each way as `round`
    pub fn in_patch(&self, lattice: &Lattice, round: &Square) -> bool {
        round.holds_any(&face_lines(&lattice.sides, self.sides == 3))
    }

    /// Whether `room` round its lattice point is clear of the faces across its sides that aren't drawn (`open`), and such
    /// a patch strays from the surface by no more than `allowed` (map units)
    pub fn patch_fits(
        &self,
        chart: &Chart,
        d: i64,
        lattice: &Lattice,
        room: &Square,
        round: &Square,
        allowed: f64,
    ) -> bool {
        let clear = (0..self.sides).filter(|&s| !self.open[s]).all(|s| {
            let mut from = [f64::INFINITY; 4];
            from[s] = lattice.sides[s];
            face_lines(&from, self.sides == 3).into_iter().all(|line| room.clears(line))
        });
        let rim = |cos: f64, sin: f64| round.place([round.half * cos, round.half * sin]);
        clear
            && !(lattice.stray_in(round) > allowed
                && self.strays_round(chart, d, lattice, [0.0; 2], (round.furthest(), &rim), allowed))
    }

    /// Whether the faces across its sides that aren't drawn (`open`) are no nearer the foot than such a square's sides
    pub fn has_room(&self, lattice: &Lattice, square: &Square) -> bool {
        (0..self.sides).filter(|&s| !self.open[s]).all(|s| {
            let mut from = [f64::INFINITY; 4];
            from[s] = lattice.foot_sides[s];
            face_lines(&from, self.sides == 3).into_iter().all(|line| square.clears(line))
        })
    }

    /// How far apart two of the lattice's lines along each of the face's sides are on the map, straight across (the order
    /// of [`Ground::steps_to_sides`])
    fn across_sides(&self) -> [f64; 4] {
        let [u, v] = [self.eu, self.ev];
        let most = u.iter().chain(&v).fold(0.0f64, |m, c| m.max(c.abs())).max(1e-300);
        let [u, v] = [u, v].map(|way| way.map(|c| c / most));
        let (a, b) = (norm(u).max(1e-300), norm(v).max(1e-300));
        let lean = (u[0] * v[0] + u[1] * v[1] + u[2] * v[2]) / (a * a);
        let area = a * norm([0, 1, 2].map(|k| v[k] - lean * u[k]));
        let long = norm([0, 1, 2].map(|k| v[k] - u[k])).max(1e-300);
        let along = if self.sides == 3 { [a, long, b, 1.0] } else { [a, b, a, b] };
        along.map(|side| most * area / side)
    }

    /// How many steps each of the face's sides is from the base and so many steps on (the mesh's order of sides;
    /// a triangle's fourth infinite): the base from each side exactly (near a side the number is small, and far
    /// from one its last digits don't matter)
    fn steps_to_sides(&self, du: f64, dv: f64) -> [f64; 4] {
        let steps = |x: &IBig| quotient(x, &IBig::ONE);
        let (i, j) = (&self.base.0, &self.base.1);
        if self.sides == 3 {
            // (a triangle's second side: where u + v is all of the face)
            [steps(j) + dv, steps(&(&self.n - i - j)) - du - dv, steps(i) + du, f64::INFINITY]
        } else {
            [steps(j) + dv, steps(&(&self.n - i)) - du, steps(&(&self.n - j)) - dv, steps(i) + du]
        }
    }

    /// A cell of level d across, in the face's parameters
    fn across(&self, d: i64) -> f64 {
        (self.k as f64).powi((self.levels - d).clamp(-1000, 1000) as i32) * quotient(&IBig::ONE, &self.n)
    }

    /// Whether what's drawn of a level `r` cells round `middle` (cells from its point, as [`Lattice::stray`]'s) strays
    /// from the surface by more than `allowed` (map units), bent by all of the surface's polynomial ([`Lattice::bent`]):
    /// not at all while it's within the piece that's of; by the quick bound, if that's little enough; else measured,
    /// against the surface's own points round the rim and half way out (each piece meets the next to the second order,
    /// so the furthest out strays most). Where it can't be measured, it strays.
    pub fn strays(&self, chart: &Chart, d: i64, lattice: &Lattice, r: f64, middle: [f64; 2], allowed: f64) -> bool {
        let triangle = self.sides == 3;
        let round =
            |cos: f64, sin: f64| if triangle { (cos - sin / 3f64.sqrt(), 2.0 * sin / 3f64.sqrt()) } else { (cos, sin) };
        let rim = |cos: f64, sin: f64| {
            let (x, y) = round(cos, sin);
            [r * x, r * y]
        };
        lattice.stray(r, middle) > allowed && self.strays_round(chart, d, lattice, middle, (r, &rim), allowed)
    }

    /// Whether a level's bars cut near the foot (to `square`, cells) stray from the surface by more than `allowed` (map
    /// units): as [`Ground::strays`], round the foot out to the square's corners
    pub fn cut_strays(&self, chart: &Chart, d: i64, lattice: &Lattice, square: &Square, allowed: f64) -> bool {
        let [x, y] = square.out_to();
        let corners = square.wider(std::f64::consts::SQRT_2);
        // (cells of a triangle's lattice are at most as far off by [`away`] as by their own squares and half again)
        let out_to = corners.furthest() * if self.sides == 3 { 1.5f64.sqrt() } else { 1.0 };
        let rim = |cos: f64, sin: f64| corners.place([corners.half * cos, corners.half * sin]);
        lattice.stray_to(x + y, lattice.foot) > allowed
            && self.strays_round(chart, d, lattice, lattice.foot, (out_to, &rim), allowed)
    }

    /// [`Ground::strays`] where the quick bound doesn't say: what's drawn round `middle` out to a rim, how far off it is
    /// at the most (cells, as [`away`]) and its place by an angle's cosine and sine (cells from the middle)
    fn strays_round(
        &self,
        chart: &Chart,
        d: i64,
        lattice: &Lattice,
        middle: [f64; 2],
        (furthest, rim): (f64, &dyn Fn(f64, f64) -> [f64; 2]),
        allowed: f64,
    ) -> bool {
        let from = [middle[0] - lattice.curve_at[0], middle[1] - lattice.curve_at[1]];
        let triangle = self.sides == 3;
        let Some(piece) = lattice.piece else { return true };
        if furthest + away(from[0], from[1], triangle) <= piece {
            return false;
        }
        let across = self.across(d);
        // (a cell so small in the face's parameters: the points' own digits are what would be measured)
        if !(across >= HIGH_LEAST) {
            return true;
        }
        let (mut us, mut vs, mut offs) = (vec![self.at[0]], vec![self.at[1]], vec![[0.0; 2]]);
        for ring in [1.0, 0.5] {
            for i in 0..STRAY_ROUND {
                let (sin, cos) = (i as f64 / STRAY_ROUND as f64 * std::f64::consts::TAU).sin_cos();
                let [x, y] = rim(cos, sin);
                let (x, y) = (from[0] + ring * x, from[1] + ring * y);
                // (off the face it isn't drawn: the face's own point by it, so that a sliver of the face the round's
                // places all miss is measured too)
                let (u, v) = (self.at[0] + x * across, self.at[1] + y * across);
                let (mut pu, mut pv) = (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
                if triangle && pu + pv > 1.0 {
                    let over = 0.5 * (pu + pv - 1.0);
                    pu = (pu - over).clamp(0.0, 1.0);
                    pv = (1.0 - pu).min(pv);
                }
                let (x, y) =
                    if (pu, pv) == (u, v) { (x, y) } else { ((pu - self.at[0]) / across, (pv - self.at[1]) / across) };
                us.push(pu);
                vs.push(pv);
                offs.push([x, y]);
            }
        }
        let Ok(points) = chart.points_deep(&vec![self.face as i64; us.len()], &us, &vs) else { return true };
        // (the mesh's units to the map's: rho a step's share of the face's parameter)
        let scale = self.rho / quotient(&IBig::ONE, &self.n);
        points.iter().zip(&offs).skip(1).any(|(p, &[x, y])| {
            let (off, _) = lattice.bent(x, y);
            let apart =
                [0, 1, 2].map(|c| x * lattice.eu[c] + y * lattice.ev[c] + off[c] - scale * (p[c] - points[0][c]));
            !(norm(apart) <= allowed)
        })
    }

    /// Level d's lattice under the drone (k to the d cells across a face).
    pub fn level(&self, d: i64) -> Lattice {
        // A cell of the level in steps of the world's
        let cell = (self.k as f64).powi((self.levels - d).clamp(-1000, 1000) as i32);
        // Along each parameter: the foot in the level's cells from the lattice point at or before the base, the
        // lattice point nearest it, and that point from the base in steps
        let along = |base: &IBig, foot: f64| -> (f64, f64) {
            let before = if d < self.levels {
                // (the base's place in its cell, in steps: under a cell's, however big the base)
                let (_, rest) = base.div_rem_euclid(IBig::from(self.k).pow((self.levels - d) as usize));
                quotient(&IBig::from(rest), &IBig::ONE)
            } else {
                0.0
            };
            let at = (before + foot) / cell;
            let nearest = at.round();
            (at - nearest, nearest * cell - before)
        };
        let ((fu, du), (fv, dv)) = (along(&self.base.0, self.foot[0]), along(&self.base.1, self.foot[1]));
        // (the level's point: the foot's place less the foot's own place in its cell)
        let origin = [0, 1, 2].map(|c| self.place[c] - cell * (fu * self.eu[c] + fv * self.ev[c]));
        // How many cells the face's sides are from the point and from the foot
        let (sides, foot_sides) = (
            self.steps_to_sides(du, dv).map(|x| x / cell),
            self.steps_to_sides(self.foot[0], self.foot[1]).map(|x| x / cell),
        );
        let across = self.across(d);
        let closed = |from: &[f64; 4]| (0..4).filter(|&s| !self.open[s]).map(|s| from[s]).fold(f64::INFINITY, f64::min);
        Lattice {
            origin,
            eu: self.eu.map(|x| x * cell),
            ev: self.ev.map(|x| x * cell),
            foot: [fu, fv],
            sides,
            foot_sides,
            room: closed(&sides),
            foot_room: closed(&foot_sides),
            bend: self.bend * cell * cell,
            curve: self.curve.map(|c| c.map(|x| x * cell * cell)),
            third: self.third * cell * cell * cell,
            // (a cell in the face's parameters to each order but the last, that one with the map's units: no power of a
            // deep world's own numbers past a float's range on the way)
            high: (across >= HIGH_LEAST && self.high.iter().flatten().any(|h| *h != 0.0)).then(|| {
                let powers = [across * across, across.powi(3), across.powi(4), across.powi(5)];
                std::array::from_fn(|i| {
                    let by = self.rho * powers[HIGH[i].0 + HIGH[i].1 - 3] * cell;
                    self.high[i].map(|h| h * by)
                })
            }),
            piece: self.piece.map(|piece| piece / across.max(1e-300)),
            curve_at: [fu + self.curve_from[0] / cell, fv + self.curve_from[1] / cell],
        }
    }
}

/// A face this share of [`grounds`]'s reach wide, or less, where the drone is over it has the faces past the next ones
/// drawn with it
const THIN: f64 = 0.37;
/// A level whose cells are smaller than this in the face's parameter is bent by the surface's second order alone
const HIGH_LEAST: f64 = 1e-9;

/// The most cells a near cut is made from ([`near`]), and the widest square that's never over more, a plain one's half
/// side: one leaning or longer one way is over as many, and those its longer edge comes through
const MOST_CELLS: i64 = 64 * 64;
pub const WIDEST: f64 = 22.0;

/// How many places round a rim a level's stray is measured at ([`Ground::strays`])
const STRAY_ROUND: usize = 16;

/// A coarse level's bars near the drone ([`near`]): polygons in a row, each corner from the foot in cells (two
/// numbers), how many corners each has and each one's code; and whether one of them holds the whole box
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Near {
    pub corners: Vec<[f64; 2]>,
    pub sizes: Vec<usize>,
    pub codes: Vec<i8>,
    pub cover: bool,
    /// How much of the box is on the face (cells, squared): 0 where none of it is, and nothing is cut
    pub inside: f64,
}

/// How far a place in a level's lattice is from its point, in cells: a triangle's cells are a lattice at 60 degrees
pub fn away(x: f64, y: f64, triangle: bool) -> f64 {
    if triangle { (x * x + y * y + x * y).sqrt() } else { x.hypot(y) }
}

/// A convex polygon split at every multiple of `step` along each axis: its parts, none more than a step across.
/// A patch of big cells is drawn in such parts: a bar a cell long, corners thousands of the drone's heights away,
/// had its depth under the drone a float's digits of that distance off (see near()).
pub fn split(polygon: &[[f64; 2]], step: f64) -> Vec<Vec<[f64; 2]>> {
    let span = |part: &[[f64; 2]], axis: usize| {
        let lo = part.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
        let hi = part.iter().map(|p| p[axis]).fold(f64::NEG_INFINITY, f64::max);
        let from = (lo / step).floor() as i64;
        (from, ((hi / step).ceil() as i64).max(from + 1))
    };
    let between = |part: &[[f64; 2]], axis: usize, i: i64| {
        cut(&cut(part, axis, 1.0, (i + 1) as f64 * step), axis, -1.0, -(i as f64) * step)
    };
    let mut out = Vec::new();
    let (from, to) = span(polygon, 0);
    for i in from..to {
        let strip = between(polygon, 0, i);
        if strip.len() < 3 {
            continue;
        }
        let (from, to) = span(&strip, 1);
        for j in from..to {
            let part = between(&strip, 1, j);
            if part.len() >= 3 {
                out.push(part);
            }
        }
    }
    out
}

/// A convex polygon cut to `sign x[axis] <= side`
fn cut(polygon: &[[f64; 2]], axis: usize, sign: f64, side: f64) -> Vec<[f64; 2]> {
    let mut along = [0.0; 2];
    along[axis] = sign;
    cut_line(polygon, along, side)
}

/// A face's sides as lines from where its distances to them are measured ([`Lattice::sides`], or `foot_sides`):
/// the face is where `a . p <= c` for each (a, c)
pub fn face_lines(from: &[f64; 4], triangle: bool) -> Vec<([f64; 2], f64)> {
    let lines: Vec<([f64; 2], f64)> = if triangle {
        vec![([0.0, -1.0], from[0]), ([1.0, 1.0], from[1]), ([-1.0, 0.0], from[2])]
    } else {
        vec![([0.0, -1.0], from[0]), ([1.0, 0.0], from[1]), ([0.0, 1.0], from[2]), ([-1.0, 0.0], from[3])]
    };
    lines.into_iter().filter(|(_, c)| c.is_finite()).collect()
}

fn area(polygon: &[[f64; 2]]) -> f64 {
    let n = polygon.len();
    (0..n).map(|k| polygon[k][0] * polygon[(k + 1) % n][1] - polygon[(k + 1) % n][0] * polygon[k][1]).sum::<f64>().abs()
        / 2.0
}

/// A convex polygon cut to `a . p <= c`
fn cut_line(polygon: &[[f64; 2]], a: [f64; 2], c: f64) -> Vec<[f64; 2]> {
    let past = |p: &[f64; 2]| a[0] * p[0] + a[1] * p[1] - c;
    let mut out = Vec::with_capacity(polygon.len() + 1);
    for k in 0..polygon.len() {
        let (corner, previous) = (&polygon[k], &polygon[(k + polygon.len() - 1) % polygon.len()]);
        let (f, g) = (past(corner), past(previous));
        if (f <= 0.0) != (g <= 0.0) {
            let t = g / (g - f);
            out.push([previous[0] + t * (corner[0] - previous[0]), previous[1] + t * (corner[1] - previous[1])]);
        }
        if f <= 0.0 {
            out.push(*corner);
        }
    }
    out
}

/// A level's bars in the square round the foot (its plane's units: cells), cut to it: the level whose cells
/// are bigger than the view, drawn from a few of them. Every corner is from the foot, so a host's single-precision
/// places hold however far the cell's own corners are (a level a million views across is drawn, and its lattice
/// point is half of that from the drone: placed whole, its bars' edges would be wherever a float's last digits put
/// them). `foot`: the foot from the level's lattice point, in cells ([`Lattice::foot`]); `bars`: the motif's, of the
/// cells' kinds (a square face's 0; a triangle's 1 and 2, its cells' two halves), a cell their unit; `far`: the
/// bars of a cell whose middle is further than so many cells from the lattice point, if the map draws those apart
/// (the cores alone, past the outlines' reach: the same cells as a patch round that point draws so, [`away`]).
///
/// Each polygon is cut again at the squares of half side `fine`, 4 `fine`, 16 `fine`... round the foot, so a
/// bar's part near the drone has its corners near: a bar that holds the view is the whole box, corners twice the
/// sight away, and drawn as one polygon its depth under the drone was a float's digits of that distance, more than
/// the layers' push apart, so it came out over the finer levels it lies under (a floor all its color for a frame).
///
/// `bounds`: the face's sides from the foot ([`Lattice::foot_sides`]), where the square may reach past them: the bars
/// are cut to the face as well (the faces across its sides drawn by grounds of their own).
pub fn near(
    foot: [f64; 2],
    square: &Square,
    fine: f64,
    bars: &[crate::bars::Bars],
    far: Option<(&[crate::bars::Bars], f64)>,
    triangle: bool,
    bounds: Option<&[f64; 4]>,
) -> Near {
    let lines = bounds.map(|from| face_lines(from, triangle)).unwrap_or_default();
    let Some(mut cutter) = Cutter::new(square, fine, lines) else { return Near::default() };
    // Which cells of each column of the lattice's the square is over
    let columns = {
        let (out_to, whole) = (square.out_to()[0], square.corners());
        if !(out_to <= MOST_CELLS as f64) {
            return cutter.out;
        }
        ((foot[0] - out_to).floor() as i64..=(foot[0] + out_to).floor() as i64).filter_map(move |i| {
            let side = i as f64 - foot[0];
            let part = cut_line(&cut_line(&whole, [1.0, 0.0], side + 1.0), [-1.0, 0.0], -side);
            let (from, to) =
                part.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), c| (l.min(c[1]), h.max(c[1])));
            (from <= to).then(|| (i, (foot[1] + from).floor() as i64..=(foot[1] + to).floor() as i64))
        })
    };
    // (a square over more cells than a coarse level's ever is: nothing, for the caller to draw another way)
    if columns.clone().map(|(_, cells)| cells.end() - cells.start() + 1).sum::<i64>() > MOST_CELLS {
        return cutter.out;
    }
    for (i, cells) in columns {
        for j in cells {
            let motif = match far {
                Some((cores, within)) if away(i as f64 + 0.5, j as f64 + 0.5, triangle) > within => cores,
                _ => bars,
            };
            for kind in motif {
                for (p, &count) in kind.counts.iter().enumerate() {
                    let polygon: Vec<[f64; 2]> = (0..count.max(0) as usize)
                        .map(|c| {
                            let at = 2 * (p * kind.width + c);
                            [kind.polygons[at] + i as f64 - foot[0], kind.polygons[at + 1] + j as f64 - foot[1]]
                        })
                        .collect();
                    cutter.add(polygon, kind.codes[p]);
                }
            }
        }
    }
    cutter.out
}

/// A face's steps more unlike than this, or along one line, have a near cut end sooner the narrow way: it's gone through
/// cell by cell, hundreds of them that way by then
const LEAST_UNLIKE: f64 = 1.0 / 256.0;

/// A square round the foot: how far a coarse level's bars are cut out to there. `half`: its half side; `along`: how far
/// along each of its two ways a step of the level's plane goes, its sides at `half` of those either way.
///
/// Square as the map has it ([`Square::on_map`]), the plane's steps being of any lengths and leaning any way there: a
/// parallelogram of them. In the plane's own units ([`Square::plain`]), as it was till 1 January 2027, a face with its
/// steps a tenth as long one way as the other had its bars end at a tenth of the sight that way, or a box ten times the
/// sight the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Square {
    pub half: f64,
    /// What `half` is in: so many of the map's units (the plane's longer step there)
    pub unit: f64,
    along: [[f64; 2]; 2],
}

impl Square {
    /// `half` of the plane's own units each way
    pub fn plain(half: f64) -> Square {
        Square { half, unit: 1.0, along: [[1.0, 0.0], [0.0, 1.0]] }
    }

    /// `half` each way in units that a step along the plane's ways is `steps` of
    pub fn stretched(half: f64, steps: [f64; 2]) -> Square {
        Square { half, unit: 1.0, along: [[steps[0], 0.0], [0.0, steps[1]]] }
    }

    /// `reach` of the map's units each way, `frame` being the plane's steps there; or as far as leaves it no bigger than
    /// a plain one of `most`, so that nowhere, however small the steps, does it hold more of the level than that. One
    /// way along the longer step; the other as if they were no more unlike than [`LEAST_UNLIKE`]
    pub fn on_map(frame: &[V3; 2], reach: f64, most: f64) -> Square {
        // (each step over their largest number first: a coarse level's are far past a float's range squared, deep down)
        let most_of = frame.iter().flatten().fold(0.0f64, |m, c| m.max(c.abs())).max(1e-300);
        let [x, y] = frame.map(|step| norm(step.map(|c| c / most_of)));
        let turned = y > x;
        let longer = x.max(y).max(1e-300);
        let [a, b] = if turned { [frame[1], frame[0]] } else { *frame }.map(|step| step.map(|c| c / most_of / longer));
        let unit = most_of * longer;
        let lean = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let off = norm([0, 1, 2].map(|c| b[c] - lean * a[c]));
        let off = off.max(LEAST_UNLIKE);
        let along = if turned { [[lean, 1.0], [off, 0.0]] } else { [[1.0, lean], [0.0, off]] };
        Square { half: (reach / unit).min(most * off.sqrt()), unit, along }
    }

    /// The same ways, `times` as far
    pub fn wider(&self, times: f64) -> Square {
        Square { half: self.half * times, ..*self }
    }

    /// How far out it goes on the map
    pub fn reach(&self) -> f64 {
        self.half * self.unit
    }

    /// Where a place of the plane is (from the foot), along its ways
    pub fn at(&self, p: [f64; 2]) -> [f64; 2] {
        self.along.map(|a| a[0] * p[0] + a[1] * p[1])
    }

    /// The place of the plane `way` along its ways, from the foot
    pub fn place(&self, way: [f64; 2]) -> [f64; 2] {
        let [[a, b], [c, d]] = self.along;
        let det = a * d - b * c;
        [(d * way[0] - b * way[1]) / det, (a * way[1] - c * way[0]) / det]
    }

    /// Its corners in the plane, from the foot, in turn
    fn corners(&self) -> [[f64; 2]; 4] {
        let h = self.half;
        [[-h, -h], [h, -h], [h, h], [-h, h]].map(|way| self.place(way))
    }

    /// How far out it goes along each of the plane's own ways
    pub fn out_to(&self) -> [f64; 2] {
        let corners = self.corners();
        [0, 1].map(|axis| corners.iter().map(|c| c[axis].abs()).fold(0.0, f64::max))
    }

    /// Whether any of a face is in it, by the face's sides as lines from the foot ([`face_lines`])
    pub fn holds_any(&self, lines: &[([f64; 2], f64)]) -> bool {
        self.within(lines) > 0.0
    }

    /// How much of it is within lines (the plane's units, squared: [`face_lines`])
    fn within(&self, lines: &[([f64; 2], f64)]) -> f64 {
        let mut whole = self.corners().to_vec();
        for &(a, c) in lines {
            if whole.len() < 3 {
                return 0.0;
            }
            whole = cut_line(&whole, a, c);
        }
        if whole.len() < 3 { 0.0 } else { area(&whole) }
    }

    /// Whether a line (`a . p = c`, from the foot) is no nearer the foot than its sides are
    fn clears(&self, (a, c): ([f64; 2], f64)) -> bool {
        let along = [[1.0, 0.0], [0.0, 1.0]].map(|way| {
            let p = self.place(way);
            a[0] * p[0] + a[1] * p[1]
        });
        self.half * along[0].hypot(along[1]) <= c
    }

    /// How far a round place of its half side goes at the most, in the plane's units
    pub fn furthest(&self) -> f64 {
        let [[a, b], [c, d]] = self.along;
        let (sum, det) = (a * a + b * b + c * c + d * d, a * d - b * c);
        self.half * (0.5 * (sum + (sum * sum - 4.0 * det * det).max(0.0).sqrt())).sqrt() / det.abs()
    }

    /// Whether any of a round of so much (the plane's units) about a place of it, from the foot, may be in it: not if
    /// it's all past a side
    pub fn near(&self, place: [f64; 2], radius: f64) -> bool {
        let at = self.at(place);
        (0..2).all(|k| at[k].abs() <= self.half + radius * self.along[k][0].hypot(self.along[k][1]))
    }
}

/// A coarse level's bars cut near the drone, a polygon at a time ([`near`]'s, and a substitution map's
/// [`crate::sub_ground`]): each cut to the square round the foot (the polygons' corners from it, a level's units) and to
/// the face's sides (`lines`: the face is where `a . p <= c` for each), and cut again at the squares of half side
/// `fine`, 4 `fine`, 16 `fine`... round the foot (as the square's) so a bar's part near the drone has its corners
/// near (see [`near`]); whether one of them holds the square (or all the face has of it) is the cut's `cover`.
pub struct Cutter {
    square: Square,
    fine: f64,
    lines: Vec<([f64; 2], f64)>,
    cut_to_face: bool,
    pub out: Near,
}

impl Cutter {
    /// None if none of the square is on the face: nothing of the level is drawn there
    pub fn new(square: &Square, fine: f64, lines: Vec<([f64; 2], f64)>) -> Option<Cutter> {
        // The square on the face: all of it, if no side comes into it
        let out = Near { inside: square.within(&lines), ..Near::default() };
        let cut_to_face = out.inside < square.within(&[]) * (1.0 - 1e-12);
        (out.inside > 0.0).then_some(Cutter { square: *square, fine, lines, cut_to_face, out })
    }

    /// A bar's polygon (its corners from the foot) of that code, cut
    pub fn add(&mut self, polygon: Vec<[f64; 2]>, code: i8) {
        let (Square { half, along, .. }, fine) = (self.square, self.fine);
        // One side of a square: how far along one of its ways, either way
        let side = |way: usize, sign: f64| along[way].map(|a| sign * a);
        // (one all past a side of the square, or of the face, left out before any is cut: where the square is bigger than
        // the face most of its cells are, of a level of the knot's 8 cells a side cut 10 each way five in six, and
        // each was cut side by side till nothing was left: 25 December 2026)
        let past = |a: [f64; 2], c: f64| polygon.iter().all(|p| a[0] * p[0] + a[1] * p[1] > c);
        if (0..2).any(|way| past(side(way, 1.0), half) || past(side(way, -1.0), half))
            || self.cut_to_face && self.lines.iter().any(|&(a, c)| past(a, c))
        {
            return;
        }
        // A polygon cut to those sides, each a way, a sign and how far
        let within = |polygon: &[[f64; 2]], cuts: &[(usize, f64, f64)]| {
            let mut part = polygon.to_vec();
            for &(way, sign, out_to) in cuts {
                if part.len() < 3 {
                    break;
                }
                part = cut_line(&part, side(way, sign), out_to);
            }
            part
        };
        let mut polygon = within(&polygon, &[(0, 1.0, half), (0, -1.0, half), (1, 1.0, half), (1, -1.0, half)]);
        if self.cut_to_face {
            for &(a, c) in &self.lines {
                if polygon.len() < 3 {
                    break;
                }
                polygon = cut_line(&polygon, a, c);
            }
        }
        if polygon.len() < 3 {
            return;
        }
        // (each corner along the square's ways)
        let places: Vec<[f64; 2]> = polygon.iter().map(|&c| self.square.at(c)).collect();
        let out = &mut self.out;
        // (a polygon that holds the square is the square itself once cut: its four corners, each a corner of it; or,
        // the square cut to the face, all that's left of it)
        let on_corner =
            |c: &[f64; 2]| (c[0].abs() - half).abs() <= 1e-9 * half && (c[1].abs() - half).abs() <= 1e-9 * half;
        let holds = if self.cut_to_face {
            area(&polygon) >= out.inside * (1.0 - 1e-9)
        } else {
            polygon.len() == 4 && places.iter().all(on_corner)
        };
        if holds && code % crate::motif::CODES == crate::motif::CORE {
            out.cover = true;
        }
        let mut keep = |part: Vec<[f64; 2]>| {
            if part.len() >= 3 {
                out.sizes.push(part.len());
                out.codes.push(code);
                out.corners.extend(part);
            }
        };
        // The part in the innermost square, then in each square less the one inside it: four bands, either side of
        // it and over and under it
        if !(fine > 0.0) || fine >= half {
            keep(polygon);
            return;
        }
        // (a polygon all inside the innermost square, or all in one square and outside the one inside it, is as
        // small as its distance asks already: most of them, and none is cut)
        let (mut nearest, mut furthest) = (f64::INFINITY, 0.0f64);
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for c in &places {
            furthest = furthest.max(c[0].abs()).max(c[1].abs());
            for a in 0..2 {
                lo[a] = lo[a].min(c[a]);
                hi[a] = hi[a].max(c[a]);
            }
        }
        for a in 0..2 {
            // (how far the polygon's box is from the foot along this axis: 0 if it's either side of it)
            let off = lo[a].max(-hi[a]).max(0.0);
            nearest = if nearest.is_finite() { nearest.max(off) } else { off };
        }
        let square = |x: f64| if x <= fine { fine } else { fine * 4f64.powf((x / fine).log(4.0).ceil()) };
        if furthest <= fine
            || (nearest > 0.0
                && square(nearest * (1.0 + 1e-12)) >= furthest
                && square(nearest * (1.0 + 1e-12)) / 4.0 <= nearest)
        {
            keep(polygon);
            return;
        }
        keep(within(&polygon, &[(0, 1.0, fine), (0, -1.0, fine), (1, 1.0, fine), (1, -1.0, fine)]));
        let mut inner = fine;
        while inner < half {
            let outer = 4.0 * inner;
            keep(within(&polygon, &[(0, -1.0, -inner), (0, 1.0, outer), (1, 1.0, outer), (1, -1.0, outer)]));
            keep(within(&polygon, &[(0, 1.0, -inner), (0, -1.0, outer), (1, 1.0, outer), (1, -1.0, outer)]));
            keep(within(&polygon, &[(0, 1.0, inner), (0, -1.0, inner), (1, -1.0, -inner), (1, 1.0, outer)]));
            keep(within(&polygon, &[(0, 1.0, inner), (0, -1.0, inner), (1, 1.0, -inner), (1, -1.0, outer)]));
            inner = outer;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ground_of(base: (i64, i64), foot: [f64; 2], levels: i64) -> Ground {
        Ground {
            face: 0,
            sides: 4,
            base: (IBig::from(base.0), IBig::from(base.1)),
            foot,
            // (the base at 10, 20, half a unit a step each way)
            place: [10.0 + 0.5 * foot[0], 20.0 + 0.5 * foot[1], 0.0],
            eu: [0.5, 0.0, 0.0],
            ev: [0.0, 0.5, 0.0],
            bend: 0.0,
            curve: [[0.0; 3]; 3],
            third: 0.0,
            high: [[0.0; 3]; HIGH.len()],
            piece: Some(f64::INFINITY),
            at: [0.5; 2],
            rho: 1.0,
            curve_from: [0.0; 2],
            levels,
            n: IBig::from(2).pow(levels as usize),
            k: 2,
            open: [false; 4],
        }
    }

    #[test]
    fn a_levels_lattice_point_is_the_one_nearest_the_foot() {
        // The world's level 10 (1024 steps across); the base 300, 517 with the foot 0.3 and -0.2 steps on
        let ground = ground_of((300, 517), [0.3, -0.2], 10);
        for d in 4..=14 {
            let found = ground.level(d);
            let cell = 2f64.powi((10 - d) as i32);
            // The foot in steps from the face's corner, and the level's point nearest it
            let foot = [300.3, 516.8];
            let nearest = foot.map(|x: f64| (x / cell).round() * cell);
            let wanted = [10.0 + 0.5 * (nearest[0] - 300.0), 20.0 + 0.5 * (nearest[1] - 517.0), 0.0];
            for c in 0..3 {
                assert!(
                    (found.origin[c] - wanted[c]).abs() < 1e-12,
                    "level {d}: its point {:?}, not {wanted:?}",
                    found.origin
                );
            }
            assert_eq!(found.eu, [0.5 * cell, 0.0, 0.0], "level {d}: a cell's side");
            for c in 0..2 {
                assert!(
                    (found.foot[c] - (foot[c] - nearest[c]) / cell).abs() < 1e-12 && found.foot[c].abs() <= 0.5,
                    "level {d}: the foot in the cell"
                );
            }
            // The nearest side: the face's u = 0 side, or v = all of it
            let room = (nearest[0] / cell)
                .min((1024.0 - nearest[1]) / cell)
                .min(nearest[1] / cell)
                .min((1024.0 - nearest[0]) / cell);
            assert!((found.room - room).abs() < 1e-9, "level {d}: {} cells to a side, not {room}", found.room);
        }
    }

    #[test]
    fn a_near_cuts_stray_is_measured_round_the_foot_not_its_cell() {
        // A bent surface (a third order of 1e-6 a step cubed) at the base, the foot a third of a step on: a coarse
        // level (4 levels over the world's, a cell 16 steps) whose box is a hundredth of a cell
        let mut ground = ground_of((300, 517), [0.3, 0.2], 10);
        ground.third = 1e-6;
        ground.curve_from = [-0.3, -0.2];
        let half = 0.01;
        let mut seen = Vec::new();
        for base in [(300, 517), (306, 523), (311, 512)] {
            ground.base = (IBig::from(base.0), IBig::from(base.1));
            let lattice = ground.level(6);
            // Round the foot: the box and the curve's point (the base, a third of a step off: 1/48 of a cell) alone
            let about_foot = lattice.stray(half, lattice.foot);
            let wanted = lattice.third * (2.0 * half + (0.3 + 0.2) / 16.0).powi(3) / 6.0;
            assert!((about_foot - wanted).abs() <= 1e-12 * wanted, "{about_foot} not {wanted}");
            seen.push((about_foot, lattice.stray(half, [0.0; 2])));
        }
        // ... the same wherever the foot is in its cell, where round the lattice point it was the foot's own place
        assert!(seen.iter().all(|s| (s.0 - seen[0].0).abs() <= 1e-12 * seen[0].0), "{seen:?}");
        assert!(seen.iter().any(|s| s.1 > 100.0 * s.0), "{seen:?}");
    }

    #[test]
    fn the_face_across_a_near_side_is_a_ground_of_its_own() {
        // Two unit squares side by side in one plane, 1024 steps across each; the drone over the first, 3.7 steps
        // from the side they share
        let positions =
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [2.0, 1.0, 0.0]];
        let faces = vec![vec![0, 1, 4, 3], vec![1, 2, 5, 4]];
        let flat = crate::chart::Bilinear::new(&positions, &faces).unwrap();
        let mesh = Mesh::new(faces, flat.sigma_lo.clone(), flat.sigma_hi.clone(), vec![0.0; 2]).unwrap();
        let chart = Chart::Flat(&flat);
        let n = IBig::from(1024);
        let world = World::new(n.clone(), 1.0, 0, IBig::from(512), IBig::from(512));
        let base = (IBig::from(1020), IBig::from(500));
        let base_offset = world.offset(&chart, 0, &base.0, &base.1).unwrap();
        let below = Below {
            face: 0,
            base,
            d: [0.3, 0.2],
            base_offset,
            foot: [base_offset[0] + 0.3, base_offset[1] + 0.2, base_offset[2]],
            normal: Some([0.0, 0.0, 1.0]),
            height: 5.0,
        };
        // (far from every side as the reach has it: the one ground, no side of it open but the rim's)
        let alone = grounds(&mesh, &chart, &world, 10, 2, &below, 2.0).unwrap();
        assert!(alone.len() == 1 && alone[0].open == [true, false, true, true], "{:?}", alone[0].open);
        assert_eq!(alone[0].level(8).room, 1.0, "a cell of 4 steps from the shared side");
        let found = grounds(&mesh, &chart, &world, 10, 2, &below, 10.0).unwrap();
        assert_eq!(found.iter().map(|ground| ground.face).collect::<Vec<_>>(), [0, 1]);
        assert!(found.iter().all(|ground| ground.open == [true; 4]), "every side the other face's or the rim");
        // The second's base is the shared side's point nearest the foot, and the foot is off it, 3.7 steps before
        assert_eq!(found[1].base, (IBig::from(0), IBig::from(500)));
        assert!((found[1].foot[0] + 3.7).abs() < 1e-9 && (found[1].foot[1] - 0.2).abs() < 1e-9, "{:?}", found[1].foot);
        // In one plane the two lattices are one: the same point, the side a cell from it, on and off the face
        let (here, there) = (found[0].level(8), found[1].level(8));
        for c in 0..3 {
            assert!((here.origin[c] - there.origin[c]).abs() < 1e-9, "{:?} and {:?}", here.origin, there.origin);
        }
        assert!(
            (here.sides[1] - 1.0).abs() < 1e-9 && (there.sides[3] + 1.0).abs() < 1e-9,
            "{:?} and {:?}",
            here.sides,
            there.sides
        );
        assert!(here.room.is_infinite() && there.room.is_infinite());
        // A foot on the shared side, three steps from the next side along: that side's nearest point is the corner,
        // and the face across the shared side is framed at the shared side's point all the same
        let base = (IBig::from(1024), IBig::from(3));
        let base_offset = world.offset(&chart, 0, &base.0, &base.1).unwrap();
        let on_side = Below {
            face: 0,
            base,
            d: [0.0, 0.2],
            base_offset,
            foot: [base_offset[0], base_offset[1] + 0.2, base_offset[2]],
            normal: Some([0.0, 0.0, 1.0]),
            height: 5.0,
        };
        let found = grounds(&mesh, &chart, &world, 10, 2, &on_side, 10.0).unwrap();
        assert_eq!(found.iter().map(|ground| ground.face).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(found[1].base, (IBig::from(0), IBig::from(3)));
    }

    /// By a corner of 5 degrees a side 30 steps off along the lattice is 2.6 straight across: near enough to have the
    /// face over it as a ground. (By the steps alone it was found only once every level's near cut reached over it, and
    /// none could be cut: a review's find, 1 January 2027)
    #[test]
    fn a_side_near_straight_across_a_sharp_corner_is_near() {
        let at = |degrees: f64| [degrees.to_radians().cos(), degrees.to_radians().sin(), 0.0];
        let positions = [[0.0; 3], at(0.0), at(5.0), at(10.0)];
        let faces = vec![vec![0, 1, 2], vec![0, 2, 3]];
        let flat = crate::chart::Bilinear::new(&positions, &faces).unwrap();
        let mesh = Mesh::new(faces, flat.sigma_lo.clone(), flat.sigma_hi.clone(), vec![0.0; 2]).unwrap();
        let chart = Chart::Flat(&flat);
        let world = World::new(IBig::from(1024), 1.0, 0, IBig::from(300), IBig::from(300));
        let base = (IBig::from(30), IBig::from(600));
        let base_offset = world.offset(&chart, 0, &base.0, &base.1).unwrap();
        let (d, normal, height) = ([0.0; 2], Some([0.0, 0.0, 1.0]), 1.0);
        let below = Below { face: 0, base, d, base_offset, foot: base_offset, normal, height };
        let spaced = ground(&mesh, &chart, &world, 10, 2, &below).unwrap().across_sides();
        let sharp = 5f64.to_radians();
        let (long, apart) = (2.0 * (sharp / 2.0).sin(), sharp.sin());
        let right = [apart, apart / long, apart];
        assert!((0..3).all(|s| (spaced[s] - right[s]).abs() < 1e-9), "{spaced:?} not {right:?}");
        let found = |reach: f64| {
            let found = grounds(&mesh, &chart, &world, 10, 2, &below, reach).unwrap();
            found.iter().map(|ground| ground.face).collect::<Vec<_>>()
        };
        assert_eq!((found(5.0), found(5.5)), (vec![0], vec![0, 1]), "{} off", 30.0 * apart);
        // Ten such faces round the corner, the foot over the middle of one, 400 steps from it: the two beside it, and
        // all ten once what's in sight comes over those as well
        let positions: Vec<V3> = [[0.0; 3]].into_iter().chain((0..=10).map(|k| at(5.0 * k as f64))).collect();
        let faces: Vec<Vec<usize>> = (1..=10).map(|k| vec![0, k, k + 1]).collect();
        let flat = crate::chart::Bilinear::new(&positions, &faces).unwrap();
        let mesh = Mesh::new(faces, flat.sigma_lo.clone(), flat.sigma_hi.clone(), vec![0.0; 10]).unwrap();
        let chart = Chart::Flat(&flat);
        let world = World::new(IBig::from(1024), 1.0, 5, IBig::from(300), IBig::from(300));
        let base = (IBig::from(200), IBig::from(200));
        let base_offset = world.offset(&chart, 5, &base.0, &base.1).unwrap();
        let below = Below { face: 5, base, d, base_offset, foot: base_offset, normal, height };
        let count = |reach: f64| grounds(&mesh, &chart, &world, 10, 2, &below, reach).unwrap().len();
        assert_eq!([30.0, 50.0, 90.0, 100.0].map(count), [1, 3, 3, 10], "{} off each side", 200.0 * apart);
    }

    /// A near cut has all of its square's bars however sharp a corner the face's two sides meet at, and however much
    /// longer one is: the square is a long sliver across the cells there. (Gone by the cells of the box round it, up to
    /// 5 degrees there seemed to be too many, and the cut came out empty, the level drawn by nothing: a review's find, 1
    /// January 2027)
    #[test]
    fn a_near_cut_by_a_sharp_corner_has_all_its_bars() {
        let polygons = [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0];
        let bars = [crate::bars::Bars {
            kind: 0,
            mirror: false,
            polygons: &polygons,
            counts: &[4],
            codes: &[0],
            width: 4,
            span: 1.0,
            probe: &[],
        }];
        let degrees =
            [0.0, 0.05, 0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 10.0, 30.0, 90.0, 150.0, 176.0, 179.0, 179.9, 180.0];
        for (degrees, longer) in degrees.into_iter().flat_map(|a| [1.0, 2.0, 30.0, 300.0].map(|longer| (a, longer))) {
            let angle = f64::to_radians(degrees);
            let frame = [[1.0, 0.0, 0.0], [angle.cos() / longer, angle.sin() / longer, 0.0]];
            // (so many cells to the sight, and the widest the host asks for)
            for sight in [0.01, 1.0, 1.75, 2.4, 6.0, 11.0] {
                let square = Square::on_map(&frame, 1.25 * sight, (5.0 * sight).min(WIDEST));
                let found = near([0.3, 0.1], &square, 0.0, &bars, None, false, None);
                let (mut all, mut at) = (0.0, 0);
                for &size in &found.sizes {
                    all += super::area(&found.corners[at..at + size]);
                    at += size;
                }
                let whole = super::area(&square.corners());
                assert!((all - whole).abs() < 1e-6 * whole, "{degrees}, {longer}, {sight}: {all} of {whole}");
            }
        }
    }

    #[test]
    fn a_coarse_levels_bars_are_cut_to_the_face() {
        // A cell that's all one bar; the box 0.05 each way round the foot, and the face's second side 0.02 on
        let polygons = [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0];
        let bars = crate::bars::Bars {
            kind: 0,
            mirror: false,
            polygons: &polygons,
            counts: &[4],
            codes: &[0],
            width: 4,
            span: 1.0,
            probe: &[],
        };
        let found = near([0.3, 0.1], &Square::plain(0.05), 0.0, &[bars], None, false, Some(&[9.0, 0.02, 9.0, 9.0]));
        assert!((found.inside - 0.07 * 0.1).abs() < 1e-12 && found.cover && found.sizes == [4], "{found:?}");
        assert!(found.corners.iter().all(|c| c[0] <= 0.02 + 1e-12 && c[0] >= -0.05 - 1e-12));
        // (a triangle's long side: what's left is the box's corner under it)
        let bars = crate::bars::Bars {
            kind: 0,
            mirror: false,
            polygons: &polygons,
            counts: &[4],
            codes: &[0],
            width: 4,
            span: 1.0,
            probe: &[],
        };
        let found =
            near([0.3, 0.1], &Square::plain(0.05), 0.0, &[bars], None, true, Some(&[9.0, 0.0, 9.0, f64::INFINITY]));
        assert!((found.inside - 0.005).abs() < 1e-12 && found.cover && found.sizes == [3], "{found:?}");
        // (and the face nowhere in the box: nothing)
        let bars = crate::bars::Bars {
            kind: 0,
            mirror: false,
            polygons: &polygons,
            counts: &[4],
            codes: &[0],
            width: 4,
            span: 1.0,
            probe: &[],
        };
        let found = near([0.3, 0.1], &Square::plain(0.05), 0.0, &[bars], None, false, Some(&[9.0, -0.2, 9.0, 9.0]));
        assert!(found.inside == 0.0 && found.sizes.is_empty() && !found.cover);
    }

    #[test]
    fn a_coarse_levels_bars_cut_to_the_box_round_the_foot() {
        // A cell with one bar along its lower side (a quarter of it high), and the foot 0.3 and 0.1 from the point
        let polygons = [0.0, 0.0, 1.0, 0.0, 1.0, 0.25, 0.0, 0.25];
        let bars = crate::bars::Bars {
            kind: 0,
            mirror: false,
            polygons: &polygons,
            counts: &[4],
            codes: &[0],
            width: 4,
            span: 1.0,
            probe: &[],
        };
        let found = near([0.3, 0.1], &Square::plain(0.05), 0.0, &[bars], None, false, None);
        // (the box is inside the bar: the box itself, and it holds the view)
        assert!(found.cover && found.sizes == [4]);
        for corner in &found.corners {
            assert!((corner[0].abs() - 0.05).abs() < 1e-12 && (corner[1].abs() - 0.05).abs() < 1e-12, "{corner:?}");
        }
        // A box across the bar's upper side: cut there, and the cell under it gives its own bar's part, none
        let bars = crate::bars::Bars {
            kind: 0,
            mirror: false,
            polygons: &polygons,
            counts: &[4],
            codes: &[0],
            width: 4,
            span: 1.0,
            probe: &[],
        };
        let found = near([0.3, 0.2], &Square::plain(0.1), 0.0, &[bars], None, false, None);
        assert!(!found.cover && found.sizes == [4]);
        let top = found.corners.iter().map(|c| c[1]).fold(f64::NEG_INFINITY, f64::max);
        assert!((top - 0.05).abs() < 1e-12, "the bar's side is 0.05 over the foot: {top}");
        // The foot by the point itself: the bars of the cells round it, each its own part
        let bars = crate::bars::Bars {
            kind: 0,
            mirror: false,
            polygons: &polygons,
            counts: &[4],
            codes: &[0],
            width: 4,
            span: 1.0,
            probe: &[],
        };
        let found = near([0.0, 0.0], &Square::plain(0.1), 0.0, &[bars], None, false, None);
        assert_eq!(found.sizes, [4, 4], "the two cells over the point's line: {found:?}");
        // Cut at the squares round the foot: the same area in more pieces, none wider than its distance allows
        let bars = crate::bars::Bars {
            kind: 0,
            mirror: false,
            polygons: &polygons,
            counts: &[4],
            codes: &[0],
            width: 4,
            span: 1.0,
            probe: &[],
        };
        let whole = near([0.3, 0.1], &Square::plain(0.08), 0.0, &[bars], None, false, None);
        let bars = crate::bars::Bars {
            kind: 0,
            mirror: false,
            polygons: &polygons,
            counts: &[4],
            codes: &[0],
            width: 4,
            span: 1.0,
            probe: &[],
        };
        let split = near([0.3, 0.1], &Square::plain(0.08), 0.005, &[bars], None, false, None);
        let area = |found: &Near| {
            let (mut sum, mut at) = (0.0, 0);
            for &size in &found.sizes {
                let c = &found.corners[at..at + size];
                sum += (0..size)
                    .map(|k| c[k][0] * c[(k + 1) % size][1] - c[(k + 1) % size][0] * c[k][1])
                    .sum::<f64>()
                    .abs()
                    / 2.0;
                at += size;
            }
            sum
        };
        assert!(
            split.cover && split.sizes.len() == 1 + 4 * 2 && (area(&split) - area(&whole)).abs() < 1e-12,
            "{:?} pieces, area {} of {}",
            split.sizes.len(),
            area(&split),
            area(&whole)
        );
        // split(): the same area in parts no more than a step across
        let bar = [[-0.3, 0.1], [1.2, 0.1], [1.2, 0.35], [-0.3, 0.6]];
        let parts = super::split(&bar, 0.25);
        let size = |c: &[[f64; 2]]| {
            (0..c.len())
                .map(|k| c[k][0] * c[(k + 1) % c.len()][1] - c[(k + 1) % c.len()][0] * c[k][1])
                .sum::<f64>()
                .abs()
                / 2.0
        };
        assert!((parts.iter().map(|part| size(part)).sum::<f64>() - size(&bar)).abs() < 1e-12, "{parts:?}");
        for part in &parts {
            for axis in 0..2 {
                let (lo, hi) = part
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p[axis]), hi.max(p[axis])));
                assert!(hi - lo <= 0.25 + 1e-12, "{part:?}");
            }
        }
        assert_eq!(super::split(&bar, 4.0).len(), 2, "a bar over one line is two parts");
        let mut at = 0;
        for &size in &split.sizes {
            let c = &split.corners[at..at + size];
            at += size;
            let nearest = c.iter().map(|p| p[0].abs().max(p[1].abs())).fold(f64::INFINITY, f64::min);
            let widest = c
                .iter()
                .flat_map(|p| c.iter().map(move |q| (p[0] - q[0]).abs().max((p[1] - q[1]).abs())))
                .fold(0.0, f64::max);
            assert!(widest <= 8.0 * nearest.max(0.005) + 1e-12, "a piece {widest} across, {nearest} from the foot");
        }
    }

    /// A near cut's square is as wide as asked in the map, both ways, however long a step of the level's plane is either
    /// way or leans: the floor's box was as many steps each way, at most 4 times as many as the longer asks, and by faces
    /// more unlike than that its bars ended before the sight did (1 January 2027). And it holds no more of the level than
    /// it's allowed.
    #[test]
    fn a_near_cuts_square_is_as_wide_in_the_map_both_ways() {
        // (a bar all over every cell, and so all over the square)
        let polygons = [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0];
        let bars = [crate::bars::Bars {
            kind: 0,
            mirror: false,
            polygons: &polygons,
            counts: &[4],
            codes: &[0],
            width: 4,
            span: 1.0,
            probe: &[],
        }];
        let area = |polygon: &[V3]| {
            let n = polygon.len();
            let twice = (1..n - 1).fold([0.0; 3], |sum: V3, k| {
                let (a, b) = (
                    [0, 1, 2].map(|c| polygon[k][c] - polygon[0][c]),
                    [0, 1, 2].map(|c| polygon[k + 1][c] - polygon[0][c]),
                );
                [
                    sum[0] + a[1] * b[2] - a[2] * b[1],
                    sum[1] + a[2] * b[0] - a[0] * b[2],
                    sum[2] + a[0] * b[1] - a[1] * b[0],
                ]
            });
            norm(twice) / 2.0
        };
        let reach = 2.0;
        // (a step's length each way, and how far the second leans)
        for (x, y, lean) in [(3.0, 3.0, 0.0), (8.0, 0.8, 0.0), (0.2, 6.0, 0.4), (5.0, 0.3, 0.9), (1e200, 1e199, 0.3)] {
            let far = f64::max(x, y) / 5.0;
            let frame: [V3; 2] =
                [[0.6 * x, 0.0, 0.8 * x], [lean * 0.6 * y, (1.0 - lean * lean).sqrt() * y, lean * 0.8 * y]];
            let (x, y) = ([0, 1, 2].map(|c| frame[0][c] / far), [0, 1, 2].map(|c| frame[1][c] / far));
            let square = Square::on_map(&frame, reach * far, 1e6);
            assert!((square.reach() / far - reach).abs() < 1e-9, "{frame:?}: {} across", square.reach() / far);
            // The square's corners, and all that's cut of the level, on the map: its sides `reach` off, its corners
            // that times the square root of 2, and as much of the level as it holds
            let on_map = |p: &[f64; 2]| [0, 1, 2].map(|c| p[0] * x[c] + p[1] * y[c]);
            for corner in square.corners() {
                assert!((norm(on_map(&corner)) - reach * 2f64.sqrt()).abs() < 1e-9, "{frame:?}: {corner:?}");
            }
            let found = near([0.3, 0.1], &square, 0.1 * square.half, &bars, None, false, None);
            let (mut all, mut at) = (0.0, 0);
            for &size in &found.sizes {
                all += area(&found.corners[at..at + size].iter().map(on_map).collect::<Vec<_>>());
                at += size;
            }
            assert!((all - 4.0 * reach * reach).abs() < 1e-6, "{frame:?}: {all} cut of {}", 4.0 * reach * reach);
            // No more of the level than it may hold, and then as wide both ways still
            let least = Square::on_map(&frame, reach * far, 0.01);
            let corners = least.corners().map(|corner| norm(on_map(&corner)));
            assert!(super::area(&least.corners()) <= 0.02 * 0.02 * (1.0 + 1e-9), "{frame:?}: {least:?}");
            assert!(corners.iter().all(|c| (c - corners[0]).abs() < 1e-9 * corners[0]), "{frame:?}: {corners:?}");
            // How far a round place of its half side goes, and a tile it comes by
            let out = (0..3600).map(|k| (k as f64 * std::f64::consts::TAU / 3600.0).sin_cos());
            let out = out.map(|(sin, cos)| square.place([square.half * cos, square.half * sin]));
            let most = out.map(|p| p[0].hypot(p[1])).fold(0.0, f64::max);
            assert!((square.furthest() - most).abs() < 1e-3 * most, "{frame:?}: {} not {most}", square.furthest());
            assert!(square.near(square.corners()[0], 0.0) || square.near(square.corners()[0], 1e-9 * most));
            assert!(!square.near(square.corners()[0].map(|c| 1.1 * c), 0.0));
        }
        // Steps that are as long and at right angles: as many of them each way as of the map's units, to the last digit
        let square = Square::on_map(&[[4.0, 0.0, 0.0], [0.0, 0.0, 4.0]], 3.0, 10.0);
        assert_eq!(Square { unit: 1.0, ..square }, Square::plain(0.75));
        assert_eq!(square.furthest(), 0.75);
        // No steps at all, or both along one line: a square all the same, no numbers that aren't
        for frame in [[[0.0; 3]; 2], [[1.0, 0.0, 0.0], [2.0, 0.0, 0.0]]] {
            let square = Square::on_map(&frame, 1.0, 4.0);
            let found = square.corners().iter().flatten().all(|c| c.is_finite() && c.abs() <= 4.0 / LEAST_UNLIKE);
            assert!(found && square.half > 0.0, "{square:?}");
        }
    }

    #[test]
    fn the_levels_lattices_nest_far_past_a_floats_digits() {
        // A world 300 levels deep: the base's numbers have 90 digits, and each level's point is a point of the next
        let levels = 300;
        let base = IBig::from(3).pow(180) % IBig::from(2).pow(levels as usize);
        let mut ground = ground_of((0, 0), [0.37, 0.12], levels);
        ground.base = (base.clone(), &base / IBig::from(7));
        let mut finer: Option<Lattice> = None;
        for d in (280..=310).rev() {
            let found = ground.level(d);
            assert!(
                found.foot[0].abs() <= 0.5 && found.foot[1].abs() <= 0.5,
                "level {d}: the foot {:?} cells off",
                found.foot
            );
            assert!(found.room > 1e9, "level {d}: {} cells to a side", found.room);
            if let Some(next) = finer {
                // The finer level's point is a whole number of half cells of this one from its point
                for (side, c) in [(found.eu, 0), (found.ev, 1)] {
                    let apart = (next.origin[c] - found.origin[c]) / (0.5 * side[c]);
                    assert!((apart - apart.round()).abs() < 1e-9, "levels {d} and {}: {apart} half cells apart", d + 1);
                }
            }
            finer = Some(found);
        }
    }
}
