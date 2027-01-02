//! Which of a level's tiles are near the drone: the step every build of a substitution map's floor and frames
//! starts from.
//!
//! A level's tiles are small whole numbers from their faces' roots ([`crate::level::Tiles`]); a root is an exact
//! ring point, placed on the map once (its place and its face's (u, v)). Shallow, tiles are tested by their map
//! places, all faces at once (float64 has them to far under a unit). Deep, each face's tiles are tested in the
//! face's ideal coordinates, in the level's units, from the point below as that face sees it (exactly, once a
//! face), which never overflows however big the level's tiles are in map units; then by their map places too,
//! where those are good enough.
//!
//! On a smooth chart ([`Chart::Smooth`]) the same, its points worked out by its trees: a call may stop at
//! [`Stop::Need`], and is made again once what it names is given.

use crate::chart::{Bilinear, Chart, V3};
use crate::level::Tiles;
use crate::mesh::Mesh;
use crate::numbers::{Element, ExactPoint, Q5, int_float, ldexp, over_one, quotient, rest_inside, sqrt_quotient};
use crate::rule::Rule;
use crate::smooth::{Kind, Stop, of_float};
use dashu::base::UnsignedAbs;
use dashu::integer::IBig;
use dashu::rational::{RBig, Relaxed};
use std::cell::OnceCell;
use std::collections::BTreeMap;

/// Shallower than this many loops, levels are placed in float64 from the mesh's own coordinates and tested by
/// their map places; deeper, exactly, a face at a time.
pub const FLOAT_N: i64 = 24;
/// The tiles kept are placed (to drop those out of the window) only when there are more than this many.
pub const FEW_KEPT: usize = 32;
/// A kept level keeps at least the tiles within this many of its tiles of the point below.
pub const MIN_KEEP: f64 = 0.25;
/// The most tiles a level keeps: the nearest, past that.
pub const MAX_TILES: usize = 60000;
/// A face's sides' offsets are worked out in float64 while its corners' coefficients are under this.
pub const FLOAT_SIDES: i64 = 1 << 20;

/// What a map's faces are to its substitution rule (the rule's frame on each face), as plain data.
#[derive(Debug, Clone)]
pub struct Frames {
    /// Whether tiles are cut to their faces (a rule whose tiles straddle faces: each face has a polygon then)
    pub clip: bool,
    /// Each face's second side in its ideal frame (its first is along 1): as floats, and exactly (y over the
    /// ring's stretch)
    pub ev_x: Vec<f64>,
    pub ev_y: Vec<f64>,
    pub q_ev_x: Vec<Q5>,
    pub q_ev_y: Vec<Q5>,
    /// How far a step in a face's frame moves its point, at least and at most
    pub sigma: Vec<f64>,
    pub sigma_hi: Vec<f64>,
    /// Clipped rules: each face's corners in its frame (ring points), its sides' outward unit normals and lengths
    pub polygon: Vec<Vec<Element>>,
    pub side_normals: Vec<[[f64; 2]; 4]>,
    pub side_lengths: Vec<[f64; 4]>,
}

impl Frames {
    /// Ideal offsets (floats, any units) as offsets of face f's (u, v) in the same units: across the face's skewed
    /// frame (its ev_x, ev_y), as each level's places and roots are stepped onto the chart
    pub fn uv_float(&self, f: usize, dx: f64, dy: f64) -> (f64, f64) {
        let dv = dy / self.ev_y[f];
        (dx - dv * self.ev_x[f], dv)
    }
}

/// Where the drone's world is: its level, its units, and its anchor's exact place in the mesh's units.
#[derive(Debug, Clone)]
pub struct World {
    pub n: i64,
    pub rho: f64,
    pub anchor: ExactPoint,
}

impl World {
    /// The tick's world ([`crate::below::World`]: N cells across a face, its anchor a lattice point) as the levels
    /// take it: `levels` is its n (N = 2^n on a rule's map), the host's to say, and its anchor's exact point is
    /// worked out here once (a smooth chart may need something given first)
    pub fn of(world: &crate::below::World, chart: &Chart, levels: i64) -> Result<World, Stop> {
        Ok(World { n: levels, rho: world.rho, anchor: world.anchor_point(chart)? })
    }
}

/// An exact point of the mesh's units (a chart's point_apart()) from the anchor's, in map units (rho 2^n the mesh's),
/// each coordinate rounded once. In whole numbers never brought to lowest terms: only the float is wanted, and a level
/// a thousand down has numbers thousands of bits long, whose greatest common divisors were a tenth of its builds
pub(crate) fn offset_of(point: &[[Relaxed; 2]; 3], anchor: &ExactPoint, n: i64, rho: f64) -> V3 {
    let n = n.max(0) as usize;
    let anchor_under = (&anchor.d).unsigned_abs();
    [0, 1, 2].map(|k| {
        let [a, b] = &point[k];
        let (a, from, under) = over_one((a.numerator(), a.denominator()), (&anchor.x[k], &anchor_under));
        let top = a - from;
        rho * if b.is_zero() {
            quotient(&(top << n), &IBig::from(under))
        } else {
            let (top, b, under) = over_one((&top, &under), (b.numerator(), b.denominator()));
            sqrt_quotient(&(top << n), &(b << n), 5, &IBig::from(under), 64)
        }
    })
}

/// A face's root: an exact point of the level, and once placed, its map place and the face's (u, v) there.
#[derive(Debug, Clone, PartialEq)]
pub struct Root {
    pub tau: Element,
    pub placed: Option<Placed>,
}

/// A root placed: its map place, and the face's (u, v) there, each as its nearest float (`uv`) and what it's past that
/// (`rest`: [`Smooth::step`]'s).
///
/// [`Smooth::step`]: crate::smooth::Smooth::step
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub place: V3,
    pub uv: [f64; 2],
    pub rest: [f64; 2],
}

/// The point below as a face near it sees it: its ideal point (x, and y over the stretch), and what the step onto
/// that face's patch left over (map units).
#[derive(Debug, Clone)]
pub struct Center {
    pub x: Q5,
    pub y: Q5,
    pub extra: f64,
}

/// What can't be kept: arrays that don't fit, or a face the map doesn't have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadLevel(pub String);

impl From<BadLevel> for Stop {
    fn from(error: BadLevel) -> Stop {
        Stop::Bad(error.0)
    }
}

/// A flat chart's stop as a [`BadLevel`] (it never needs anything given).
pub(crate) fn bad_of(stop: Stop) -> BadLevel {
    match stop {
        Stop::Bad(text) => BadLevel(text),
        other => BadLevel(format!("{other:?}")),
    }
}

/// The tiles kept, and what was found out on the way.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    /// The rows of the level's tiles kept, in order
    pub rows: Vec<usize>,
    /// How far round the point below the kept tiles cover (map units)
    pub window: f64,
    /// The roots placed on the way (their faces)
    pub placed: Vec<i64>,
    /// Whether none of the tiles was the level's own to begin with (a rule whose tiles are cut to their faces: none
    /// could reach its face), or it had none: nothing was looked at then
    pub none_its_own: bool,
}

fn whole(x: &IBig) -> RBig {
    RBig::from(x.clone())
}

/// A ring point's x, and its y over the stretch, exactly.
pub(crate) fn exact_xy(rule: &Rule, z: &Element) -> (Q5, Q5) {
    let ((px, qx), (py, qy)) = rule.ring.xy_parts(z);
    let quarter = |v: &IBig| whole(v) / RBig::from(4);
    (Q5::new(quarter(&px), quarter(&qx)), Q5::new(quarter(&py), quarter(&qy)))
}

/// A face's ideal point `seen` (the point below as that face sees it) in level d's own units from the level's root
/// on the face, `tau` (`grow` = LAMBDA^d): exactly, rounded once (x, and y times the stretch). The point below's
/// place on a face for every level near it each tick (sub_ground::below_at()), for the giant levels' bars
/// (rule_giants), and for the tiles a deep level keeps (keep_near()).
pub fn place_from_root(rule: &Rule, seen: &Center, tau: &Element, grow: &Q5) -> [f64; 2] {
    let (x, y) = exact_xy(rule, tau);
    [seen.x.times_less(grow, &x), seen.y.times_less(grow, &y) * rule.ring.stretch]
}

/// A 3 x 2 matrix's (two columns') greatest singular value: the most it stretches a unit vector
fn greatest(columns: [V3; 2]) -> f64 {
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (a, b, c) = (dot(columns[0], columns[0]), dot(columns[0], columns[1]), dot(columns[1], columns[1]));
    ((a + c) / 2.0 + (((a - c) / 2.0).powi(2) + b * b).sqrt()).sqrt()
}

/// A 2 x 2 matrix's (rows') greatest singular value
fn greatest_2(m: [[f64; 2]; 2]) -> f64 {
    greatest([[m[0][0], m[1][0], 0.0], [m[0][1], m[1][1], 0.0]])
}

fn norm3(a: V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// A level being trimmed: its tiles as they came (rows of the caller's arrays), and its roots.
pub struct Level<'a> {
    pub d: i64,
    /// Map units per ideal unit of the level
    pub scale: f64,
    pub tiles: &'a Tiles,
    /// Each tile's place from its face's root as floats (x, y), as the caller has them
    pub rel: &'a [[f64; 2]],
    pub roots: BTreeMap<i64, Root>,
}

pub(crate) struct Ctx<'a> {
    pub(crate) rule: &'a Rule,
    pub(crate) chart: &'a Chart<'a>,
    pub(crate) frames: &'a Frames,
    world: &'a World,
    /// Whether its tiles are placed in floats: in a shallow world, and a level said to be coarse enough in a deep one
    /// ([`by_floats`])
    floats: bool,
    d: i64,
    /// The level's tile size in level 0's (worked out once: it's whole-number work, and asked for every tile)
    pub(crate) small: f64,
    /// The same exactly, worked out when a root is first placed exactly
    shrink: OnceCell<Q5>,
}

/// A ring point of level d (from nowhere: a root, or a root and a corner from it) as face f's (u, v), exactly.
fn uv_exact(rule: &Rule, frames: &Frames, f: usize, z: &Element, shrink: &Q5) -> Result<(Q5, Q5), BadLevel> {
    let (x, y) = exact_xy(rule, z);
    let v = y.div(&frames.q_ev_y[f]).ok_or_else(|| BadLevel(format!("face {f} has no height")))?;
    let u = x.sub(&v.mul(&frames.q_ev_x[f]));
    Ok((u.mul(shrink), v.mul(shrink)))
}

/// How far `at` (units of a level from face f's corner 0, `small` one in the face's parameters) is from either end of
/// each of the face's two ways, as [`crate::mesh::Mesh::off_corner`] takes it
pub(crate) fn ends_from(frames: &Frames, f: i64, at: [f64; 2], small: f64) -> [[f64; 2]; 2] {
    let (u, v) = frames.uv_float(f as usize, at[0], at[1]);
    [u, v].map(|way| [way * small, 1.0 - way * small])
}

/// How far a ring point of level d on face f is from either end of each of the face's two ways: u and 1 - u, v and
/// 1 - v, each rounded once
pub(crate) fn ends(rule: &Rule, frames: &Frames, f: i64, tau: &Element, shrink: &Q5) -> Result<[[f64; 2]; 2], Stop> {
    if f < 0 || f as usize >= frames.ev_y.len() {
        return Err(Stop::Bad(format!("face {f} of {}", frames.ev_y.len())));
    }
    let (u, v) = uv_exact(rule, frames, f as usize, tau, shrink)?;
    Ok([u, v].map(|way| [way.float(), Q5::one().sub(&way).float()]))
}

impl<'a> Ctx<'a> {
    pub(crate) fn new(rule: &'a Rule, chart: &'a Chart<'a>, frames: &'a Frames, world: &'a World, d: i64) -> Self {
        let floats = world.n < FLOAT_N;
        Ctx { rule, chart, frames, world, floats, d, small: rule.shrink_float(d, 0), shrink: OnceCell::new() }
    }

    /// A root's (face f's, the ring point tau) map place and (u, v): exactly from the anchor deep down, in float64
    /// from the mesh's own coordinates shallow.
    fn root_place(&self, f: i64, tau: &Element) -> Result<Placed, Stop> {
        let face = f as usize;
        if self.floats {
            let (x, y) = self.rule.ring.xy_float(tau);
            let scale = self.small;
            let (du, dv) = self.frames.uv_float(face, x, y);
            let (ur, vr) = (du * scale, dv * scale);
            let mesh = self.chart.points(&[f], &[ur], &[vr])?[0];
            let anchor = self.world.anchor.float(&IBig::ONE);
            let unit = self.world.rho * ldexp(1.0, self.world.n);
            Ok(Placed { place: [0, 1, 2].map(|k| unit * (mesh[k] - anchor[k])), uv: [ur, vr], rest: [0.0; 2] })
        } else {
            // The root as the face's (u, v), exactly
            let shrink = self.shrink.get_or_init(|| self.rule.q_grow(-self.d));
            let (u, v) = uv_exact(self.rule, self.frames, face, tau, shrink)?;
            // Its place from the anchor's, in map units
            let point = self.chart.point_apart(face, &u, &v)?;
            let place = offset_of(&point, &self.world.anchor, self.world.n, self.world.rho);
            let uv = [u.float(), v.float()];
            let past = |way: &Q5, float: f64| Ok::<_, Stop>(way.sub(&Q5::new(of_float(float)?, RBig::ZERO)).float());
            let mut rest = [past(&u, uv[0])?, past(&v, uv[1])?];
            if matches!(self.chart, Chart::Smooth(smooth) if smooth.kinds[face] == Kind::Triangle) {
                rest = rest_inside(uv, rest, Q5::one().sub(&u).sub(&v).float());
            }
            Ok(Placed { place, uv, rest })
        }
    }

    /// A level's face's root placed, once (by floats in a deep world: for now, the level's own place for it exact).
    pub(crate) fn place_root(&self, level: &mut Level, f: i64, placed: &mut Vec<i64>) -> Result<Placed, Stop> {
        let root = level.roots.get(&f).ok_or_else(|| BadLevel(format!("no root for face {f}")))?;
        if let Some(found) = root.placed {
            return Ok(found);
        }
        let found = self.root_place(f, &root.tau)?;
        if self.floats && self.world.n >= FLOAT_N {
            return Ok(found);
        }
        level.roots.get_mut(&f).unwrap().placed = Some(found);
        placed.push(f);
        Ok(found)
    }

    /// How far a level's face's root is from either end of each of the face's two ways (u and 1 - u, v and 1 - v), each
    /// to its own last digit
    fn root_ends(&self, level: &Level, f: i64) -> Result<[[f64; 2]; 2], Stop> {
        let root = level.roots.get(&f).ok_or_else(|| BadLevel(format!("no root for face {f}")))?;
        if self.floats {
            return Ok(ends_from(self.frames, f, self.rule.ring.xy_float(&root.tau).into(), self.small));
        }
        ends(self.rule, self.frames, f, &root.tau, self.shrink.get_or_init(|| self.rule.q_grow(-self.d)))
    }

    /// Ideal points of tiles (level units, from each one's face's root; their faces' roots placed in `params`) as
    /// map points, all in one walk of the chart (a smooth chart steps a face's tiles from one point of it at once,
    /// in the order given, as the host's do).
    pub(crate) fn map_points(
        &self,
        level: &Level,
        faces: &[i64],
        params: &BTreeMap<i64, Placed>,
        ideal: &[[f64; 2]],
    ) -> Result<Vec<V3>, Stop> {
        let count = faces.len();
        let (mut ur, mut vr, mut rest, mut du, mut dv) = (
            Vec::with_capacity(count),
            Vec::with_capacity(count),
            Vec::with_capacity(count),
            Vec::with_capacity(count),
            Vec::with_capacity(count),
        );
        for (t, &face) in faces.iter().enumerate() {
            let f = face as usize;
            let root = &params[&face];
            ur.push(root.uv[0]);
            vr.push(root.uv[1]);
            rest.push(root.rest);
            let (step_u, step_v) = self.frames.uv_float(f, ideal[t][0], ideal[t][1]);
            dv.push(step_v);
            du.push(step_u);
        }
        let offsets = self.chart.steps(faces, &ur, &vr, &rest, &du, &dv, 1, self.rule.small(self.d), None)?;
        Ok((0..count)
            .map(|t| {
                let place = params[&faces[t]].place;
                [0, 1, 2].map(|k| place[k] + level.scale * offsets[3 * t + k])
            })
            .collect())
    }

    /// A face's sides' distances from its root (the level's units): for a point p inside, normal . p <= offset on
    /// every side (a triangle's last side twice). Exactly once its corners are big: deep down a face's corners are
    /// far bigger than the tiles' places near the drone, and a distance from floats of them would be all rounding.
    fn side_offsets(&self, level: &Level, f: i64, grow: &Element) -> Result<[f64; 4], BadLevel> {
        let root = &level.roots.get(&f).ok_or_else(|| BadLevel(format!("no root for face {f}")))?.tau;
        sides_from(self.rule, self.frames, f, root, grow)
    }
}

/// A face's sides' distances from a root of its (see [`side_offsets`]); `grow` is the loop factor to the level's
/// power.
pub(crate) fn sides_from(
    rule: &Rule,
    frames: &Frames,
    f: i64,
    root: &Element,
    grow: &Element,
) -> Result<[f64; 4], BadLevel> {
    let face = f as usize;
    let polygon = frames.polygon.get(face).ok_or_else(|| BadLevel(format!("no polygon for face {f}")))?;
    let ring = &rule.ring;
    let corners: Vec<Element> = polygon.iter().map(|c| ring.sub(&ring.mul(grow, c), root)).collect();
    let n = corners.len();
    let mut out = [0.0; 4];
    let limit = IBig::from(FLOAT_SIDES);
    let small = corners.iter().flatten().all(|c| c < &limit && c > &-limit.clone());
    for i in 0..n {
        out[i] = if small {
            let c = [0, 1, 2, 3].map(|j| int_float(&corners[i][j]));
            let dot = |basis: &[f64; 4]| c[0] * basis[0] + c[1] * basis[1] + c[2] * basis[2] + c[3] * basis[3];
            let normal = frames.side_normals[face][i];
            normal[0] * dot(&rule.basis_x) + normal[1] * dot(&rule.basis_y)
        } else {
            // normal . a = (ey ax - ex ay) / |e|, exactly
            let e = ring.sub(&polygon[(i + 1) % n], &polygon[i]);
            let (ex, ey) = exact_xy(rule, &e);
            let (ax, ay) = exact_xy(rule, &corners[i]);
            ey.mul(&ax).sub(&ex.mul(&ay)).float() * ring.stretch / frames.side_lengths[face][i]
        };
    }
    for i in n..4 {
        out[i] = out[n - 1];
    }
    Ok(out)
}

fn face_of(f: i64, chart: &Bilinear, frames: &Frames) -> Result<usize, BadLevel> {
    if f < 0 || f as usize >= chart.len() || f as usize >= frames.ev_y.len() {
        return Err(BadLevel(format!("face {f} of {}", chart.len())));
    }
    Ok(f as usize)
}

/// Roots of level d (each a face and its ring point) placed: each one's map place and its face's (u, v) there.
/// Deep down this is exact work, a face at a time: the most of a giant level's frames.
pub fn place_roots(
    rule: &Rule,
    chart: &Bilinear,
    frames: &Frames,
    world: &World,
    d: i64,
    roots: &[(i64, Element)],
) -> Result<Vec<(V3, f64, f64)>, BadLevel> {
    let flat = Chart::Flat(chart);
    let ctx = Ctx::new(rule, &flat, frames, world, d);
    roots
        .iter()
        .map(|(f, tau)| {
            face_of(*f, chart, frames)?;
            let Placed { place, uv: [u, v], .. } = ctx.root_place(*f, tau).map_err(bad_of)?;
            Ok((place, u, v))
        })
        .collect()
}

/// For roots of level d of a rule whose tiles are cut to their faces: each one's face's sides' distances from it
/// (the level's units): for a point p inside the face, normal . p <= offset on every side (a triangle's last side
/// twice).
pub fn side_offsets(rule: &Rule, frames: &Frames, d: i64, roots: &[(i64, Element)]) -> Result<Vec<[f64; 4]>, BadLevel> {
    let grow = rule.power(d);
    if grow.shift != 0 {
        return Err(BadLevel(format!("level {d} has no whole power of the loop factor")));
    }
    roots
        .iter()
        .map(
            |(f, tau)| {
                if *f < 0 { Err(BadLevel(format!("face {f}"))) } else { sides_from(rule, frames, *f, tau, &grow.c) }
            },
        )
        .collect()
}

/// A ring point of level d on face f (z: its root and its place from it, added) in the mesh's units, exactly, on any
/// chart (a smooth one's asks for what it lacks)
pub fn exact_point_on(
    rule: &Rule,
    chart: &Chart,
    frames: &Frames,
    d: i64,
    f: i64,
    z: &Element,
) -> Result<[Q5; 3], Stop> {
    if f < 0 || f as usize >= chart.len() || f as usize >= frames.ev_y.len() {
        return Err(Stop::Bad(format!("face {f} of {}", chart.len())));
    }
    let (u, v) = uv_exact(rule, frames, f as usize, z, &rule.q_grow(-d)).map_err(|error| Stop::Bad(error.0))?;
    chart.point_q5(f as usize, &u, &v)
}

/// The tiles of a level whose pieces come within `window` (map units) of the point below (`center`, map units; deep
/// down also `centers`: the point below as each face near it sees it).
pub fn keep_near(
    rule: &Rule,
    chart: &Chart,
    frames: &Frames,
    world: &World,
    level: &mut Level,
    centers: &BTreeMap<i64, Center>,
    window: f64,
    center: V3,
) -> Result<Kept, Stop> {
    kept_near(rule, chart, frames, world, level, centers, window, center, None, None, false).map(|(kept, _)| kept)
}

/// A tile's middle from its face's root (level units)
pub(crate) fn middle_of(rule: &Rule, tiles: &Tiles, rel: &[[f64; 2]], t: usize) -> [f64; 2] {
    middle_at(rule, tiles.kind[t], tiles.rot[t], tiles.mirror[t], rel[t])
}

/// The middle of a tile of that kind, turn and mirroring at `rel` from its face's root (level units)
pub(crate) fn middle_at(rule: &Rule, kind: i8, rot: i8, mirror: bool, rel: [f64; 2]) -> [f64; 2] {
    let turn = rule.orient[rot as usize][mirror as usize];
    let middle = rule.middles[kind as usize];
    [
        rel[0] + (turn[0][0] * middle[0] + turn[0][1] * middle[1]),
        rel[1] + (turn[1][0] * middle[0] + turn[1][1] * middle[1]),
    ]
}

/// How many points round a tile's middle [`tile_reaches`] places, evenly round it
const RING: usize = 8;
/// ... and how many times the farthest of them its reach is taken as: what lies between them (an eighth of a turn
/// off a straight stretch's longest way, 8% more) and the surface's bend across the tile
const RING_MARGIN: f64 = 1.5;
/// How far a point within a ring may be off the ring's quadratic ([`Ring::guess`]), in times the most its points are:
/// the most seen was 2.2 times, where the ring is a face of the mesh and its quadratic no use (rings of level 0 on the
/// smooth Darb torus), 1.2 times elsewhere (some 500 cuts of the soak of 20 December 2026, its flight followed again)
const RING_SLACK: f64 = 3.0;
/// ... and the least it's taken to be off, in times the ring's farthest point: its points are placed in floats, off by
/// some 5e-9 of that at the finest a test cuts (level 35 of the sphere Penrose map), more than the misfit there
const RING_NOISE: f64 = 1e-3;

/// A tile's surroundings as the RING points round it found them ([`tile_reaches`]): its middle's place (map units), how
/// far what lies within the ring reaches from there (RING_MARGIN times its farthest point, `far`), and the surface about
/// the middle as the ring has it, a quadratic in level units from it (`frame`: map units a level unit along the face's
/// ideal x and y; `curve`: xx, xy, yy, map units a level unit squared), off the ring's points by `stray` at most. Or
/// a ring carried down from its parent tile's ([`Ring::carried`]: `carried`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    pub at: V3,
    pub reach: f64,
    pub far: f64,
    pub frame: [V3; 2],
    pub curve: [V3; 3],
    pub stray: f64,
    pub carried: bool,
}

impl Ring {
    /// The surface (x, y) level units from the middle as the ring has it (map units)
    pub fn surface_at(&self, d: [f64; 2]) -> V3 {
        let ([ex, ey], [xx, xy, yy]) = (self.frame, self.curve);
        let (x, y) = (d[0], d[1]);
        std::array::from_fn(|k| {
            self.at[k] + ex[k] * x + ey[k] * y + 0.5 * (xx[k] * x * x + 2.0 * xy[k] * x * y + yy[k] * y * y)
        })
    }

    /// Where a point `d` level units from the middle is as the ring has it, and how far off that may be (map units):
    /// RING_SLACK times the most its points are off its quadratic, while that's no more than RING_MARGIN allows the
    /// ring itself past its farthest point (None past that: a tile across several of the mesh's faces, whose
    /// parameters bend where they meet, is no quadratic)
    pub fn guess(&self, d: [f64; 2]) -> Option<(V3, f64)> {
        self.trusted().then(|| (self.surface_at(d), self.slack()))
    }

    /// How far a point within the ring may be off its quadratic: RING_SLACK times its stray, RING_NOISE of its
    /// farthest point at least
    fn slack(&self) -> f64 {
        (RING_SLACK * self.stray).max(RING_NOISE * self.far)
    }

    /// Whether the ring's quadratic places a point within it ([`Ring::guess`]: its slack small enough)
    pub fn trusted(&self) -> bool {
        self.slack() <= (RING_MARGIN - 1.0) * self.far
    }

    /// The ring of a tile within this one's (a child's, a level down), as this one's quadratic has it: its middle `f`
    /// level units from this one's, a level unit of its own `up` times one of this one's (a turn and a scale), its ring
    /// `out` of its own level units round. Its quadratic is this one's, so it's off the surface by what this one's
    /// guesses may be (`off`), and its reach RING_MARGIN times its farthest point by that quadratic and 2 `off` (what
    /// the point and its middle may each be off), and `off` more (its middle's): all the ring placed would reach
    /// lies within it. None if this ring isn't trusted, or that one wouldn't be (its off grows with each level carried,
    /// against a tile smaller each time: its parent's ring placed again, its own carried from that, sub_ground's
    /// Children::of()).
    pub fn carried(&self, f: [f64; 2], up: [[f64; 2]; 2], out: f64) -> Option<Ring> {
        if !self.trusted() {
            return None;
        }
        let [xx, xy, yy] = self.curve;
        let second = |k: usize, l: usize| match (k, l) {
            (0, 0) => xx,
            (1, 1) => yy,
            _ => xy,
        };
        // (the quadratic's slope at f, then the tile's own units' (p = up e): its frame up^T slope, its curve up^T C up)
        let slope =
            [0, 1].map(|k| [0, 1, 2].map(|a| self.frame[k][a] + second(k, 0)[a] * f[0] + second(k, 1)[a] * f[1]));
        let frame = [0, 1].map(|j| [0, 1, 2].map(|a| slope[0][a] * up[0][j] + slope[1][a] * up[1][j]));
        let turned = |p: usize, q: usize| -> V3 {
            [0, 1, 2].map(|a| (0..2).map(|k| (0..2).map(|l| up[k][p] * second(k, l)[a] * up[l][q]).sum::<f64>()).sum())
        };
        let off = self.slack();
        let curve = [turned(0, 0), turned(0, 1), turned(1, 1)];
        let mut ring =
            Ring { at: self.surface_at(f), reach: 0.0, far: 0.0, frame, curve, stray: off / RING_SLACK, carried: true };
        ring.far = (0..RING)
            .map(|k| {
                let (sin, cos) = (std::f64::consts::TAU * k as f64 / RING as f64).sin_cos();
                let p = ring.surface_at([out * cos, out * sin]);
                norm3([p[0] - ring.at[0], p[1] - ring.at[1], p[2] - ring.at[2]])
            })
            .fold(0.0, f64::max);
        ring.reach = RING_MARGIN * (ring.far + 2.0 * off) + off;
        ring.trusted().then_some(ring)
    }

    /// How far from where this ring's quadratic has a child's middle ([`Ring::guess`]; `f` and `up` as for
    /// [`Ring::carried`]) what lies within `out` of the child's own level units reaches at most: the quadratic's slope
    /// there times `out` (its greatest stretch) and its curve, which is more than the farthest of the points
    /// Ring::carried() samples, RING_MARGIN times with 2 `off` and `off` more as there. Whether the child's own ring
    /// would be trusted for its own children's guesses doesn't matter to how far it reaches. None if this ring isn't
    /// trusted.
    ///
    /// A tile's reach by its face's greatest stretch anywhere (sigma_hi) kept some 30 times the tiles a rung's window
    /// holds, by their own rings, on the smooth Darb torus (24,500 kept at level 5 where some 50 reach the window;
    /// 18,000 at level 4, 6,000 at level 3: a level unit there stretches from 0.175 to 33 map units within a face);
    /// those kept were the next level's parents, every one listed, ringed and cut again (20 December 2026).
    pub fn child_reach(&self, f: [f64; 2], up: [[f64; 2]; 2], out: f64) -> Option<f64> {
        if !self.trusted() {
            return None;
        }
        let [xx, xy, yy] = self.curve;
        let slope = [0, 1].map(|k| [0, 1, 2].map(|a| self.frame[k][a] + [xx, xy][k][a] * f[0] + [xy, yy][k][a] * f[1]));
        let far = greatest(slope) * greatest_2(up) * out
            + 0.5 * (greatest_2(up) * out).powi(2) * (norm3(xx).max(norm3(yy)) + norm3(xy));
        let off = self.slack();
        Some(RING_MARGIN * (far + 2.0 * off) + off)
    }

    /// The most [`Ring::child_reach`] can be for a child of this tile, its middle within `within` of this one's level
    /// units of this one's middle: the slope's greatest stretch anywhere there (the frame's and the curve's most over
    /// `within`). None if this ring isn't trusted.
    pub fn children_reach(&self, within: f64, up: [[f64; 2]; 2], out: f64) -> Option<f64> {
        if !self.trusted() {
            return None;
        }
        let [xx, xy, yy] = self.curve;
        let bend = ((norm3(xx) + norm3(xy)).powi(2) + (norm3(xy) + norm3(yy)).powi(2)).sqrt();
        let stretch = (greatest(self.frame) + within * bend) * greatest_2(up);
        let far = stretch * out + 0.5 * (greatest_2(up) * out).powi(2) * (norm3(xx).max(norm3(yy)) + norm3(xy));
        let off = self.slack();
        Some(RING_MARGIN * (far + 2.0 * off) + off)
    }

    /// The same in a map this one's is at `offset` and `scale` in (Kept::rebased()'s)
    pub fn moved(&self, offset: V3, scale: f64) -> Ring {
        let times = |v: &V3| v.map(|x| scale * x);
        Ring {
            at: [0, 1, 2].map(|k| offset[k] + scale * self.at[k]),
            reach: scale * self.reach,
            far: scale * self.far,
            frame: self.frame.each_ref().map(times),
            curve: self.curve.each_ref().map(times),
            stray: scale * self.stray,
            carried: self.carried,
        }
    }

    /// The ring's quadratic from its points (`ring[k]`, RING of them evenly round the middle at `radius` level units,
    /// the first along x), each from the middle (map units): the frame from their first harmonic, the curve from their
    /// even part's (a point and the one across from it averaged), and how far the quadratic is off them at most
    fn fitted(at: V3, ring: &[V3; RING], radius: f64) -> Ring {
        let angle = |k: usize| std::f64::consts::TAU * k as f64 / RING as f64;
        let mut frame = [[0.0; 3]; 2];
        for (k, p) in ring.iter().enumerate() {
            let (sin, cos) = angle(k).sin_cos();
            for a in 0..3 {
                frame[0][a] += p[a] * cos / (0.5 * RING as f64 * radius);
                frame[1][a] += p[a] * sin / (0.5 * RING as f64 * radius);
            }
        }
        // (along x, y and the two diagonals: the even part there is half the curve times the radius squared that way)
        let even = |k: usize| -> V3 { [0, 1, 2].map(|a| 0.5 * (ring[k][a] + ring[k + RING / 2][a])) };
        let (e0, e1, e2, e3) = (even(0), even(RING / 8), even(RING / 4), even(3 * RING / 8));
        let square = radius * radius;
        let curve =
            [e0.map(|x| 2.0 * x / square), [0, 1, 2].map(|a| (e1[a] - e3[a]) / square), e2.map(|x| 2.0 * x / square)];
        let far = ring.iter().map(|p| norm3(*p)).fold(0.0, f64::max);
        let mut fit = Ring { at: [0.0; 3], reach: RING_MARGIN * far, far, frame, curve, stray: 0.0, carried: false };
        fit.stray = ring
            .iter()
            .enumerate()
            .map(|(k, p)| {
                let (sin, cos) = angle(k).sin_cos();
                let q = fit.surface_at([radius * cos, radius * sin]);
                norm3([p[0] - q[0], p[1] - q[1], p[2] - q[2]])
            })
            .fold(0.0, f64::max);
        fit.at = at;
        fit
    }
}

/// Each tile of a level placed at its middle (map units), and how far from there what lies within `out` level units of
/// it on its face does on the chart: the farthest of RING points that far round it, RING_MARGIN times, with the surface
/// there as they have it ([`Ring`]). Where floats hold the world (shallow). A face's stretch there, not its greatest
/// anywhere (sigma_hi): the smooth Darb torus's faces near the foot stretch a level unit from 0.175 to 33 map units, so
/// a bound by the greatest kept every tile of a level near the top (sub_ground's Children, the parents near the foot
/// found before their children are placed).
pub fn tile_reaches(
    rule: &Rule,
    chart: &Chart,
    frames: &Frames,
    world: &World,
    level: &mut Level,
    out: &[f64],
) -> Result<Vec<Ring>, Stop> {
    let tiles = level.tiles;
    let n = tiles.len();
    if world.n >= FLOAT_N {
        return Err(Stop::Bad(format!("level {}'s reaches asked deep (n {})", level.d, world.n)));
    }
    if level.rel.len() != n || out.len() != n {
        return Err(Stop::Bad(format!("{n} tiles, {} places, {} reaches", level.rel.len(), out.len())));
    }
    let ctx = Ctx::new(rule, chart, frames, world, level.d);
    let mut placed = Vec::new();
    let mut params = BTreeMap::new();
    let (mut faces, mut ideal) = (Vec::with_capacity(n * (RING + 1)), Vec::with_capacity(n * (RING + 1)));
    for t in 0..n {
        let f = tiles.face[t];
        if let std::collections::btree_map::Entry::Vacant(e) = params.entry(f) {
            e.insert(ctx.place_root(level, f, &mut placed)?);
        }
        let c = middle_of(rule, tiles, level.rel, t);
        faces.push(f);
        ideal.push(c);
        for k in 0..RING {
            let (sin, cos) = (std::f64::consts::TAU * k as f64 / RING as f64).sin_cos();
            faces.push(f);
            ideal.push([c[0] + out[t] * cos, c[1] + out[t] * sin]);
        }
    }
    let places = ctx.map_points(level, &faces, &params, &ideal)?;
    Ok(places
        .chunks_exact(RING + 1)
        .zip(out)
        .map(|(ring, &radius)| {
            let at = ring[0];
            let from: [V3; RING] = std::array::from_fn(|k| [0, 1, 2].map(|a| ring[k + 1][a] - at[a]));
            Ring::fitted(at, &from, radius)
        })
        .collect())
}

/// The rows of a level's tiles that are their faces' own. Of tiles cut to their faces only those whose descendants can
/// reach the face are (a rule's straddle past a tile by its pad at most); of others all.
fn own_rows(ctx: &Ctx, level: &Level) -> Result<Vec<usize>, Stop> {
    own_points(ctx, level, 0..level.tiles.len()).map(|(rows, _)| rows)
}

/// [`own_rows`] of some tiles, and the point that tells where each of them is on the map: its middle, or on a smooth map of a tile
/// cut to its face whose middle is off that the face's own point nearest it ([`onto_face`]), as far from what's drawn
/// of the tile as its middle at most. The surface is a face's own on it alone: past its sides a smooth one's
/// polynomials go anywhere. A Darb-i Imam decagon lies over five faces and more, its middle one and a half times
/// across some of them past their sides, and by where that came out the tile was too far from the drone it was under:
/// on that face the level had no floor (31 December 2026).
fn own_points(
    ctx: &Ctx,
    level: &Level,
    among: impl Iterator<Item = usize>,
) -> Result<(Vec<usize>, Vec<[f64; 2]>), Stop> {
    let (rule, frames, tiles) = (ctx.rule, ctx.frames, level.tiles);
    let middle = |t: usize| middle_of(rule, tiles, level.rel, t);
    if !frames.clip || tiles.is_empty() {
        return Ok(among.map(|t| (t, middle(t))).unzip());
    }
    let grow = rule.power(level.d);
    if grow.shift != 0 {
        return Err(Stop::Bad(format!("level {} has no whole power of the loop factor", level.d)));
    }
    // (a flat face's surface goes straight on past its sides, and the old add-on's answers were by the middles)
    let fixed = fixes_corners(ctx.chart);
    let mut offsets: BTreeMap<i64, [f64; 4]> = BTreeMap::new();
    let (mut mine, mut points) = (Vec::with_capacity(tiles.len()), Vec::with_capacity(tiles.len()));
    for t in among {
        let f = tiles.face[t];
        if let std::collections::btree_map::Entry::Vacant(e) = offsets.entry(f) {
            e.insert(ctx.side_offsets(level, f, &grow.c)?);
        }
        let (normals, offset) = (&frames.side_normals[f as usize], offsets[&f]);
        let p = middle(t);
        let mut outside = f64::NEG_INFINITY;
        for s in 0..4 {
            let past = normals[s][0] * p[0] + normals[s][1] * p[1] - offset[s];
            // (the most it's past a side; a side that isn't a number spoils it, as numpy's max does)
            outside = if past.is_nan() || outside.is_nan() { f64::NAN } else { outside.max(past) };
        }
        if outside <= rule.radii[tiles.kind[t] as usize] + rule.pad {
            mine.push(t);
            points.push(if fixed { onto_face(normals, &offset, p) } else { p });
        }
    }
    Ok((mine, points))
}

/// The point that tells where each of some of a level's tiles (`among`, in order) is on the map ([`own_points`]),
/// whether it's its face's own or not
pub(crate) fn points_of(ctx: &Ctx, level: &Level, among: &[usize]) -> Result<Vec<[f64; 2]>, Stop> {
    let (rows, points) = own_points(ctx, level, among.iter().copied())?;
    let mut own = rows.into_iter().zip(points).peekable();
    let middle = |t: usize| middle_of(ctx.rule, level.tiles, level.rel, t);
    Ok(among.iter().map(|&t| own.next_if(|(row, _)| *row == t).map_or_else(|| middle(t), |(_, at)| at)).collect())
}

/// The point of a face nearest `p`, by its sides (`normal . q <= offset` inside each, in their order round it, a
/// triangle's last twice): `p` itself on the face, else the nearest of its sides' own points nearest `p` that are on
/// the face, and of its corners
pub(crate) fn onto_face(normals: &[[f64; 2]; 4], offsets: &[f64; 4], p: [f64; 2]) -> [f64; 2] {
    let past = |q: [f64; 2], s: usize| normals[s][0] * q[0] + normals[s][1] * q[1] - offsets[s];
    if (0..4).all(|s| past(p, s) <= 0.0) {
        return p;
    }
    let (mut nearest, mut least) = (p, f64::INFINITY);
    let mut take = |q: [f64; 2]| {
        let way = (q[0] - p[0]).hypot(q[1] - p[1]);
        if way < least && (0..4).all(|s| past(q, s) <= ON_FACE) {
            (nearest, least) = (q, way);
        }
    };
    for s in 0..4 {
        let out = past(p, s);
        take([p[0] - out * normals[s][0], p[1] - out * normals[s][1]]);
        // (where it meets the next side: none where that's the same one, a triangle's last)
        let (a, b, next) = (normals[s], normals[(s + 1) % 4], offsets[(s + 1) % 4]);
        let turn = a[0] * b[1] - a[1] * b[0];
        take([(offsets[s] * b[1] - next * a[1]) / turn, (next * a[0] - offsets[s] * b[0]) / turn]);
    }
    nearest
}

/// How far past a side a point still counts as on it (level units): what rounding makes of one put there
const ON_FACE: f64 = 1e-6;

/// How many times further [`keep_discs`] keeps a level's tiles on the faces round the one the drone is over: a tile
/// there may be that much smaller on the map for its units
pub(crate) const DISC_ACROSS: f64 = 4.0;

/// A disc round a point of the surface: the face it's on, the point as the faces round it see it
/// ([`crate::centers::unfolded`]), and how far it goes (level units)
pub(crate) type Round<'a> = (i64, &'a BTreeMap<i64, Center>, f64);

/// The rows of a level's tiles in any of the discs: within a disc's radius of its point on the face that's on, and
/// within [`DISC_ACROSS`] times that on the faces round it; and all of a face that `whole` says so of, told whether any
/// disc's point is seen from it. Of the others with none none.
#[allow(clippy::too_many_arguments)]
pub(crate) fn keep_discs(
    rule: &Rule,
    chart: &Chart,
    frames: &Frames,
    world: &World,
    level: &Level,
    discs: &[Round],
    whole: &dyn Fn(i64, bool) -> bool,
) -> Result<Vec<usize>, Stop> {
    /// The discs' points from a face's root and how far each goes there (level units), or whether the face's tiles all
    /// stay
    enum From {
        Seen(Vec<([f64; 2], f64)>),
        All(bool),
    }
    let ctx = Ctx::new(rule, chart, frames, world, level.d);
    let (tiles, grow) = (level.tiles, rule.q_grow(level.d));
    let mut below: BTreeMap<i64, From> = BTreeMap::new();
    let mut rows = own_rows(&ctx, level)?;
    rows.retain(|&t| {
        let f = tiles.face[t];
        let from = below.entry(f).or_insert_with(|| {
            let Some(root) = level.roots.get(&f) else { return From::All(whole(f, false)) };
            let seen = discs.iter().filter_map(|&(over, seen, radius)| {
                let at = place_from_root(rule, seen.get(&f)?, &root.tau, &grow);
                Some((at, if f == over { radius } else { DISC_ACROSS * radius }))
            });
            let seen: Vec<_> = seen.collect();
            let all = whole(f, !seen.is_empty());
            if all || seen.is_empty() { From::All(all) } else { From::Seen(seen) }
        });
        match from {
            From::Seen(discs) => {
                let c = middle_of(rule, tiles, level.rel, t);
                let own = rule.radii[tiles.kind[t] as usize];
                discs.iter().any(|(at, radius)| (c[0] - at[0]).hypot(c[1] - at[1]) <= own + radius)
            }
            From::All(stays) => *stays,
        }
    });
    Ok(rows)
}

/// How far past a tile what's split from it reaches at most, of its level's units: its children, and theirs past them,
/// all the way down
pub(crate) fn child_brim(rule: &Rule) -> f64 {
    let widest = rule.radii.iter().fold(0.0, |most: f64, &r| most.max(r));
    (widest + rule.child_reach) / (rule.loop_factor - 1.0)
}

/// How far a tile of face f and what's split from it reach at most from any point of the face, on a chart with the
/// vertex fix (its level's units, by the face's greatest stretch), `small` of which a unit is of the face's parameters:
/// what [`kept_near`] goes by, of the kind that reaches furthest wherever on the face it is
pub(crate) fn farthest(rule: &Rule, mesh: &Mesh, f: usize, small: f64) -> f64 {
    // (any point: the whole face is within 2 of its first corner)
    let reach = |r: f64| r * mesh.growth(f, [[0.0, 1.0]; 2], 2.0, small * r);
    rule.radii.iter().map(|radius| reach(radius + child_brim(rule))).fold(0.0, f64::max)
}

/// The least and the most a step in each point's face's frame moves it (mesh units)
pub(crate) fn stretches(
    chart: &Chart,
    frames: &Frames,
    face: &[i64],
    u: &[f64],
    v: &[f64],
) -> Result<Vec<[f64; 2]>, Stop> {
    if face.is_empty() {
        return Ok(Vec::new());
    }
    let found = chart.derivatives(face, u, v)?;
    let of = |(i, &f): (usize, &i64)| {
        let (ex, ey) = (frames.ev_x[f as usize], frames.ev_y[f as usize]);
        let x: V3 = std::array::from_fn(|k| found[0][3 * i + k]);
        let y: V3 = std::array::from_fn(|k| (found[1][3 * i + k] - ex * found[0][3 * i + k]) / ey);
        // (the least and the most, multiplied, are the area the frame's unit square has there)
        let area = norm3([x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]]);
        let most = greatest([x, y]);
        [area / most, most]
    };
    Ok(face.iter().enumerate().map(of).collect())
}

/// A tile near a window's rim is told by the surface's stretch at its middle, and so much for how that changes over it
/// ([`kept_near`])
const STRETCH_ROOM: f64 = 1.25;
/// ... where it reaches no further than this share of the way to its face's nearest corner of more or fewer faces than
/// a regular one (steps go as a power of that way, from its -0.3th up to itself), and no further of a face's side
const STRETCH_SHARE: f64 = 1.0 / 16.0;
/// How far off such a corner, of the face's parameters, a stretch is told at least: nearer, the chart's derivatives
/// are rounding
pub(crate) const STRETCH_FROM: f64 = 1e-5;

/// [`keep_near`], with its tiles' map places (where floats hold the world: the shallow way, each tile's middle placed
/// on the chart) given or handed back: `given`, each tile's place as the level's rows are (a level placed before, its
/// places moved into this world), used in place of placing it where it's a number (an infinite one is a tile known to
/// be too far to keep), the rest placed; handed back, each tile's place, NaN for those not placed (cut to their faces
/// before, or deep: none). On a chart with the vertex fix (the game's) a tile the drone is over stays, whatever its
/// place: by a corner of many faces the surface stretches a tile more than its face's most, a figure told off the
/// corner, and past 38 halvings by one of 14 a level lost every tile it had. ([`keep_near`] is the add-on's, held to
/// its own Python's tile for tile.) `mesh` is asked then how much further by such a corner a tile reaches than its
/// face's most says ([`Mesh::growth`]): the ones round the drone's were left out, and 20 halvings down by one of 12 a
/// level came out empty.
#[allow(clippy::too_many_arguments)]
pub fn keep_near_placing(
    rule: &Rule,
    chart: &Chart,
    mesh: Option<&Mesh>,
    frames: &Frames,
    world: &World,
    level: &mut Level,
    centers: &BTreeMap<i64, Center>,
    window: f64,
    center: V3,
    given: Option<&[V3]>,
) -> Result<(Kept, Option<Vec<V3>>), Stop> {
    let fixed = mesh.filter(|_| fixes_corners(chart));
    kept_near(rule, chart, frames, world, level, centers, window, center, given, fixed, false)
}

/// How big a tile is at least, of how far the numbers of its places go, for floats to place it: they're off by some
/// 1e-16 of those, so by a hundred-billionth of the tile then
const FLOAT_TILE: f64 = 1e-5;

/// Whether the tiles of a level, `tile` map units big, within `window` of the drone can be told by floats in this world
/// as in a shallow one ([`keep_near_by_floats`]), however deep it is. `out`: how far from the mesh's origin the face under
/// the drone reaches (the mesh's units), which its points are worked out in, whether the drone is by the origin or not.
pub(crate) fn by_floats(world: &World, out: f64, tile: f64, window: f64) -> bool {
    let goes = world.rho * ldexp(1.0, world.n) * out + window;
    goes.is_finite() && tile >= FLOAT_TILE * goes
}

/// [`keep_near`] as a shallow world does it, in a deep one: for a level whose tiles are big enough there
/// ([`by_floats`]). Each tile's place is told by floats of the mesh's own coordinates, its face's root
/// not placed exactly for it: a climb's first level 0, all of a torus's 1,980 faces looked at, took 55 ms of the Mac's
/// tick that way, 20 to 30 microseconds a face.
pub(crate) fn keep_near_by_floats(
    rule: &Rule,
    chart: &Chart,
    mesh: &Mesh,
    frames: &Frames,
    world: &World,
    level: &mut Level,
    window: f64,
    center: V3,
) -> Result<Kept, Stop> {
    let (none, fixed) = (BTreeMap::new(), fixes_corners(chart).then_some(mesh));
    kept_near(rule, chart, frames, world, level, &none, window, center, None, fixed, true).map(|(kept, _)| kept)
}

/// Whether a chart is one with the vertex fix: the game's smooth ones (the add-on's are held to its own Python's, tile
/// for tile)
pub fn fixes_corners(chart: &Chart) -> bool {
    matches!(chart, Chart::Smooth(smooth) if smooth.vertex_fix)
}

/// [`keep_near_placing`], the mesh on a chart with the vertex fix; `floats`: as in a shallow world, however deep this one
/// is ([`keep_near_by_floats`])
#[allow(clippy::too_many_arguments)]
fn kept_near(
    rule: &Rule,
    chart: &Chart,
    frames: &Frames,
    world: &World,
    level: &mut Level,
    centers: &BTreeMap<i64, Center>,
    window: f64,
    center: V3,
    given: Option<&[V3]>,
    fixed: Option<&Mesh>,
    floats: bool,
) -> Result<(Kept, Option<Vec<V3>>), Stop> {
    let tiles = level.tiles;
    tiles.validate(rule).map_err(|error| Stop::Bad(error.0))?;
    if level.rel.len() != tiles.len() {
        return Err(Stop::Bad(format!("{} tiles, {} places", tiles.len(), level.rel.len())));
    }
    if let Some(bad) =
        tiles.face.iter().find(|&&f| f < 0 || f as usize >= chart.len() || f as usize >= frames.ev_y.len())
    {
        return Err(Stop::Bad(format!("face {bad} of {}", chart.len())));
    }
    let mut ctx = Ctx::new(rule, chart, frames, world, level.d);
    ctx.floats |= floats;
    let mut placed = Vec::new();
    let radius = |t: usize| rule.radii[tiles.kind[t] as usize];
    let (rows, points) = own_points(&ctx, level, 0..level.tiles.len())?;
    if rows.is_empty() {
        // (no tile of the level is its face's, by the tiles alone, wherever the drone is: none placed, as the cut below
        // has a tile its face's sides drop. None here was a rung cut's "placed deep" error, the plain cut's empty
        // level before: the engine's review of 16 December 2026)
        let none = given.is_none().then(|| vec![[f64::NAN; 3]; tiles.len()]);
        return Ok((Kept { rows, window: 0.0, placed, none_its_own: true }, none));
    }
    // The point that tells where each of them is ([`own_points`])
    let mut told_by = vec![[f64::NAN; 2]; tiles.len()];
    rows.iter().zip(points).for_each(|(&t, point)| told_by[t] = point);
    let cent = |t: usize| told_by[t];
    // The faces these tiles are of, in order
    let faces: Vec<i64> = {
        let mut found: Vec<i64> = rows.iter().map(|&t| tiles.face[t]).collect();
        found.sort_unstable();
        found.dedup();
        found
    };
    let mut keep = vec![false; tiles.len()];
    let mut away = vec![f64::INFINITY; tiles.len()];
    let mut over = vec![false; tiles.len()];
    let mut covered;
    let off = |place: V3| {
        let way = [place[0] - center[0], place[1] - center[1], place[2] - center[2]];
        // (squared, past 500 halvings a coarse level's is past a float's range: every tile of another of the mesh's parts
        // stayed, each level's more than the last's)
        Some(norm3(way)).filter(|off| off.is_finite()).unwrap_or_else(|| way[0].hypot(way[1]).hypot(way[2]))
    };
    // On a chart with the vertex fix, how far past a tile what's split from it reaches (its units): a tile that reaches
    // the window so stays too, or the level cut from this one had holes at its window's rim
    let brim = if fixed.is_some() { child_brim(rule) } else { 0.0 };
    // ... and each face's root's way from either end of the face's two ways
    let mut ends_of: BTreeMap<i64, [[f64; 2]; 2]> = BTreeMap::new();
    // How far a tile's middle is from either end of each of its face's two ways, and how far it reaches there (all in the
    // face's parameters)
    let middle_ends = |ends: &[[f64; 2]; 2], t: usize| {
        let [x, y] = cent(t);
        let (du, dv) = frames.uv_float(tiles.face[t] as usize, x, y);
        [(ends[0], ctx.small * du), (ends[1], ctx.small * dv)].map(|([from, to], d)| [from + d, to - d])
    };
    // How far a tile reaches from its middle at most (map units)
    let reach = |ends_of: &BTreeMap<i64, [[f64; 2]; 2]>, scale: f64, t: usize| {
        let (f, r) = (tiles.face[t], radius(t) + brim);
        let most = r * scale * frames.sigma_hi[f as usize];
        let (Some(mesh), Some(ends)) = (fixed, ends_of.get(&f)) else { return most };
        most * mesh.growth(f as usize, middle_ends(ends, t), 0.0, ctx.small * r)
    };
    // ... and of tiles whose middles are out of the window, by the surface's stretch at each one's own middle, where
    // that's told ([`STRETCH_ROOM`])
    let reach_there = |ends_of: &BTreeMap<i64, [[f64; 2]; 2]>, scale: f64, doubtful: &[usize]| {
        let Some(mesh) = fixed else { return Ok(Vec::new()) };
        let (mut told, mut at) = (Vec::new(), (Vec::new(), Vec::new(), Vec::new()));
        for &t in doubtful {
            let (f, r) = (tiles.face[t], ctx.small * (radius(t) + brim));
            let Some(ends) = ends_of.get(&f) else { continue };
            let ends = middle_ends(ends, t);
            let bent = |k: usize| mesh.corner_powers(f as usize, k) != Some([0.0; 2]);
            let corners = (0..mesh.sides(f as usize)).filter(|&k| bent(k));
            let corner = corners.map(|k| mesh.off_corner(f as usize, k, ends)).fold(1.0, f64::min);
            let ([u, to_u], [v, to_v]) = (ends[0], ends[1]);
            let inside =
                u >= 0.0 && v >= 0.0 && to_u >= 0.0 && to_v >= 0.0 && (mesh.sides(f as usize) == 4 || u + v <= 1.0);
            if inside && corner >= STRETCH_FROM && r <= STRETCH_SHARE * corner {
                told.push(t);
                at.0.push(f);
                at.1.push(u);
                at.2.push(v);
            }
        }
        let found = stretches(chart, frames, &at.0, &at.1, &at.2)?;
        let by = |(t, [_, most]): (usize, [f64; 2])| (t, (radius(t) + brim) * scale * STRETCH_ROOM * most);
        Ok::<_, Stop>(told.into_iter().zip(found).map(by).collect())
    };
    let mut handed = None;
    if ctx.floats {
        let given = given.filter(|g| g.len() == tiles.len());
        let mut all = vec![[f64::NAN; 3]; tiles.len()];
        let mut missing = Vec::new();
        for &t in &rows {
            match given.map(|g| g[t]).filter(|p| !p.iter().any(|x| x.is_nan())) {
                Some(p) => all[t] = p,
                None => missing.push(t),
            }
        }
        if !missing.is_empty() {
            let mut params = BTreeMap::new();
            let mut of_missing: Vec<i64> = missing.iter().map(|&t| tiles.face[t]).collect();
            of_missing.sort_unstable();
            of_missing.dedup();
            for &f in &of_missing {
                params.insert(f, ctx.place_root(level, f, &mut placed)?);
            }
            let faces_of: Vec<i64> = missing.iter().map(|&t| tiles.face[t]).collect();
            let cents: Vec<[f64; 2]> = missing.iter().map(|&t| cent(t)).collect();
            for (&t, p) in missing.iter().zip(ctx.map_points(level, &faces_of, &params, &cents)?) {
                all[t] = p;
            }
        }
        let places: Vec<V3> = rows.iter().map(|&t| all[t]).collect();
        handed = Some(all);
        if fixed.is_some() {
            for &f in &faces {
                ends_of.insert(f, ctx.root_ends(level, f)?);
            }
        }
        let (mut doubtful, mut far_of) = (Vec::new(), vec![0.0; tiles.len()]);
        for (i, &t) in rows.iter().enumerate() {
            let far = off(places[i]);
            far_of[t] = far;
            away[t] = far - reach(&ends_of, level.scale, t);
            keep[t] = away[t] <= window;
            if keep[t] && far > window {
                doubtful.push(t);
            }
        }
        if fixed.is_some() {
            for (t, reach) in reach_there(&ends_of, level.scale, &doubtful)? {
                away[t] = away[t].max(far_of[t] - reach);
                keep[t] = away[t] <= window;
            }
        }
        covered = window;
    } else {
        covered = f64::INFINITY;
        let grow = rule.q_grow(level.d);
        // Each face's tiles
        let mut by_face: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
        for &t in &rows {
            by_face.entry(tiles.face[t]).or_default().push(t);
        }
        for &f in &faces {
            let Some(seen) = centers.get(&f) else { continue };
            let root = &level.roots.get(&f).ok_or_else(|| Stop::Bad(format!("no root for face {f}")))?.tau;
            let here = place_from_root(rule, seen, root, &grow);
            // Map units an ideal level unit, at least
            let per = level.scale * frames.sigma[f as usize].max(1e-300);
            let mut margin = (if per > 0.0 { window / per } else { 0.0 }).max(MIN_KEEP);
            let extra = if per > 0.0 { seen.extra / per } else { 0.0 };
            if !margin.is_finite() {
                margin = f64::INFINITY;
            }
            let (mut any, mut nearest) = (false, f64::INFINITY);
            for &t in &by_face[&f] {
                let c = middle_of(rule, tiles, level.rel, t);
                let gap = ((c[0] - here[0]).powi(2) + (c[1] - here[1]).powi(2)).sqrt() - radius(t);
                away[t] = gap * per;
                over[t] = gap <= MIN_KEEP;
                if gap <= margin + extra {
                    keep[t] = true;
                    any = true;
                } else {
                    nearest = nearest.min(gap - extra);
                }
            }
            // (one that keeps none is covered as far as its nearest tile: a narrow face beside a wide one, its tiles
            // smaller, was left out of a level that said it covered a quarter of the wide one's tile)
            covered = covered.min(if any { margin } else { nearest } * per);
        }
        // A face's ideal units are at least `per` map units, and up to its greatest stretch: on a stretched face
        // that kept many times the tiles the window reaches. Of those kept, the ones whose map places are out of
        // the window's reach go too, unless the window is a speck in a tile (a big level's places are only good to
        // a ten-thousandth of a tile). A few kept are near whatever their places: placing each face's root exactly
        // was a third of a deep endless plane's first settle.
        if fixed.is_some() {
            // (which are near, their places alone tell: by a corner of few faces the surface stretches a tile far less
            // than its face's least, a figure told off the corner, and the step onto the next face lands far off, so
            // by one of four or five a level left out tiles in the window it said it covered; and it said it covered
            // the quarter of a big tile it's round, whatever lies over its face's sides). Of the faces the point below
            // is seen from alone: a face's root is placed exactly, a walk of the face's own exact tree, and level 0
            // kept from the start holds every face of the mesh. Thirty halvings down the smooth Darb torus that took
            // eight minutes, and left tiles all over it: one by a corner of many faces may reach any way off.
            rows.iter().for_each(|&t| keep[t] = centers.contains_key(&tiles.face[t]));
            covered = window;
        }
        let kept: Vec<usize> = rows.iter().copied().filter(|&t| keep[t]).collect();
        if kept.len() > FEW_KEPT {
            let mut params = BTreeMap::new();
            for &f in faces.iter().filter(|f| fixed.is_none() || centers.contains_key(f)) {
                params.insert(f, ctx.place_root(level, f, &mut placed)?);
                if fixed.is_some() {
                    ends_of.insert(f, ctx.root_ends(level, f)?);
                }
            }
            let mut least = f64::INFINITY;
            let mut any = false;
            let mut doubtful = Vec::new();
            let mut far = vec![0.0; tiles.len()];
            let faces_of: Vec<i64> = kept.iter().map(|&t| tiles.face[t]).collect();
            let cents: Vec<[f64; 2]> = kept.iter().map(|&t| cent(t)).collect();
            let places = ctx.map_points(level, &faces_of, &params, &cents)?;
            for (i, &t) in kept.iter().enumerate() {
                let f = tiles.face[t];
                let size = level.scale * frames.sigma_hi[f as usize];
                least = least.min(size);
                let out = off(places[i]) - reach(&ends_of, level.scale, t);
                let speck = if fixed.is_some() { 0.0 } else { MIN_KEEP * size };
                if fixed.is_some() {
                    away[t] = if over[t] { 0.0 } else { out };
                }
                if out.is_finite() && out > window.max(speck) && !(fixed.is_some() && over[t]) {
                    keep[t] = false;
                    any = true;
                } else if fixed.is_some() && !over[t] && off(places[i]) > window {
                    far[t] = off(places[i]);
                    doubtful.push(t);
                }
            }
            for (t, reach) in reach_there(&ends_of, level.scale, &doubtful)? {
                away[t] = away[t].max(far[t] - reach);
                keep[t] = away[t] <= window;
            }
            if any && fixed.is_none() {
                covered = covered.min(window.max(MIN_KEEP * least));
            }
        }
    }
    let mut kept: Vec<usize> = rows.iter().copied().filter(|&t| keep[t]).collect();
    if kept.len() > MAX_TILES {
        // A guard: the nearest kept, and the level said to cover only as far as the first one left out
        let mut order: Vec<usize> = (0..kept.len()).collect();
        // (stable, and a distance that isn't a number last, as numpy sorts)
        order.sort_by(|&a, &b| {
            let (x, y) = (away[kept[a]], away[kept[b]]);
            x.partial_cmp(&y).unwrap_or_else(|| x.is_nan().cmp(&y.is_nan()))
        });
        let dropped = away[kept[order[MAX_TILES]]];
        kept = order[..MAX_TILES].iter().map(|&i| kept[i]).collect();
        if dropped.is_finite() {
            covered = covered.min(dropped.max(0.0));
        }
    }
    let window = if kept.is_empty() { 0.0 } else { covered };
    Ok((Kept { rows: kept, window, placed, none_its_own: false }, handed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::numbers::float_sqrt;
    use dashu::base::SquareRoot;

    /// offset_of() as it was, every step in lowest terms
    fn by_lowest(point: &[Q5; 3], anchor: &ExactPoint, n: i64, rho: f64) -> V3 {
        let two_n = RBig::from(IBig::ONE << n.max(0) as usize);
        [0, 1, 2].map(|k| {
            let a = &point[k].a - whole(&anchor.x[k]) / whole(&anchor.d);
            rho * float_sqrt(&(a * &two_n), &(&point[k].b * &two_n), 5, 64)
        })
    }

    #[test]
    fn an_offset_is_the_same_float_as_in_lowest_terms() {
        let mut state = 5u64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            state >> 11
        };
        for round in 0..4000 {
            let n = [0, 3, 60, 400, 1100][round % 5];
            let under = IBig::from(2 + next() % 5000) << (n as usize + next() as usize % 40);
            // (a point near the anchor's, as a tile's is: its a and b sqrt 5 all but cancel there)
            let near = |x: &IBig, d: &IBig, off: u64| (x * &under / d) + IBig::from(off % 100_000) - IBig::from(50_000);
            let d = IBig::from(3 + next() % 99) << n as usize;
            let anchor =
                ExactPoint { x: (0..3).map(|_| &d * IBig::from(next() % 1000) / IBig::from(777)).collect(), d };
            let point = [0, 1, 2].map(|k| {
                let b = if round % 3 == 0 { IBig::ZERO } else { &under * IBig::from(next() % 1000) / IBig::from(1001) };
                let root = IBig::from((IBig::from(5) * &b * &b).unsigned_abs().sqrt());
                let a = near(&anchor.x[k], &anchor.d, next()) - root;
                Q5::new(whole(&a) / whole(&under), whole(&b) / whole(&under))
            });
            let six = whole(&IBig::from(6 * (1 + next() % 50)));
            let apart = [0, 1, 2].map(|k| {
                [&point[k].a, &point[k].b].map(|x| {
                    let by = six.numerator();
                    Relaxed::from_parts(x.numerator() * by, (IBig::from(x.denominator().clone()) * by).unsigned_abs())
                })
            });
            let (was, is) = (by_lowest(&point, &anchor, n, 0.731), offset_of(&apart, &anchor, n, 0.731));
            assert_eq!(was.map(f64::to_bits), is.map(f64::to_bits), "{was:?} {is:?}");
        }
    }
}
