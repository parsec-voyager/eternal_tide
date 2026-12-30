//! A level's corners and edges near a point: what a substitution map's frames stand on (a post on each corner of
//! its tiles, a beam along each of their edges).
//!
//! A level's tiles ([`crate::level::Tiles`]) each list their corners, so a corner has many copies: one from every
//! tile round it, and across a mesh edge, from tiles of both faces, each in its own face's frame. Which copies are
//! one corner is decided in whole numbers:
//! - On a rhomb mesh ([`Rhombs`]: Penrose's, a tile a half rhomb, its legs the rhombs' edges), a corner inside a
//!   face is its ring point from the face's root; one on a face's side is the mesh's edge and how far along it is
//!   (as `P + Q phi`, which the matching rule makes the same from both faces), and one at a mesh corner is the
//!   mesh's vertex. Which side a corner is on is whole-number work too: the ideal rhomb's sides are lines whose
//!   points have `Im(zeta^a z)` fixed.
//! - On a girih mesh ([`Girih`]: any rule whose tiles are cut to their faces), faces whose frames agree are one
//!   group with one frame; a corner is its ring point in its group's frame, and one past its group's edge is the
//!   next group's, through the gluing there.
//!
//! Each corner's first neighbor (a post's x axis) is picked exactly too, the least of its edges' directions in its
//! home face, so a level built again round another point turns no post. Places, normals and slopes are floats, from
//! the copy that holds the corner.

use crate::chart::{Bilinear, Chart, V3};
use crate::hash::{Map, map_with};
use crate::keep::{BadLevel, Ctx, Frames, Level, Placed, World, bad_of, sides_from};
use crate::numbers::{Element, ring_im, ring_re2};
use crate::rule::Rule;
use crate::smooth::Stop;
use dashu::integer::IBig;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

mod girih;
mod keys;
mod rhombs;
use girih::*;
use keys::*;
use rhombs::*;

/// Whole numbers of a level's sides are worked with in int64 while they're under this (deep levels' are far
/// bigger: their corners on a face's side go one at a time).
pub const FIT: i64 = 1 << 60;
/// A corner within this many of its tiles' edges of its face counts as on it.
pub const ON_SIDE: f64 = 1e-6;
/// A corner's faces' normals cancel when their sum is shorter than this a face: it takes its first face's then.
pub const NORMALS_CANCEL: f64 = 1e-6;

const VERTEX: i64 = 0;
const EDGE: i64 = 1;

/// A rhomb mesh as its level's corners need it. Tiles' tables are by pose: `(kind * n + rot) * 2 + mirror`.
#[derive(Debug, Clone)]
pub struct Rhombs {
    /// Each pose's corners A, B, C as ring coefficients
    pub corners: Vec<[[i64; 4]; 3]>,
    /// Each pose's legs AB and AC's directions, powers of zeta
    pub legs: Vec<[i64; 2]>,
    /// Each face's sides' mesh edges, and whether each runs from its edge's smaller vertex
    pub side_edge: Vec<[i64; 4]>,
    pub side_forward: Vec<[bool; 4]>,
    /// Each mesh edge's vertices, and the lowest numbered face on each edge and vertex
    pub edges: Vec<[i64; 2]>,
    pub edge_home: Vec<i64>,
    pub vertex_home: Vec<i64>,
    /// Each face's A' direction: zeta^4 for a thin rhomb, zeta^2 for a thick one
    pub k2: Vec<i64>,
    /// Whether corners on a face's side are worked out in int64 where their numbers fit ([`FIT`]). Without it they
    /// all go one at a time in whole numbers of any size, as a deep level's do near a mesh edge (and are numbered
    /// as they're met, not in their keys' order): for testing that way on shallow levels
    pub quick: bool,
}

/// A girih mesh as its level's corners need it. Tiles' tables are by pose, as [`Rhombs`]'.
#[derive(Debug, Clone)]
pub struct Girih {
    /// The most corners a tile has
    pub width: usize,
    /// Each pose's corners as ring coefficients (`width` of them, the last repeated), and each side's direction
    /// (corner i to i + 1, a power of zeta; -1 for a side that isn't one of the tiling's edges)
    pub corners: Vec<Vec<[i64; 4]>>,
    pub directions: Vec<Vec<i64>>,
    /// Each kind's corner count
    pub count: Vec<usize>,
    /// Each face's group (faces in one frame), its frame's turn there and its first corner's label
    pub group: Vec<i64>,
    pub turn: Vec<i64>,
    pub label: Vec<Element>,
    /// The gluings between groups: (face, side) to (the face across, the turn k, the shift c): z -> zeta^k z + c
    pub crossing: HashMap<(i64, usize), (i64, i64, Element)>,
    /// Faces with a side on a gluing, and each face's side count
    pub glued: Vec<bool>,
    pub sides: Vec<usize>,
}

/// Which kind of mesh a map's is.
#[derive(Debug, Clone)]
pub enum Mesh {
    Rhombs(Rhombs),
    Girih(Girih),
}

/// A level's corners and edges near a point.
#[derive(Debug, Clone, PartialEq)]
pub struct Near {
    /// Each corner's map place, normal and slope (the tangent of its steepest face's tilt from its normal)
    pub places: Vec<V3>,
    pub normals: Vec<V3>,
    pub slopes: Vec<f64>,
    /// How to place each exactly: a face it's on and its ring point there, from the face's root
    pub copy_face: Vec<i64>,
    pub copy_rel: Vec<[i64; 4]>,
    /// Each corner's home face
    pub home: Vec<i64>,
    /// The edges, each once (pairs of corners, the lower first)
    pub edges: Vec<[i64; 2]>,
    /// Each corner's neighbors, `width` a corner, -1 for none; the first one picked exactly
    pub neighbors: Vec<i64>,
    pub width: usize,
    /// The roots placed on the way (their faces)
    pub placed: Vec<i64>,
    /// How long the level's edges are at each corner (map units), on the face of those meeting there where they're
    /// longest: the mean of all the level's in the tiling's plane, as many times longer as that face's tiles' sides at
    /// the corner are on the map (the mean of just those would go by which ones meet there: a girih's aren't all of one
    /// length)
    pub cells: Vec<f64>,
    /// How far from the point it has every corner (map units; infinite: all the level has)
    pub within: f64,
}

fn norm3(a: V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Floats in order, those that aren't numbers last (as numpy sorts them).
fn float_order(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or_else(|| a.is_nan().cmp(&b.is_nan()))
}

fn fits(value: &IBig) -> bool {
    let limit = IBig::from(FIT);
    value < &limit && value > &-limit
}

fn small(value: &IBig) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn element_of(c: &[i64; 4]) -> Element {
    [IBig::from(c[0]), IBig::from(c[1]), IBig::from(c[2]), IBig::from(c[3])]
}

/// zeta^a times a ring element, for small coefficients: `z zeta^a = z @ table`.
fn turn_table(rule: &Rule, a: i64) -> [[i64; 4]; 4] {
    [0, 1, 2, 3].map(|j| rule.ring.power(a + j).map(|c| small(&c)))
}

fn turned(z: &[i64; 4], table: &[[i64; 4]; 4]) -> [i64; 4] {
    [0, 1, 2, 3].map(|l| (0..4).fold(0i64, |sum, j| sum.wrapping_add(z[j].wrapping_mul(table[j][l]))))
}

/// What every copy of a corner carries: its face, its ring point from the face's root, its map place and the
/// surface's normal there as its face has it.
struct Copies {
    face: Vec<i64>,
    rel: Vec<[i64; 4]>,
    ideal: Vec<[f64; 2]>,
    place: Vec<V3>,
    normal: Vec<V3>,
}

/// Where the copies' places and normals come from: the map's chart here (a flat one), or given (a smooth chart's,
/// worked out by whoever has it: every copy's, in the copies' order).
enum Source<'a> {
    Chart(&'a Ctx<'a>, &'a BTreeMap<i64, Placed>),
    Given(&'a [V3], &'a [V3]),
}

impl Copies {
    fn new(rule: &Rule, level: &Level, source: &Source, face: Vec<i64>, rel: Vec<[i64; 4]>) -> Result<Copies, Stop> {
        let (bx, by) = (rule.basis_x, rule.basis_y);
        let dot = |c: &[i64; 4], b: &[f64; 4]| {
            c[0] as f64 * b[0] + c[1] as f64 * b[1] + c[2] as f64 * b[2] + c[3] as f64 * b[3]
        };
        let ideal: Vec<[f64; 2]> = rel.iter().map(|c| [dot(c, &bx), dot(c, &by)]).collect();
        let (ctx, params) = match source {
            Source::Chart(ctx, params) => (ctx, params),
            Source::Given(places, normals) => {
                if places.len() != face.len() || normals.len() != face.len() {
                    return Err(Stop::Bad(format!(
                        "{} corners' copies, {} places and {} normals given",
                        face.len(),
                        places.len(),
                        normals.len()
                    )));
                }
                return Ok(Copies { face, rel, ideal, place: places.to_vec(), normal: normals.to_vec() });
            }
        };
        // A corner is three or four tiles' copies of one ring point from one face's root, so one place and one
        // normal: each worked out once, for the first of its copies (every copy's own were three times the chart's
        // work, a smooth chart's tree walks the most of it), and handed to them all
        // (by the keys packed where they fit: packed_corners())
        let keys: Vec<(i64, [i64; 4])> = (0..face.len()).map(|c| (face[c], rel[c])).collect();
        let (copy_of, own) = match packed_corners(&keys) {
            Some(packed) => first_seen(&packed),
            None => first_seen(&keys),
        };
        // Their places, and normals at their (u, v), kept on their faces (a smooth chart's moved off its
        // extraordinary corners), each from the chart in one walk
        let own_face: Vec<i64> = own.iter().map(|&c| face[c]).collect();
        let own_ideal: Vec<[f64; 2]> = own.iter().map(|&c| ideal[c]).collect();
        let places = ctx.map_points(level, &own_face, params, &own_ideal)?;
        let (mut u, mut v) = (Vec::with_capacity(own.len()), Vec::with_capacity(own.len()));
        for (i, &f) in own_face.iter().enumerate() {
            let at = params[&f];
            let fi = f as usize;
            let (du, dv) = ctx.frames.uv_float(fi, own_ideal[i][0], own_ideal[i][1]);
            u.push((at.uv[0] + ctx.small * du).clamp(0.0, 1.0));
            v.push((at.uv[1] + ctx.small * dv).clamp(0.0, 1.0));
        }
        let normals = ctx.chart.normals(&own_face, &u, &v)?;
        let place = copy_of.iter().map(|&i| places[i]).collect();
        let normal = copy_of.iter().map(|&i| normals[i]).collect();
        Ok(Copies { face, rel, ideal, place, normal })
    }
}

/// Near::cells, from the tiles' sides: each one's corners, its two copies and its face
fn cells_round(copies: &Copies, legs: &[[i64; 2]], ends: &[[usize; 2]], faces: &[i64], count: usize) -> Vec<f64> {
    let (mut stretch, mut sums, mut touched) = (vec![0.0f64; count], vec![[0.0f64; 2]; count], Vec::new());
    // (a face's together: they come so but for the rhombs' two halves)
    let mut order: Vec<usize> = (0..legs.len()).collect();
    order.sort_by_key(|&i| faces[i]);
    let mut all = 0.0;
    for run in order.chunk_by(|&i, &j| faces[i] == faces[j]) {
        for &i in run {
            let [a, b] = ends[i];
            let (p, q, m, n) = (copies.place[a], copies.place[b], copies.ideal[a], copies.ideal[b]);
            let long = [norm3([q[0] - p[0], q[1] - p[1], q[2] - p[2]]), (n[0] - m[0]).hypot(n[1] - m[1])];
            for v in legs[i].map(|v| v as usize) {
                if sums[v][1] == 0.0 {
                    touched.push(v);
                }
                sums[v] = [sums[v][0] + long[0], sums[v][1] + long[1]];
            }
            all += long[1];
        }
        for v in touched.drain(..) {
            let [on_map, ideal] = std::mem::take(&mut sums[v]);
            stretch[v] = stretch[v].max(on_map / ideal);
        }
    }
    let mean = all / legs.len().max(1) as f64;
    stretch.into_iter().map(|stretch| mean * stretch).collect()
}

/// A Near's normals, slopes, edges and neighbors from its corners' copies (`vertex_of`: each copy's corner, -1 for
/// none) and its tiles' edges (`legs`: pairs of corners, each one's direction from its first, a power of zeta in its
/// face's frame). Normals and slopes: each face a corner is on once. A corner's first neighbor is along the least of
/// its edges' directions among its home face's (or, with `group`, among the faces in its home's group).
#[allow(clippy::too_many_arguments)]
fn finish(
    out: &mut Near,
    n: i64,
    vertex_of: &[i64],
    copies: &Copies,
    legs: &[[i64; 2]],
    directions: &[i64],
    leg_faces: &[i64],
    group: Option<&[i64]>,
) {
    let count = out.home.len();
    // Each (corner, face) once, in order: the first copy of each
    let held: Vec<usize> = (0..vertex_of.len()).filter(|&c| vertex_of[c] >= 0).collect();
    let first = first_of_each_face(&held, vertex_of, &copies.face, count);
    let pairs: Vec<(usize, V3)> =
        first.iter().map(|&i| (vertex_of[held[i]] as usize, copies.normal[held[i]])).collect();
    let mut total = vec![[0.0f64; 3]; count];
    let mut faces_on = vec![0usize; count];
    let mut first_normal: Vec<Option<V3>> = vec![None; count];
    for &(v, normal) in &pairs {
        for k in 0..3 {
            total[v][k] += normal[k];
        }
        faces_on[v] += 1;
        first_normal[v].get_or_insert(normal);
    }
    out.normals = (0..count)
        .map(|v| {
            let length = norm3(total[v]);
            if length > NORMALS_CANCEL * faces_on[v] as f64 {
                let over = length.max(1e-300);
                [total[v][0] / over, total[v][1] / over, total[v][2] / over]
            } else {
                first_normal[v].unwrap_or([0.0; 3])
            }
        })
        .collect();
    out.slopes = vec![0.0; count];
    for &(v, normal) in &pairs {
        let c = out.normals[v][0] * normal[0] + out.normals[v][1] * normal[1] + out.normals[v][2] * normal[2];
        let tilt = if faces_on[v] > 1 { (1.0 - c * c).max(0.0).sqrt() / c.max(0.2) } else { 0.0 };
        let now = out.slopes[v];
        out.slopes[v] = if tilt.is_nan() || now.is_nan() { f64::NAN } else { now.max(tilt) };
    }
    // Edges, each once
    out.edges = edges_once(legs, count);
    // Each corner's first neighbor: along the least of the directions (zeta^k, from it) of its edges in its home face
    // (each leg from either end: its tail, whether it's away from the tail's home, its direction, its place in the
    // list, its head; in that order)
    let away = |tail: i64, face: i64| -> bool {
        let home = out.home[tail as usize];
        match group {
            None => face != home,
            Some(group) => group[face as usize] != group[home as usize],
        }
    };
    // (each corner's least (away, direction, which leg end) in one pass: what sorting them all and taking each
    // corner's first gave)
    let legs_count = legs.len();
    let mut least: Vec<Option<(bool, i64, usize, i64)>> = vec![None; count];
    let mut offer = |tail: i64, candidate: (bool, i64, usize, i64)| {
        let slot = &mut least[tail as usize];
        if slot.is_none_or(|now| candidate < now) {
            *slot = Some(candidate);
        }
    };
    for (i, leg) in legs.iter().enumerate() {
        offer(leg[0], (away(leg[0], leg_faces[i]), directions[i], i, leg[1]));
    }
    for (i, leg) in legs.iter().enumerate() {
        offer(leg[1], (away(leg[1], leg_faces[i]), (directions[i] + n / 2).rem_euclid(n), legs_count + i, leg[0]));
    }
    let first_neighbor: Vec<i64> = least.iter().map(|found| found.map_or(-1, |(_, _, _, head)| head)).collect();
    // Every neighbor from the edges, the first one first, then by number: each corner's row, its ends gathered by
    // corner and each corner's few sorted
    let mut starts = vec![0usize; count + 1];
    for e in &out.edges {
        starts[e[0] as usize + 1] += 1;
        starts[e[1] as usize + 1] += 1;
    }
    for c in 0..count {
        starts[c + 1] += starts[c];
    }
    let mut filled = starts.clone();
    let mut heads = vec![0i64; starts[count]];
    for e in &out.edges {
        for (tail, head) in [(e[0], e[1]), (e[1], e[0])] {
            heads[filled[tail as usize]] = head;
            filled[tail as usize] += 1;
        }
    }
    for c in 0..count {
        heads[starts[c]..starts[c + 1]].sort_unstable_by_key(|&head| (head != first_neighbor[c], head));
    }
    out.width = (0..count).map(|c| starts[c + 1] - starts[c]).max().unwrap_or(0).max(1);
    out.neighbors = vec![-1; count * out.width];
    for c in 0..count {
        for (rank, &head) in heads[starts[c]..starts[c + 1]].iter().enumerate() {
            out.neighbors[c * out.width + rank] = head;
        }
    }
}

/// A level's corners and edges whose tiles come within `reach` of `center` (map units): reach in the level's ideal
/// units (its tiles' edges), as far in map units as the face nearest center stretches them at most, and a tenth
/// more. An infinite reach: every tile the level has. On a smooth chart a call may stop at [`Stop::Need`]: given
/// what it names, it's made again.
#[allow(clippy::too_many_arguments)]
pub fn lattice_near(
    rule: &Rule,
    chart: &Chart,
    frames: &Frames,
    mesh: &Mesh,
    world: &World,
    level: &mut Level,
    center: V3,
    reach: f64,
) -> Result<Near, Stop> {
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
    let ctx = Ctx::new(rule, chart, frames, world, level.d);
    // Every face's root placed (the faces of all the level's tiles)
    let mut placed = Vec::new();
    let mut params = BTreeMap::new();
    let mut faces = tiles.face.clone();
    faces.sort_unstable();
    faces.dedup();
    for &f in &faces {
        params.insert(f, ctx.place_root(level, f, &mut placed)?);
    }
    let mut rows: Vec<usize> = (0..tiles.len()).collect();
    let mut within = f64::INFINITY;
    if !rows.is_empty() && reach.is_finite() {
        // Every tile's middle, all in one walk of the chart
        let cents: Vec<[f64; 2]> = rows
            .iter()
            .map(|&t| {
                let turn = rule.orient[tiles.rot[t] as usize][tiles.mirror[t] as usize];
                let middle = rule.middles[tiles.kind[t] as usize];
                [
                    level.rel[t][0] + (turn[0][0] * middle[0] + turn[0][1] * middle[1]),
                    level.rel[t][1] + (turn[1][0] * middle[0] + turn[1][1] * middle[1]),
                ]
            })
            .collect();
        let faces_of: Vec<i64> = rows.iter().map(|&t| tiles.face[t]).collect();
        let places = ctx.map_points(level, &faces_of, &params, &cents)?;
        let away: Vec<f64> = places
            .iter()
            .map(|place| norm3([place[0] - center[0], place[1] - center[1], place[2] - center[2]]))
            .collect();
        // (the nearest: the first that isn't a number, if any, as numpy's argmin has it)
        let nearest = (0..away.len())
            .find(|&t| away[t].is_nan())
            .unwrap_or_else(|| (0..away.len()).fold(0, |best, t| if away[t] < away[best] { t } else { best }));
        let stretch = level.scale * frames.sigma_hi[tiles.face[nearest] as usize];
        within = 1.1 * reach * stretch;
        rows.retain(|&t| {
            let size = level.scale * frames.sigma_hi[tiles.face[t] as usize];
            away[t] - rule.radii[tiles.kind[t] as usize] * size <= within
        });
    }
    let level = &*level;
    let source = Source::Chart(&ctx, &params);
    let mut near = match mesh {
        Mesh::Rhombs(mesh) => rhombs_near(rule, mesh, level, &source, &rows)?,
        Mesh::Girih(mesh) => pieces_near(rule, frames, mesh, level, &source, &rows)?,
    };
    (near.placed, near.within) = (placed, within);
    Ok(near)
}

/// The places and normals of the copies of the tiles `rows` of a level as the map's flat chart has them, in the
/// order [`lattice_given`] takes them: what a map with another kind of chart works out its own way.
pub fn copies_placed(
    rule: &Rule,
    chart: &Bilinear,
    frames: &Frames,
    mesh: &Mesh,
    world: &World,
    level: &mut Level,
    rows: &[usize],
) -> Result<(Vec<V3>, Vec<V3>), BadLevel> {
    let tiles = level.tiles;
    tiles.validate(rule).map_err(|error| BadLevel(error.0))?;
    if let Some(bad) =
        tiles.face.iter().find(|&&f| f < 0 || f as usize >= chart.len() || f as usize >= frames.ev_y.len())
    {
        return Err(BadLevel(format!("face {bad} of {}", chart.len())));
    }
    let flat = Chart::Flat(chart);
    let ctx = Ctx::new(rule, &flat, frames, world, level.d);
    let mut params = BTreeMap::new();
    let mut faces = tiles.face.clone();
    faces.sort_unstable();
    faces.dedup();
    for &f in &faces {
        params.insert(f, ctx.place_root(level, f, &mut Vec::new()).map_err(bad_of)?);
    }
    let n = rule.ring.n as usize;
    let mut face = Vec::new();
    let mut rel = Vec::new();
    for &t in rows {
        if t >= tiles.len() {
            return Err(BadLevel(format!("tile {t} of {}", tiles.len())));
        }
        let pose = (tiles.kind[t] as usize * n + tiles.rot[t] as usize) * 2 + tiles.mirror[t] as usize;
        let corners: Vec<[i64; 4]> = match mesh {
            Mesh::Rhombs(mesh) => mesh.corners.get(pose).map(|c| c.to_vec()),
            Mesh::Girih(mesh) => mesh.corners.get(pose).cloned(),
        }
        .ok_or_else(|| BadLevel("a tile the mesh's table hasn't".into()))?;
        for corner in corners {
            face.push(tiles.face[t]);
            rel.push([0, 1, 2, 3].map(|j| tiles.coef[4 * t + j].wrapping_add(corner[j])));
        }
    }
    let copies = Copies::new(rule, level, &Source::Chart(&ctx, &params), face, rel).map_err(bad_of)?;
    Ok((copies.place, copies.normal))
}

/// [`lattice_near`]'s corners and edges of the tiles `rows` of a level, their copies' places and normals given
/// (every corner of every one of those tiles, in the tiles' order: three a half rhomb, a girih mesh's `width` a
/// tile, the padding too): for a map whose chart isn't worked out here (a smooth one). The level's `rel` isn't
/// looked at, and no root is placed.
pub fn lattice_given(
    rule: &Rule,
    frames: &Frames,
    mesh: &Mesh,
    level: &Level,
    rows: &[usize],
    places: &[V3],
    normals: &[V3],
) -> Result<Near, BadLevel> {
    let tiles = level.tiles;
    tiles.validate(rule).map_err(|error| BadLevel(error.0))?;
    if let Some(row) = rows.iter().find(|&&t| t >= tiles.len()) {
        return Err(BadLevel(format!("tile {row} of {}", tiles.len())));
    }
    if let Some(bad) = tiles.face.iter().find(|&&f| f < 0 || f as usize >= frames.ev_y.len()) {
        return Err(BadLevel(format!("face {bad} of {}", frames.ev_y.len())));
    }
    let source = Source::Given(places, normals);
    match mesh {
        Mesh::Rhombs(mesh) => rhombs_near(rule, mesh, level, &source, rows),
        Mesh::Girih(mesh) => pieces_near(rule, frames, mesh, level, &source, rows),
    }
    .map_err(bad_of)
}
