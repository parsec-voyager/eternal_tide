//! A mesh's lattice near a point, what a surface map's 3D frames stand on: a level's points (each quad split into M x M
//! cells, each triangle into the halves of them) within reach of one of them, found face by face: each point's key, its
//! place from the point it was found round, its normal and slope, its neighbors, and the edges between the points
//! within the reach.
//!
//! A point is a [`Key`], the same from every face it's on: inside a face, the face and (I, J); on a mesh edge, the
//! edge and how far along it from its smaller vertex; at a mesh corner, the vertex. I, J and M are whole numbers of
//! any size (a level 300 deep is 2^300 cells across). A face's points near the walk are offsets from one of them in
//! floats, from its patch about that point: a regular face's Taylor expansion, an irregular one's leaves (in floats
//! while the level's steps are 2^-24 of the face or more, exactly past that).

use crate::chart::{Chart, V3};
use crate::hash::Map;
use crate::near::NORMALS_CANCEL;
use crate::numbers::{log_int, log_sum, quotient};
use crate::patch;
use crate::smooth::{BORDER_DEPTH, COARSE_DEPTH, Stop, shifted};
use crate::subdivide::shrinks_round;
use dashu::base::BitTest;
use dashu::integer::IBig;
use dashu::rational::RBig;
use std::collections::VecDeque;
use std::f64::consts::SQRT_2;

/// Two faces' normals at a point with a cosine this much under 1 or less are the surface going on (rounding, 0.1 degree)
const FOLD_LEAST: f64 = 1e-6;

/// A face's grid is sized by its Jacobian where the walk comes in only if by its least stretch anywhere it would be
/// more points than this; and only if the Jacobian changes by no more than LOCAL_BEND of its least stretch across the
/// grid; its reach is LOCAL_MARGIN wider, and a step more.
const LOCAL_LEAST: u128 = 256;
const LOCAL_BEND: f64 = 0.1;
const LOCAL_MARGIN: f64 = 1.25;
/// An irregular face's offsets are worked out in floats on a level of at most 2^this cells across (its steps 2^-24
/// of the face and more), exactly past that
const FLOAT_LEVEL_BITS: usize = 24;

/// Where a point inside a face steps to its neighbors: a quad's four ways, a triangle's six
const STEPS_QUAD: [(i64, i64); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const STEPS_TRIANGLE: [(i64, i64); 6] = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)];
/// How a point inside a face's side s steps into the face: a quad's one way, a triangle's two
const INWARD_QUAD: [&[(i64, i64)]; 4] = [&[(0, 1)], &[(-1, 0)], &[(0, -1)], &[(1, 0)]];
const INWARD_TRIANGLE: [&[(i64, i64)]; 3] = [&[(0, 1), (-1, 1)], &[(-1, 0), (0, -1)], &[(1, 0), (1, -1)]];

fn steps(sides: usize) -> &'static [(i64, i64)] {
    if sides == 4 { &STEPS_QUAD } else { &STEPS_TRIANGLE }
}

fn inward(sides: usize, s: usize) -> &'static [(i64, i64)] {
    if sides == 4 { INWARD_QUAD[s] } else { INWARD_TRIANGLE[s] }
}

/// How many steps either way a face's grid goes at most, and a few more, for each cell of the radius asked
/// ([`Mesh::near`]): as many of the shortest steps from the walk's center as the mean one is long, between these. On
/// cells 20 to 1 that's ten and a half: up to there every point within the radius is found, and on longer cells still
/// those within as many cells of a square's size, the ones a level is chosen by, up to some 110 to 1. (It was the least
/// until 25 December 2026: from some 9 to 1 a level's posts and beams stopped short on two sides.)
const LEAST_STEPS: f64 = 4.0;
const MOST_STEPS: f64 = 10.5;
/// How many times finer than the cells by a walk's center those of a face it comes to may be, and still have as many
/// steps as they ask for ([`Mesh::further`])
const FINER: f64 = 4.0;
/// About how far off a face's corners, of its parameters, its bounds are told ([`Mesh::growth`])
const TOLD_FROM: f64 = 0.35;
/// Toward the corner of a single quad on an open edge steps off the edge shrink as the way there, but for its log: this
/// much of a step more each time the way is e times shorter, from [`TOLD_FROM`] on. (The subdivision leaves a quarter
/// there of the edge's bend and of the surface's both. Without it tiles there were taken for too small, 6 times a
/// millionth of a side off the corner, and the ground had as many times fewer bars than elsewhere.)
const ONE_QUAD: f64 = 0.4;
/// A face's grid ([`Mesh::face_grid`]) from a point by a corner toward which steps grow is tried with so many first
const FEW_STEPS: i64 = 4;
/// How many times a level's radius off, in cells of its own, a point may be left out by a corner of many faces
/// ([`Mesh::near`]), and what that is: one whose power is less than this (seven quads or more, thirteen triangles)
const PAST: f64 = 1.25;
const MANY_FACES: f64 = -0.25;

/// Nearer an uneven corner than this, of its face's parameters, the surface's derivatives in floats are a stand-in's
/// ([`Mesh::uneven`]; they're rounding from some three times nearer)
const FLOATS_FROM: f64 = 1e-7;
/// A level of fewer cells across a face than 2 to this is coarse to a walk ([`Mesh::near_from`]): its radius may go round
/// a bend or a thin thing's rim, and the way there be further off than the points come to, by this share of the radius
const COARSE_BITS: usize = 12;
const BEND_ROOM: f64 = 0.5;
/// ... and it goes through so many points at most, or five for each of the mesh's faces (loose ones have four each on
/// their coarsest level), those round its center first: 3D frames of far more would fill the memory, whatever asked for
/// them
pub const MOST_POINTS: usize = 200_000;
/// ... and a face's grid ([`Mesh::face_grid`]) is of so many points at most, told before there's room made for any: what
/// a floor's may be, a thousand steps every way (cell_floor.rs's cell_reach), some 300 MB while it's looked through. By
/// long thin faces it's many more than the level keeps of them. (One face of a fine level had as many as its reach asked
/// for, whatever a level may have in all.)
const MOST_GRID: i64 = 2049 * 2049;

/// [`Mesh::corner_powers`] by a vertex of these faces and edges, where they're faces of one kind
fn powers_by(corners: &[Vec<usize>], faces: &[(usize, usize)], edges: &[usize]) -> Option<[f64; 2]> {
    let n = faces.len();
    let sides = corners[faces.first()?.0].len();
    if faces.iter().any(|&(f, _)| corners[f].len() != sides) {
        return None;
    }
    if edges.len() == n && n >= 3 {
        return Some([power(shrink_by(n, sides)); 2]);
    }
    if edges.len() != n + 1 {
        return None;
    }
    // An open edge's: what shrinks as in a mesh of twice as many faces, mirrored in the edge, whose points stay on it
    // (its waves round the corner, the longest ones), and the edge's own curve, by a half and then a quarter
    let mut shrinks = vec![0.5, 0.25];
    shrinks.extend((1..n).take(2).map(|wave| turned_by(wave as f64 / (2 * n) as f64, sides)));
    shrinks.sort_by(|a, b| b.total_cmp(a));
    Some(open_powers([shrinks[0], shrinks[1]]))
}

/// The power of the way to a corner steps go as, each split of whose surface leaves this much of what's by it
/// ([`shrink_by`])
fn power(shrink: f64) -> f64 {
    let power = -shrink.log2() - 1.0;
    // (a rounding off 0 is a regular corner's)
    if power.abs() < 1e-9 { 0.0 } else { power }
}

/// [`Mesh::corner_powers`] by a corner on an open edge, by how the surface shrinks the two ways it goes there, the most
/// of it left first. (Along the edge steps are as long as anywhere, however they grow on either side of it.)
fn open_powers(shrinks: [f64; 2]) -> [f64; 2] {
    [power(shrinks[0]).min(0.0), power(shrinks[1]).max(0.0)]
}

/// How big each split of a subdivision's surface leaves the faces round a corner of `n` of them beside the last: half by
/// a regular one, less by one of fewer (the second eigenvalue of the step there of Loop's scheme, for faces of three
/// `sides`, or of Catmull and Clark's)
pub fn shrink_by(n: usize, sides: usize) -> f64 {
    turned_by(1.0 / n as f64, sides)
}

/// ... and of what's round it the wave that many times (a share) round from one face to the next: 1/n is the surface's
/// own tilt, 2/n a saddle
fn turned_by(share: f64, sides: usize) -> f64 {
    let turn = (std::f64::consts::TAU * share).cos();
    if sides == 3 {
        0.375 + 0.25 * turn
    } else {
        (5.0 + turn + (std::f64::consts::PI * share).cos() * (2.0 * (9.0 + turn)).sqrt()) / 16.0
    }
}

/// A lattice point, the same from every face it's on; ordered as the add-on's key tuples are (vertices, then edges,
/// then points inside faces; each by its numbers in turn).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
    /// A mesh corner: its vertex
    Vertex(usize),
    /// On a mesh edge: the edge and how far along it from its smaller vertex
    Edge(usize, IBig),
    /// Inside a face: the face and (I, J)
    Face(usize, IBig, IBig),
}

/// A mesh the lattice can't be made on: faces that aren't triangles or quads, bounds that don't fit them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadMesh(pub String);

/// A mesh of quads and triangles as its lattice sees it: each face's corners and its sides' edges (and whether a side
/// runs from the edge's smaller vertex), each edge's faces, each vertex's faces and edges; and the bounds a walk sizes
/// a face's grid by: how far a step of a face's parameters moves its point at least and at most anywhere on it
/// (sigma_lo, sigma_hi), and how fast its derivatives change (bend).
#[derive(Debug)]
pub struct Mesh {
    sides: Vec<usize>,
    corners: Vec<Vec<usize>>,
    side_edge: Vec<Vec<usize>>,
    side_forward: Vec<Vec<bool>>,
    edge_sides: Vec<Vec<(usize, usize, bool)>>,
    vertex_faces: Vec<Vec<(usize, usize)>>,
    vertex_edges: Vec<Vec<usize>>,
    /// ([`Mesh::corner_powers`], by each vertex)
    vertex_powers: Vec<Option<[f64; 2]>>,
    subdivided: bool,
    sigma_lo: Vec<f64>,
    sigma_hi: Vec<f64>,
    sigma_most: f64,
    bend: Vec<f64>,
    /// Which of the mesh's parts each face is of (part_of())
    parts: Vec<usize>,
}

/// Which part of a mesh each face is of, the parts numbered as their first faces come: faces that share an edge are of
/// one (a monkey's eyes are parts of their own)
fn parts(side_edge: &[Vec<usize>], edge_sides: &[Vec<(usize, usize, bool)>]) -> Vec<usize> {
    let mut parts = vec![usize::MAX; side_edge.len()];
    let mut count = 0;
    for first in 0..side_edge.len() {
        if parts[first] != usize::MAX {
            continue;
        }
        parts[first] = count;
        let mut faces = vec![first];
        while let Some(f) = faces.pop() {
            for &(g, ..) in side_edge[f].iter().flat_map(|&e| &edge_sides[e]) {
                if parts[g] == usize::MAX {
                    parts[g] = count;
                    faces.push(g);
                }
            }
        }
        count += 1;
    }
    parts
}

/// A point of a lattice near a point: one on a face's side, shared with the faces round it, by its key; one inside a
/// face by its place in the grid the walk found it in (its offsets from the grid's first point, [`Near::origins`]):
/// a few thousand of those a build, each a key of whole numbers of a deep level's size (and a map's entry), were
/// most of the walk's time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Point {
    Shared(Key),
    Inside(usize, i64, i64),
}

/// A level's points near a point, as [`Mesh::near`] finds them: rows of points (their keys: [`Near::key`]), places
/// (the level's own units, the mesh's times M, from the point), normals, slopes (how steeply the surface falls away
/// from a point on a face's side: 0 inside one), whether each is within the reach (inner), neighbors (rows, -1 for
/// none, width a row: inside a face along its steps, a shared point's as [`Mesh::neighbors`] lists them), the edges
/// between inner points (rows, the smaller key first) and the row of the point they're round; and each face's grid's
/// first point (I, J), of the faces walked (origins). `short`: whether there were more within its reach than it may have
/// ([`MOST_POINTS`]), so it ends before that. (A level of frames is built again every few cells the drone goes, short or
/// not: [`crate::frames::due`].)
#[derive(Debug, Clone)]
pub struct Near {
    pub points: Vec<Point>,
    pub origins: Vec<Option<(IBig, IBig)>>,
    pub places: Vec<V3>,
    pub normals: Vec<V3>,
    pub slopes: Vec<f64>,
    pub inner: Vec<bool>,
    pub neighbors: Vec<i64>,
    pub width: usize,
    pub edges: Vec<[i64; 2]>,
    pub center_row: usize,
    pub short: bool,
}

/// Where a walk goes on that it doesn't come to from face to face: a face, a point (I, J) of the level there, and its
/// place from the center (the level's own units)
#[derive(Debug, Clone)]
pub struct Start {
    pub face: usize,
    pub point: (IBig, IBig),
    pub place: V3,
}

/// The faces a walk takes only in part, or not at all, for their cells are too small to see from far off
/// ([`crate::own_reach::OwnReach`], in the level's own units from the walk's center): those the walk itself passes
/// over, by the mesh's faces; the part of the mesh the walk begins on; the eye, and how many of the cells there off it
/// they're taken; and of each with cells near enough to see, how far from the eye, and where on it to begin (more than
/// once on one with more than one fold there)
pub struct InPart {
    pub of: usize,
    pub out: Vec<bool>,
    pub eye: V3,
    pub cells: f64,
    pub parts: Vec<(f64, Start)>,
}

/// What a walk ([`Mesh::near_from`]) has come to so far, for whoever says where it's to go on
pub struct Walked<'a> {
    done: &'a [bool],
    grids: &'a [FaceRows],
    grid_of: &'a [Option<usize>],
    /// How far its points go from its center (the level's own units)
    pub reach: f64,
}

impl Walked<'_> {
    pub fn came_to(&self, f: usize) -> bool {
        self.done[f]
    }

    /// The faces it came to, in turn (one it came to again more than once)
    pub fn faces(&self) -> impl ExactSizeIterator<Item = usize> {
        self.grids.iter().map(|grid| grid.face)
    }

    /// Whether it has the point (I, J) of a face it came to
    pub fn has(&self, f: usize, i: &IBig, j: &IBig) -> bool {
        self.grid_of[f].is_some_and(|at| {
            let first = &self.grids[at].origin;
            let place = (small(&(i - &first.0)), small(&(j - &first.1)));
            matches!(place, (Some(x), Some(y)) if FaceRows::row(self.grids, at, x, y).is_some())
        })
    }
}

/// Where a walk enters a face ([`Mesh::near_from`]): a point (I, J) of it, its place, and what goes for the part of the
/// mesh it's on (how far its points go, how many steps either way a face's grid may go by its center's cells)
#[derive(Clone)]
struct Entry {
    point: (IBig, IBig),
    place: V3,
    part: (f64, i64),
}

/// A face's grid of points near a walk (face_grid()): its offsets from the point it's found from (whole steps either
/// way), each point's place (row-major, I first; NaN where a curved triangle has no point), for a triangle how far
/// its long side is in steps of I + J, and the most steps it was let reach along I and along J (face_grid()'s D). `held`:
/// whether those are fewer than asked for, of [`MOST_GRID`]; `short`: and it ends within reach for that, so far off
pub(crate) struct Grid {
    pub(crate) di: (i64, i64),
    pub(crate) dj: (i64, i64),
    pub(crate) places: Vec<V3>,
    pub(crate) rem: f64,
    pub(crate) steps: [i64; 2],
    held: bool,
    pub(crate) short: Option<f64>,
}

/// A face's grid as the walk numbered its points: its face and first point (I, J), each point's row (-1: none,
/// row-major, count x width), whether it's inside the face (not on its sides), and the face's sides. A face walked again
/// (on another of its folds) has a grid for each time, `origin` the first's in all: how far a grid's own first point is
/// from that (shift), and the one before it
struct FaceRows {
    face: usize,
    origin: (IBig, IBig),
    shift: (i64, i64),
    before: Option<usize>,
    rows: Vec<i64>,
    count: usize,
    width: usize,
    inner: Vec<bool>,
    sides: usize,
}

impl FaceRows {
    /// The row of a face's point (x, y) steps from its first grid's first, in the last of its grids (at) or one before,
    /// and whether it's inside the face
    fn row(grids: &[FaceRows], at: usize, x: i64, y: i64) -> Option<(usize, bool)> {
        let mut next = Some(at);
        while let Some(grid) = next.map(|at| &grids[at]) {
            let (x, y) = (x - grid.shift.0, y - grid.shift.1);
            if (0..grid.count as i64).contains(&x) && (0..grid.width as i64).contains(&y) {
                let q = x as usize * grid.width + y as usize;
                if grid.rows[q] >= 0 {
                    return Some((grid.rows[q] as usize, grid.inner[q]));
                }
            }
            next = grid.before;
        }
        None
    }
}

impl Near {
    /// Row's key
    pub fn key(&self, row: usize) -> Key {
        match &self.points[row] {
            Point::Shared(key) => key.clone(),
            Point::Inside(f, x, y) => {
                let (i, j) = self.origins[*f].as_ref().expect("a point inside a face walked");
                Key::Face(*f, i + whole(*x), j + whole(*y))
            }
        }
    }
}

/// Two points in the order of their keys: a shared point is on a face's side, a vertex or an edge's, before every
/// point inside a face; inside one, their offsets from its grid's first point order them as their (I, J) do
fn key_order(a: &Point, b: &Point) -> std::cmp::Ordering {
    use std::cmp::Ordering::{Greater, Less};
    match (a, b) {
        (Point::Shared(x), Point::Shared(y)) => x.cmp(y),
        (Point::Shared(_), Point::Inside(..)) => Less,
        (Point::Inside(..), Point::Shared(_)) => Greater,
        (Point::Inside(f, x, y), Point::Inside(g, u, v)) => (f, x, y).cmp(&(g, u, v)),
    }
}

impl Grid {
    pub(crate) fn width(&self) -> usize {
        (self.dj.1 - self.dj.0 + 1) as usize
    }

    pub(crate) fn rows(&self) -> usize {
        (self.di.1 - self.di.0 + 1) as usize
    }
}

fn norm(x: V3) -> f64 {
    (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt()
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn whole(x: i64) -> IBig {
    IBig::from(x)
}

/// A whole number as an i64 if it fits
fn small(x: &IBig) -> Option<i64> {
    i64::try_from(x.clone()).ok()
}

fn bad<T>(text: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Bad(text.into()))
}

impl Mesh {
    /// From each face's corners (vertex numbers, in its loop's order) and the chart's bounds of each face (sigma_lo,
    /// sigma_hi, bend): edges numbered as faces first meet them.
    pub fn new(
        faces: Vec<Vec<usize>>,
        sigma_lo: Vec<f64>,
        sigma_hi: Vec<f64>,
        bend: Vec<f64>,
    ) -> Result<Mesh, BadMesh> {
        let count = faces.len();
        if faces.iter().any(|f| f.len() != 3 && f.len() != 4) {
            return Err(BadMesh("a face that isn't a triangle or a quad".into()));
        }
        if sigma_lo.len() != count || sigma_hi.len() != count || bend.len() != count {
            return Err(BadMesh(format!(
                "{count} faces, bounds for {}, {} and {}",
                sigma_lo.len(),
                sigma_hi.len(),
                bend.len()
            )));
        }
        let vertices = faces.iter().flatten().max().map_or(0, |&v| v + 1);
        let mut edge_index: Map<(usize, usize), usize> = Map::default();
        let mut edge_sides: Vec<Vec<(usize, usize, bool)>> = Vec::new();
        let mut side_edge = Vec::with_capacity(count);
        let mut side_forward = Vec::with_capacity(count);
        let mut vertex_faces: Vec<Vec<(usize, usize)>> = vec![Vec::new(); vertices];
        for (f, corners) in faces.iter().enumerate() {
            let k = corners.len();
            let (mut edges, mut forwards) = (vec![0; k], vec![false; k]);
            for s in 0..k {
                let (a, b) = (corners[s], corners[(s + 1) % k]);
                let key = (a.min(b), a.max(b));
                let e = *edge_index.entry(key).or_insert_with(|| {
                    edge_sides.push(Vec::new());
                    edge_sides.len() - 1
                });
                edge_sides[e].push((f, s, a < b));
                edges[s] = e;
                forwards[s] = a < b;
                vertex_faces[corners[s]].push((f, s));
            }
            side_edge.push(edges);
            side_forward.push(forwards);
        }
        let vertex_edges: Vec<Vec<usize>> = vertex_faces
            .iter()
            .map(|around| {
                let mut edges: Vec<usize> = around
                    .iter()
                    .flat_map(|&(f, c)| [side_edge[f][c], side_edge[f][(c + faces[f].len() - 1) % faces[f].len()]])
                    .collect();
                edges.sort_unstable();
                edges.dedup();
                edges
            })
            .collect();
        let powers = vertex_faces.iter().zip(&vertex_edges).map(|(round, edges)| powers_by(&faces, round, edges));
        let vertex_powers = powers.collect();
        let sigma_most = sigma_hi.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let parts = parts(&side_edge, &edge_sides);
        Ok(Mesh {
            sides: faces.iter().map(|f| f.len()).collect(),
            corners: faces,
            side_edge,
            side_forward,
            edge_sides,
            vertex_faces,
            vertex_edges,
            vertex_powers,
            subdivided: false,
            sigma_lo,
            sigma_hi,
            sigma_most,
            bend,
            parts,
        })
    }

    /// How far a point of face f is from its corner k, in its parameters, by how far it is from either end of each of
    /// the face's two ways (u and 1 - u, v and 1 - v): u + v from a triangle's first corner, 1 - u and 1 - v from its
    /// others, the further of the two ways from a quad's
    pub fn off_corner(&self, f: usize, k: usize, ends: [[f64; 2]; 2]) -> f64 {
        self.off(f, k, ends, |a, b| a + b).max(0.0)
    }

    /// [`Mesh::off_corner`]'s log, from the logs of the two ways' ends: past a float's range deep down
    pub fn log_off_corner(&self, f: usize, k: usize, log_ends: [[f64; 2]; 2]) -> f64 {
        self.off(f, k, log_ends, log_sum)
    }

    fn off(&self, f: usize, k: usize, [u, v]: [[f64; 2]; 2], sum: impl Fn(f64, f64) -> f64) -> f64 {
        let [at_u, at_v] = self.corner_ends(f, k);
        match (self.sides[f], k) {
            (3, 0) => sum(u[0], v[0]),
            (3, 1) => u[1],
            (3, _) => v[1],
            _ => u[at_u].max(v[at_v]),
        }
    }

    /// The end of each of face f's two ways its corner k is at: 0 where u (or v) is 0, 1 where it's 1
    pub fn corner_ends(&self, f: usize, k: usize) -> [usize; 2] {
        [(k == 1 || k == 2 && self.sides[f] == 4) as usize, (k >= 2) as usize]
    }

    /// How many faces are round face f's corner k
    pub fn corner_faces(&self, f: usize, k: usize) -> usize {
        self.vertex_faces[self.corners[f][k]].len()
    }

    /// On a subdivision's surface (Loop's or Catmull and Clark's), the power of the way to face f's corner k a step of
    /// the face's parameters shrinks as toward it: 0 by a regular corner (six triangles, four quads), more by one of
    /// fewer faces (by three triangles as the way itself, by four its 0.42th power), and less by one of more, where
    /// steps grow (by 14 its -0.26th). None where steps one way shrink or grow otherwise than those another
    /// ([`Mesh::corner_powers`]).
    pub fn corner_power(&self, f: usize, k: usize) -> Option<f64> {
        self.corner_powers(f, k).filter(|[least, most]| least == most).map(|[power, _]| power)
    }

    /// Whether one of face f's corners has so many faces that a walk by it stops short ([`Mesh::past_corner`])
    pub fn by_many_faces(&self, f: usize) -> bool {
        self.subdivided && (0..self.sides[f]).any(|k| self.corner_power(f, k).is_some_and(|power| power < MANY_FACES))
    }

    /// The least and the greatest of those powers, over the ways a step may go: the same by a corner with faces of one
    /// kind all round it. By one on an open edge steps along the edge are as long as anywhere, and those off it shrink
    /// (by one quad or triangle as the way itself, by two triangles as its 0.42th power) or grow (by four triangles
    /// or three quads or more). None where not even that is known: by a vertex its faces don't go round one by one, and
    /// where quads and triangles meet till the mesh is told that it's a subdivision's ([`Mesh::subdivided`]).
    pub fn corner_powers(&self, f: usize, k: usize) -> Option<[f64; 2]> {
        self.vertex_powers[self.corners[f][k]]
    }

    /// How many times as far as by its face's greatest stretch ([`Mesh::sigma_hi`], told off its corners) what lies
    /// within `r` of a point of face f (both in its parameters, the point as [`Mesh::off_corner`] takes one), or of any
    /// point within `about` of that one, may reach from it on a subdivision's surface: more than 1 by a corner of many
    /// faces, where steps grow without end, and less by one of few, where they shrink to nothing (on the smooth Darb
    /// torus and the smooth monkey a step by a corner of 3 to 16 faces is 0.25 to 0.97 times as long at most as this
    /// has it, half a side to a ten-thousandth off it)
    pub fn growth(&self, f: usize, ends: [[f64; 2]; 2], about: f64, r: f64) -> f64 {
        let (mut least, mut most) = (1.0f64, 1.0f64);
        for k in 0..self.sides[f] {
            let Some([power, _]) = self.corner_powers(f, k) else { continue };
            let off = self.off_corner(f, k, ends);
            if power > 1e-9 {
                // (a triangle's corner is off by its height's share: a step across it is up to 1.16 times as much)
                let far = off + about + 2.0 * r;
                if far < TOLD_FROM {
                    least = least.min((far / TOLD_FROM).powf(power));
                }
            } else if power < -1e-9 {
                let near = (off - about).max(r);
                if near < 2.0 * TOLD_FROM {
                    most = most.max((near / TOLD_FROM).powf(power) / (1.0 + power));
                }
            }
        }
        if most > 1.0 { most } else { least }
    }

    /// Whether a point of face f is by a corner of other than six triangles or four quads on a subdivision's surface:
    /// within twice `r` of it (both in the face's parameters, the point as [`Mesh::off_corner`] takes one). Toward such
    /// a corner the surface goes as a power of the way to it that's under 2 (by three quads its 1.29th), so its bend
    /// has no bound, and an expansion of it about the point tells nothing of what's `r` round. So too where floats have
    /// no derivatives of it, nearer than FLOATS_FROM.
    pub fn uneven(&self, f: usize, ends: [[f64; 2]; 2], r: f64) -> bool {
        (0..self.sides[f]).any(|k| {
            self.corner_powers(f, k).is_some_and(|powers| powers != [0.0; 2])
                && self.off_corner(f, k, ends) < (2.0 * r).max(FLOATS_FROM)
        })
    }

    /// Have the mesh's surface a subdivision's (Loop's or Catmull and Clark's): [`Mesh::pinched`] and the bars' sizes
    /// ([`crate::cells::grown`]) go by it from here
    pub fn subdivided(&mut self) {
        self.subdivided = true;
        let mut known: Map<(Vec<usize>, bool), Option<[f64; 2]>> = Map::default();
        for x in 0..self.vertex_faces.len() {
            let Some((sizes, open)) = self.mixed_round(x) else { continue };
            let powers = known.entry((sizes, open)).or_insert_with_key(|(sizes, open)| {
                let shrinks = shrinks_round(sizes, *open)?;
                Some(if *open { open_powers(shrinks) } else { [power(shrinks[0]), power(shrinks[1])] })
            });
            self.vertex_powers[x] = *powers;
        }
    }

    /// How many sides the faces round a vertex have in order, from the open edge or the one they read least from (and
    /// whether it's on an open edge), where they're quads and triangles both
    fn mixed_round(&self, x: usize) -> Option<(Vec<usize>, bool)> {
        let (faces, edges) = (&self.vertex_faces[x], &self.vertex_edges[x]);
        let open = edges.len() == faces.len() + 1;
        let first = self.sides[faces.first()?.0];
        if !open && edges.len() != faces.len() || faces.iter().all(|&(f, _)| self.sides[f] == first) {
            return None;
        }
        // (each face's two edges there, and from one face over the other edge to the next)
        let sides =
            |(f, c): (usize, usize)| [self.side_edge[f][c], self.side_edge[f][(c + self.sides[f] - 1) % self.sides[f]]];
        let rim = |e: usize| self.edge_sides[e].len() == 1;
        let (mut at, mut from) = match open {
            true => faces.iter().find_map(|&t| sides(t).into_iter().find(|&e| rim(e)).map(|e| (t, e)))?,
            false => (faces[0], sides(faces[0])[0]),
        };
        let mut sizes = vec![self.sides[at.0]];
        while sizes.len() < faces.len() {
            from = sides(at).into_iter().find(|&e| e != from)?;
            at = faces.iter().copied().find(|&t| t != at && sides(t).contains(&from))?;
            sizes.push(self.sides[at.0]);
        }
        let turned = |r: usize| [&sizes[r..], &sizes[..r]].concat();
        let least = (0..if open { 1 } else { sizes.len() }).map(turned).min()?;
        Some((least, open))
    }

    pub fn is_subdivided(&self) -> bool {
        self.subdivided
    }

    /// How long a step of face f's parameters is beside how long its sides say, at most, `out` (of a side's length)
    /// from a point of it on the surface; `off` tells how far the point is from each of the face's corners
    /// ([`Mesh::log_off_corner`]). Both by their logs: past a float's range deep down. Less than 1 by a subdivision's
    /// corners of few faces, toward which steps shrink ([`Mesh::corner_powers`]), by one on an open edge the way they
    /// shrink most: tiles are longer than that along the edge, and any finer they're speckle, thinner across than a
    /// pixel and without end. More than 1 by those of many, toward which steps grow, as the 0.14th power of the way by
    /// five quads, the 0.25th by thirteen triangles. (Left out, till 25 December 2026, tiles there were taken for as
    /// big as their face's: 30 halvings down straight over a corner of eight triangles a floor's finest levels were
    /// four too coarse, and most of the ground had no bars.)
    pub fn pinched(&self, f: usize, out: f64, off: impl Fn(usize) -> f64) -> f64 {
        if !self.subdivided {
            return 1.0;
        }
        let by = |k: usize| {
            let Some([_, power]) = self.corner_powers(f, k).filter(|&[_, most]| most != 0.0) else { return 1.0 };
            // (steps s^a long s off the corner: a way of w on the surface takes s to (s^(1 + a) + (1 + a) w)^(1 / (1 + a)))
            let (whole, told) = (1.0 + power, TOLD_FROM.ln());
            let from = whole * (off(k) - told).min(0.0);
            let way = |slower: f64| log_sum(from, whole.ln() + out - told - slower).min(0.0) / whole;
            if self.sides[f] == 4 && self.corner_faces(f, k) == 1 {
                // (by one quad's as the way there times its log: ONE_QUAD)
                let slower = |way: f64| (1.0 - ONE_QUAD * way).ln();
                let way = way(slower(way(0.0)));
                return (way + slower(way)).exp().max(1e-300);
            }
            (way(0.0) * power).exp().max(1e-300)
        };
        (0..self.sides[f]).map(by).product()
    }

    pub fn len(&self) -> usize {
        self.sides.len()
    }

    /// Face f's sides (3 or 4)
    pub fn sides(&self, f: usize) -> usize {
        self.sides[f]
    }

    /// How far a step of face f's parameters moves its point at least, anywhere on it
    pub fn sigma_lo(&self, f: usize) -> f64 {
        self.sigma_lo[f]
    }

    /// How far a step of face f's parameters moves its point at most, anywhere on it
    pub fn sigma_hi(&self, f: usize) -> f64 {
        self.sigma_hi[f]
    }

    pub fn is_empty(&self) -> bool {
        self.sides.is_empty()
    }

    // ----- the lattice's points: keys, and the faces they're on -----

    /// The key of face f's point (I, J) at a level of M cells across
    pub fn key(&self, f: usize, i: &IBig, j: &IBig, m: &IBig) -> Key {
        let zero = IBig::ZERO;
        let (s, t) = if self.sides[f] == 4 {
            let (i0, im, j0, jm) = (*i == zero, i == m, *j == zero, j == m);
            let (on_u, on_v) = (i0 || im, j0 || jm);
            if on_u && on_v {
                return Key::Vertex(self.corners[f][[0, 1, 3, 2][im as usize + 2 * jm as usize]]);
            }
            if !(on_u || on_v) {
                return Key::Face(f, i.clone(), j.clone());
            }
            if j0 {
                (0, i.clone())
            } else if im {
                (1, j.clone())
            } else if jm {
                (2, m - i)
            } else {
                (3, m - j)
            }
        } else {
            let (on0, on1, on2) = (*j == zero, &(i + j) == m, *i == zero);
            if on0 as u8 + on1 as u8 + on2 as u8 >= 2 {
                return Key::Vertex(
                    self.corners[f][if on2 && on0 {
                        0
                    } else if on0 {
                        1
                    } else {
                        2
                    }],
                );
            }
            if !(on0 || on1 || on2) {
                return Key::Face(f, i.clone(), j.clone());
            }
            if on0 {
                (0, i.clone())
            } else if on1 {
                (1, j.clone())
            } else {
                (2, m - j)
            }
        };
        Key::Edge(self.side_edge[f][s], if self.side_forward[f][s] { t } else { m - t })
    }

    /// The point t along side s of a face of k sides (from its corner s), as (I, J)
    pub(crate) fn side_point(k: usize, s: usize, t: &IBig, m: &IBig) -> (IBig, IBig) {
        let zero = IBig::ZERO;
        match (k, s) {
            (4, 0) | (3, 0) => (t.clone(), zero),
            (4, 1) => (m.clone(), t.clone()),
            (4, 2) => (m - t, m.clone()),
            (4, _) => (zero, m - t),
            (_, 1) => (m - t, t.clone()),
            _ => (zero, m - t),
        }
    }

    pub(crate) fn corner_point(k: usize, c: usize, m: &IBig) -> (IBig, IBig) {
        let zero = IBig::ZERO;
        match (k, c) {
            (_, 0) => (zero.clone(), zero),
            (_, 1) => (m.clone(), zero),
            (4, 2) => (m.clone(), m.clone()),
            _ => (zero, m.clone()),
        }
    }

    /// Face f's corners (its vertices) in its loop's order
    pub fn face_corners(&self, f: usize) -> &[usize] {
        &self.corners[f]
    }

    /// Whether a key is a point of the mesh's lattice m cells across a face
    pub fn has(&self, key: &Key, m: &IBig) -> bool {
        let on = |t: &IBig| *t >= IBig::ZERO && t <= m;
        match key {
            Key::Vertex(v) => *v < self.vertex_faces.len(),
            Key::Edge(e, t) => *e < self.edge_sides.len() && on(t),
            Key::Face(f, i, j) => match self.sides.get(*f) {
                Some(3) => on(i) && on(j) && i + j <= *m,
                Some(_) => on(i) && on(j),
                None => false,
            },
        }
    }

    /// Every (face, I, J) a key is
    pub fn params(&self, key: &Key, m: &IBig) -> Vec<(usize, IBig, IBig)> {
        match key {
            Key::Face(f, i, j) => vec![(*f, i.clone(), j.clone())],
            Key::Edge(e, t) => self.edge_sides[*e]
                .iter()
                .map(|&(f, s, forward)| {
                    let (i, j) = Self::side_point(self.sides[f], s, &if forward { t.clone() } else { m - t }, m);
                    (f, i, j)
                })
                .collect(),
            Key::Vertex(v) => self.vertex_faces[*v]
                .iter()
                .map(|&(f, c)| {
                    let (i, j) = Self::corner_point(self.sides[f], c, m);
                    (f, i, j)
                })
                .collect(),
        }
    }

    /// A key's (I, J) in a face it's on
    pub fn param_in(&self, key: &Key, m: &IBig, face: usize) -> Option<(IBig, IBig)> {
        self.params(key, m).into_iter().find(|(f, _, _)| *f == face).map(|(_, i, j)| (i, j))
    }

    /// Which of the mesh's parts face f is of: the faces reached from it across sides (a monkey's eyes are parts of
    /// their own)
    pub fn part_of(&self, f: usize) -> usize {
        self.parts[f]
    }

    /// The biggest stretch of any face's Jacobian: a level's cells in the mesh's units are nowhere longer, times M
    pub fn sigma_most(&self) -> f64 {
        self.sigma_most
    }

    /// How many parts the mesh is in
    pub fn part_count(&self) -> usize {
        self.parts.iter().max().map_or(0, |last| last + 1)
    }

    /// The faces round a corner of the mesh
    pub fn faces_at(&self, vertex: usize) -> impl Iterator<Item = usize> {
        self.vertex_faces[vertex].iter().map(|&(f, _)| f)
    }

    /// The face across face f's side s (None at the mesh's rim)
    pub fn across(&self, f: usize, s: usize) -> Option<usize> {
        self.edge_sides[self.side_edge[f][s]].iter().find(|&&(g, _, _)| g != f).map(|&(g, _, _)| g)
    }

    /// The face across face f's side s, the side of it that's the same edge (its first on it), and whether that side
    /// runs the same way (from the same corner) as f's: how a point along one side is counted along the other (None at
    /// the mesh's rim)
    pub fn side_across(&self, f: usize, s: usize) -> Option<(usize, usize, bool)> {
        let g = self.across(f, s)?;
        let edge = self.side_edge[f][s];
        let side = self.side_edge[g].iter().position(|&e| e == edge)?;
        Some((g, side, self.corners[g][side] == self.corners[f][s]))
    }

    /// A quad mesh's sides as arrays: each face's sides' edges and whether each runs from its edge's smaller vertex,
    /// each edge's vertices (smaller first), and the lowest numbered face on each edge and on each vertex (-1 for a
    /// vertex no face has). None where a face isn't a quad.
    #[allow(clippy::type_complexity)]
    pub fn quad_sides(&self) -> Option<(Vec<[i64; 4]>, Vec<[bool; 4]>, Vec<[i64; 2]>, Vec<i64>, Vec<i64>)> {
        if self.sides.iter().any(|&k| k != 4) {
            return None;
        }
        let side_edge = self.side_edge.iter().map(|e| [e[0] as i64, e[1] as i64, e[2] as i64, e[3] as i64]).collect();
        let side_forward = self.side_forward.iter().map(|f| [f[0], f[1], f[2], f[3]]).collect();
        let edges = self
            .edge_sides
            .iter()
            .map(|sides| {
                let &(f, s, forward) = &sides[0];
                let (a, b) = (self.corners[f][s] as i64, self.corners[f][(s + 1) % 4] as i64);
                if forward { [a, b] } else { [b, a] }
            })
            .collect();
        let edge_home =
            self.edge_sides.iter().map(|sides| sides.iter().map(|&(g, _, _)| g as i64).min().unwrap_or(-1)).collect();
        let vertex_home =
            self.vertex_faces.iter().map(|around| around.iter().map(|&(g, _)| g as i64).min().unwrap_or(-1)).collect();
        Some((side_edge, side_forward, edges, edge_home, vertex_home))
    }

    /// The sides of face f its point (I, J) is on
    fn sides_on(&self, f: usize, i: &IBig, j: &IBig, m: &IBig) -> Vec<usize> {
        let zero = IBig::ZERO;
        let on: Vec<bool> = if self.sides[f] == 4 {
            vec![*j == zero, i == m, j == m, *i == zero]
        } else {
            vec![*j == zero, &(i + j) == m, *i == zero]
        };
        (0..on.len()).filter(|&s| on[s]).collect()
    }

    /// A key's neighbors a cell away: inside a face along its steps; inside an edge along it either way and a step
    /// into each of its faces; at a corner along each of its edges. Each as (its key, a face both are on, the key's
    /// (I, J) there, the neighbor's).
    #[allow(clippy::type_complexity)]
    pub fn neighbors(&self, key: &Key, m: &IBig) -> Vec<(Key, usize, (IBig, IBig), (IBig, IBig))> {
        let mut out = Vec::new();
        match key {
            Key::Face(f, i, j) => {
                for &(di, dj) in steps(self.sides[*f]) {
                    let (ti, tj) = (i + whole(di), j + whole(dj));
                    out.push((self.key(*f, &ti, &tj, m), *f, (i.clone(), j.clone()), (ti, tj)));
                }
            }
            Key::Edge(e, t) => {
                let (f, s, forward) = self.edge_sides[*e][0];
                let k = self.sides[f];
                let here = Self::side_point(k, s, &if forward { t.clone() } else { m - t }, m);
                for step in [1, -1] {
                    let along = t + whole(step);
                    let there = Self::side_point(k, s, &if forward { along.clone() } else { m - &along }, m);
                    out.push((self.key(f, &there.0, &there.1, m), f, here.clone(), there));
                }
                for &(f, s, forward) in &self.edge_sides[*e] {
                    let k = self.sides[f];
                    let here = Self::side_point(k, s, &if forward { t.clone() } else { m - t }, m);
                    for &(di, dj) in inward(k, s) {
                        let there = (&here.0 + whole(di), &here.1 + whole(dj));
                        out.push((self.key(f, &there.0, &there.1, m), f, here.clone(), there));
                    }
                }
            }
            Key::Vertex(v) => {
                for &e in &self.vertex_edges[*v] {
                    let (f, s, _forward) = self.edge_sides[e][0];
                    let k = self.sides[f];
                    let at_start = self.corners[f][s] == *v;
                    let (from, to) = if at_start { (IBig::ZERO, IBig::ONE) } else { (m.clone(), m - IBig::ONE) };
                    let here = Self::side_point(k, s, &from, m);
                    let there = Self::side_point(k, s, &to, m);
                    out.push((self.key(f, &there.0, &there.1, m), f, here, there));
                }
            }
        }
        out
    }

    // ----- a face's points near the walk -----

    /// Face f's points (I + gi, J + gj) of a level of M cells across from its point (I, J), in the level's own units
    /// (the mesh's times M): a flat face's bilinear patch exactly; a smooth chart's regular face from its patch's
    /// expansion about (I, J), an irregular one's from its leaves (in floats on a level of 2^24 cells or fewer,
    /// exactly past that), as the add-on's charts' grid_offsets() work them out.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn grid_offsets(
        chart: &Chart,
        f: usize,
        i: &IBig,
        j: &IBig,
        m: &IBig,
        gi: &[f64],
        gj: &[f64],
    ) -> Result<Vec<V3>, Stop> {
        match chart {
            Chart::Flat(flat) => Ok(gi.iter().zip(gj).map(|(&x, &y)| flat.grid_offset(f, i, j, m, x, y)).collect()),
            Chart::Smooth(smooth) => {
                if smooth.regular[f] {
                    let n = smooth.order;
                    let size = n * n * 3;
                    let mut e = shifted(&smooth.patches[f * size..(f + 1) * size], n, quotient(i, m), quotient(j, m));
                    let inv_m = quotient(&IBig::ONE, m);
                    for a in 0..n {
                        for b in 0..n {
                            let step = if a + b > 0 { inv_m.powf((a + b) as f64 - 1.0) } else { 0.0 };
                            for x in 0..3 {
                                e[(a * n + b) * 3 + x] *= step;
                            }
                        }
                    }
                    let found = patch::values(&e, n, gi, gj, 0, 0).map_err(|error| Stop::Bad(format!("{error:?}")))?;
                    return Ok(found.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect());
                }
                let bits = m.bit_len();
                if bits <= FLOAT_LEVEL_BITS + 1 && *m <= (IBig::ONE << FLOAT_LEVEL_BITS) {
                    // In floats, from the float tree (by a border as deep as the steps need)
                    let depth = BORDER_DEPTH.min(COARSE_DEPTH.max(bits / 2 + 12));
                    let (step, u, v) = (quotient(&IBig::ONE, m), quotient(i, m), quotient(j, m));
                    let faces = vec![f as i64; gi.len()];
                    let us: Vec<f64> = gi.iter().map(|&x| u + step * x).collect();
                    let vs: Vec<f64> = gj.iter().map(|&y| v + step * y).collect();
                    let points = smooth.evaluate(&faces, &us, &vs, &[(0, 0)], Some(depth))?;
                    let base = smooth.evaluate(&[f as i64], &[u], &[v], &[(0, 0)], Some(depth))?;
                    let base = [base[0][0], base[0][1], base[0][2]];
                    return Ok(points[0]
                        .chunks_exact(3)
                        .map(|p| [(p[0] - base[0]) / step, (p[1] - base[1]) / step, (p[2] - base[2]) / step])
                        .collect());
                }
                let (u, v, h) = (
                    RBig::from(i.clone()) / RBig::from(m.clone()),
                    RBig::from(j.clone()) / RBig::from(m.clone()),
                    RBig::ONE / RBig::from(m.clone()),
                );
                smooth.offsets(f, &u, &v, &h, gi, gj)
            }
        }
    }

    /// Faces' Jacobians' columns at float (u, v), as the add-on's charts' jacobians() give them (a smooth chart's
    /// walked down its irregular faces' trees as far as COARSE_DEPTH by a border)
    fn jacobians(chart: &Chart, faces: &[i64], u: &[f64], v: &[f64]) -> Result<Vec<(V3, V3)>, Stop> {
        match chart {
            Chart::Flat(flat) => Ok((0..faces.len()).map(|t| flat.jacobian(faces[t] as usize, u[t], v[t])).collect()),
            Chart::Smooth(smooth) => {
                let found = smooth.evaluate(faces, u, v, &[(1, 0), (0, 1)], Some(COARSE_DEPTH))?;
                Ok((0..faces.len())
                    .map(|t| {
                        (
                            [found[0][3 * t], found[0][3 * t + 1], found[0][3 * t + 2]],
                            [found[1][3 * t], found[1][3 * t + 1], found[1][3 * t + 2]],
                        )
                    })
                    .collect())
            }
        }
    }

    /// How many steps along I and along J a point far away (the level's units) from face f's point (I, J) is at most,
    /// and a step's length there at most: the box round the ball's preimage under the face's Jacobian there,
    /// LOCAL_MARGIN wider and a step more; None where the Jacobian may change across it by more than LOCAL_BEND of its
    /// least stretch, or is degenerate there.
    #[allow(clippy::too_many_arguments)]
    fn local_steps(
        &self,
        chart: &Chart,
        f: usize,
        i: &IBig,
        j: &IBig,
        m: &IBig,
        far: f64,
    ) -> Result<Option<(i64, i64, f64)>, Stop> {
        let (a, b) = Self::jacobians(chart, &[f as i64], &[quotient(i, m)], &[quotient(j, m)])?[0];
        let (aa, ab, bb) = (dot(a, a), dot(a, b), dot(b, b));
        let det = aa * bb - ab * ab;
        if !(det > 0.0 && det.is_finite()) {
            return Ok(None);
        }
        let (mean, gap) = ((aa + bb) / 2.0, ((aa - bb) / 2.0).hypot(ab));
        let (least, most) = ((mean - gap).max(0.0).sqrt(), (mean + gap).sqrt());
        let steps_i = norm([bb * a[0] - ab * b[0], bb * a[1] - ab * b[1], bb * a[2] - ab * b[2]]) / det;
        let steps_j = norm([aa * b[0] - ab * a[0], aa * b[1] - ab * a[1], aa * b[2] - ab * a[2]]) / det;
        let (di, dj) = (far * steps_i * LOCAL_MARGIN + 1.0, far * steps_j * LOCAL_MARGIN + 1.0);
        if !(di.is_finite() && dj.is_finite()) {
            return Ok(None);
        }
        let change = self.bend[f] * di.hypot(dj) * quotient(&IBig::ONE, m);
        // (A NaN change is no reason to trust it)
        #[allow(clippy::neg_cmp_op_on_partial_ord)]
        if !(change <= LOCAL_BEND * least) {
            return Ok(None);
        }
        Ok(Some((di.ceil() as i64, dj.ceil() as i64, most * (1.0 + LOCAL_BEND) * 2f64.sqrt())))
    }

    /// The grid of face f's points di and dj steps either way of its point (I, J) placed at reference (the walk's
    /// units: scale times the level's own), cut at the face's sides; a curved triangle's points past its long side
    /// NaN (a subdivision surface has no piece there). Of more than [`MOST_GRID`] points, those of fewer steps
    #[allow(clippy::too_many_arguments)]
    fn grid(
        &self,
        chart: &Chart,
        f: usize,
        i: &IBig,
        j: &IBig,
        m: &IBig,
        reference: V3,
        di: i64,
        dj: i64,
        scale: f64,
    ) -> Result<Grid, Stop> {
        let span = |at: &IBig, d: i64| -> (i64, i64) {
            let d_big = whole(d);
            let low = if at < &d_big { small(at).unwrap_or(d) } else { d };
            let room = m - at;
            let high = if room < d_big { small(&room).unwrap_or(d) } else { d };
            (-low, high)
        };
        let long = |(low, high): (i64, i64)| i128::from(high) - i128::from(low) + 1;
        let (mut ri, mut rj, mut steps) = (span(i, di), span(j, dj), [di, dj]);
        let held = long(ri) * long(rj) > i128::from(MOST_GRID);
        if held {
            // (the way that has few of them keeps them all)
            let side = MOST_GRID.isqrt();
            let few = long(ri).min(long(rj)).min(i128::from(side)) as i64;
            for (range, steps) in [&mut ri, &mut rj].into_iter().zip(&mut steps) {
                let most = if long(*range) <= i128::from(few) { few } else { MOST_GRID / few };
                if long(*range) > i128::from(most) {
                    let near = range.1.min(-range.0);
                    *steps = ((most - 1) / 2).max(most - 1 - near);
                    *range = (range.0.max(-*steps), range.1.min(*steps));
                }
            }
        }
        let rem_big = m - i - j;
        let cap = IBig::ONE << 60;
        let rem = quotient(&if rem_big < cap { rem_big } else { cap }, &IBig::ONE);
        let triangle = self.sides[f] == 3 && !chart.flat();
        let (mut gi, mut gj, mut at) = (Vec::new(), Vec::new(), Vec::new());
        let width = (rj.1 - rj.0 + 1) as usize;
        let count = (ri.1 - ri.0 + 1) as usize * width;
        for x in ri.0..=ri.1 {
            for y in rj.0..=rj.1 {
                if !triangle || (x + y) as f64 <= rem {
                    gi.push(x as f64);
                    gj.push(y as f64);
                    at.push(((x - ri.0) as usize) * width + (y - rj.0) as usize);
                }
            }
        }
        let offsets = Self::grid_offsets(chart, f, i, j, m, &gi, &gj)?;
        let mut places = vec![[f64::NAN; 3]; count];
        for (&k, o) in at.iter().zip(&offsets) {
            places[k] = [reference[0] + scale * o[0], reference[1] + scale * o[1], reference[2] + scale * o[2]];
        }
        Ok(Grid { di: ri, dj: rj, places, rem, steps, held, short: None })
    }

    /// A grid held to [`MOST_GRID`] points, with how far off it ends if that's within reach
    #[allow(clippy::too_many_arguments)]
    fn ends_short(&self, f: usize, i: &IBig, j: &IBig, m: &IBig, reference: V3, reach: f64, grid: Grid) -> Grid {
        let [a, b] = self.stops_off(f, i, j, m, grid.steps, &grid, [0.0; 3]);
        let off = a.min(b);
        let short = off < reach || self.left_to_come(f, i, j, m, grid.steps, &grid, reference, reach) != [false; 2];
        Grid { short: short.then(|| off.min(reach)), ..grid }
    }

    /// The grid of face f's points within reach of the walk's origin, found from its point (I, J) placed at reference
    /// (in scale times the level's own units): as many steps either way as the face's Jacobian there takes to reach
    /// that far (local_steps()), unless a point where the grid stops short of the face's sides is within reach; else as
    /// many as its least stretch anywhere takes, and twice as many while the window still goes on past them; no more
    /// than cap, nor than [`MOST_GRID`] points have.
    ///
    /// The least stretch is told off the face's corners ([`Mesh::growth`]), and toward one of few faces steps shrink
    /// without end: by a corner of three quads the grid stopped after two steps of the three there are to the window's
    /// edge, or, from a point outside the window, before it came to the window at all. A level of a smooth map lacked
    /// its bars there, at the window's edge or on the whole of the face (found by crates/surface's random dives, 25
    /// December 2026).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn face_grid(
        &self,
        chart: &Chart,
        f: usize,
        i: &IBig,
        j: &IBig,
        m: &IBig,
        reference: V3,
        reach: f64,
        cap: i64,
        scale: f64,
    ) -> Result<Grid, Stop> {
        let distance = norm(reference) + reach;
        let sigma = self.sigma_lo[f].max(1e-12 * self.sigma_hi[f]).max(1e-300) * scale;
        let far = distance / sigma;
        let d = if far.is_finite() { ((far.ceil() as i64).saturating_add(1)).min(cap) } else { cap };
        let extent = |at: &IBig| -> u128 {
            let d_big = whole(d);
            let low = if at < &d_big { at.clone() } else { d_big.clone() };
            let room = m - at;
            let high = if room < d_big { room } else { d_big };
            u128::try_from(low + high + IBig::ONE).unwrap_or(u128::MAX)
        };
        if extent(i).saturating_mul(extent(j)) > LOCAL_LEAST {
            // By a corner toward which steps grow they're longer than floats say, or than those a little off it: few to
            // begin with, and twice as many each time they fall short. (As many as floats said, 21 levels down straight
            // over a corner of eight triangles, were 700 either way for the 20 there are, more for each level further:
            // 9 s a floor at 40, 27 at 60. As many as the face's least stretch takes were 1000 for 30 by one of 32)
            if self.grows_by(f, i, j, m) {
                // (each way by itself: by an open edge's corner of many faces steps grow off the edge alone. Both twice
                // as many, 60 halvings down by one of seven triangles, were a million points a level, a thousand along
                // the edge and as many off it, where a step is longer than the view is wide)
                let mut steps = [FEW_STEPS.min(cap); 2];
                loop {
                    let grid = self.grid(chart, f, i, j, m, reference, steps[0], steps[1], scale)?;
                    if grid.held {
                        return Ok(self.ends_short(f, i, j, m, reference, reach, grid));
                    }
                    let short = self.short_of(f, i, j, m, steps, &grid, reach + Self::last_step(i, j, m, steps, &grid));
                    let crossed = self.crossed_ways(f, i, j, m, steps, &grid, [0.0; 3], reach);
                    let left = self.left_to_come(f, i, j, m, steps, &grid, reference, reach);
                    let more = [0, 1].map(|w| steps[w] < cap && (crossed[w] || left[w] || short[w] && steps[w] < d));
                    if more == [false; 2] {
                        return Ok(grid);
                    }
                    for w in 0..2 {
                        if more[w] {
                            steps[w] = (2 * steps[w]).min(if steps[w] < d { d } else { cap });
                        }
                    }
                }
            }
            if let Some((di, dj, step)) = self.local_steps(chart, f, i, j, m, distance / scale)?
                && (di < d || dj < d)
            {
                let steps = [di.min(d), dj.min(d)];
                let grid = self.grid(chart, f, i, j, m, reference, steps[0], steps[1], scale)?;
                if grid.held {
                    return Ok(self.ends_short(f, i, j, m, reference, reach, grid));
                }
                if self.short_of(f, i, j, m, steps, &grid, reach + step * scale) == [false; 2]
                    && self.left_to_come(f, i, j, m, steps, &grid, reference, reach) == [false; 2]
                {
                    return Ok(grid);
                }
            }
        }
        let mut d = d;
        loop {
            let grid = self.grid(chart, f, i, j, m, reference, d, d, scale)?;
            if grid.held {
                return Ok(self.ends_short(f, i, j, m, reference, reach, grid));
            }
            let goes_on = || {
                self.crossed(f, i, j, m, [d; 2], &grid, [0.0; 3], reach)
                    || self.left_to_come(f, i, j, m, [d; 2], &grid, reference, reach) != [false; 2]
            };
            if d >= cap || !goes_on() {
                return Ok(grid);
            }
            d = d.saturating_mul(2).min(cap);
        }
    }

    /// Whether a point is by a corner of its face toward which steps grow without end, within a hundredth of a side
    fn grows_by(&self, f: usize, i: &IBig, j: &IBig, m: &IBig) -> bool {
        let ends = [i, j].map(|x| [quotient(x, m), quotient(&(m - x), m)]);
        self.subdivided
            && (0..self.sides[f]).any(|k| {
                self.corner_powers(f, k).is_some_and(|[least, _]| least < 0.0) && self.off_corner(f, k, ends) < 1e-2
            })
    }

    /// Which way, I or J, a grid of so many steps either way of a point placed at reference has yet to come to all of
    /// the face there may be within reach: neither once one of its points is, or it goes on as far as reaches past the
    /// walk's origin
    #[allow(clippy::too_many_arguments)]
    fn left_to_come(
        &self,
        f: usize,
        i: &IBig,
        j: &IBig,
        m: &IBig,
        steps: [i64; 2],
        grid: &Grid,
        reference: V3,
        reach: f64,
    ) -> [bool; 2] {
        if grid.places.iter().any(|&p| norm(p) <= reach) {
            return [false; 2];
        }
        self.crossed_ways(f, i, j, m, steps, grid, reference, norm(reference) + reach)
    }

    /// Whether any of the lines where a grid of di and dj steps either way stops short of the face's sides comes within
    /// so far of a point between two of the grid's points
    #[allow(clippy::too_many_arguments)]
    fn crossed(
        &self,
        f: usize,
        i: &IBig,
        j: &IBig,
        m: &IBig,
        steps: [i64; 2],
        grid: &Grid,
        of: V3,
        within: f64,
    ) -> bool {
        self.crossed_ways(f, i, j, m, steps, grid, of, within) != [false; 2]
    }

    /// [`Mesh::crossed`], of the lines where I stops and of those where J does
    #[allow(clippy::too_many_arguments)]
    fn crossed_ways(
        &self,
        f: usize,
        i: &IBig,
        j: &IBig,
        m: &IBig,
        [di, dj]: [i64; 2],
        grid: &Grid,
        of: V3,
        within: f64,
    ) -> [bool; 2] {
        self.stops_off(f, i, j, m, [di, dj], grid, of).map(|off| off < within)
    }

    /// How far off a point the lines are where a grid stops short of its face's sides, those where I does and those
    /// where J does: infinite where it doesn't
    #[allow(clippy::too_many_arguments)]
    fn stops_off(&self, f: usize, i: &IBig, j: &IBig, m: &IBig, [di, dj]: [i64; 2], grid: &Grid, of: V3) -> [f64; 2] {
        let (rows, width) = (grid.rows(), grid.width());
        let point = |x: usize, y: usize| {
            let out = self.sides[f] == 3 && (grid.di.0 + x as i64 + grid.dj.0 + y as i64) as f64 > grid.rem;
            (!out).then(|| [0, 1, 2].map(|k| grid.places[x * width + y][k] - of[k]))
        };
        let off = |line: Vec<Option<V3>>| {
            let ends = line.windows(2).filter_map(|ends| ends[0].zip(ends[1]));
            ends.map(|(a, b)| {
                let way = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let along = (-dot(a, way) / dot(way, way)).clamp(0.0, 1.0);
                norm([0, 1, 2].map(|k| a[k] + along * way[k]))
            })
            .fold(f64::INFINITY, f64::min)
        };
        let row = |x: usize| (0..width).map(|y| point(x, y)).collect();
        let column = |y: usize| (0..rows).map(|x| point(x, y)).collect();
        let (di, dj) = (whole(di), whole(dj));
        let told = |stops: bool, line: &dyn Fn() -> Vec<Option<V3>>| if stops { off(line()) } else { f64::INFINITY };
        [
            told(i > &di, &|| row(0)).min(told(&(i + &di) < m, &|| row(rows - 1))),
            told(j > &dj, &|| column(0)).min(told(&(j + &dj) < m, &|| column(width - 1))),
        ]
    }

    /// A face's grid that the most steps it was let reach held back, gone on with: the ways it stops short of what's
    /// within reach (r_out), up to as many steps as its cells there ask for, by their size and thinness (most). The
    /// steps a walk's center allows are told by its own cells, and by an uneven corner of a smooth map a face's may be
    /// several times finer than its neighbor's: a level's posts and beams stopped short on that side (until 26 December
    /// 2026).
    #[allow(clippy::too_many_arguments)]
    fn further(
        &self,
        chart: &Chart,
        f: usize,
        i: &IBig,
        j: &IBig,
        m: &IBig,
        reference: V3,
        [r_in, r_out]: [f64; 2],
        mut grid: Grid,
        most: impl Fn(f64, f64, bool) -> i64,
    ) -> Result<Grid, Stop> {
        let mut steps = grid.steps;
        loop {
            let mut short = self.crossed_ways(f, i, j, m, steps, &grid, [0.0; 3], r_out);
            if short == [false; 2] {
                if self.left_to_come(f, i, j, m, steps, &grid, reference, r_out) == [false; 2] {
                    return Ok(grid);
                }
                short = [true; 2];
            }
            // (the cells wanted, or, with none of them on the lines, those of the ring round them)
            let cells = |reach: f64| Self::cells_where_it_stops(i, j, m, steps, short, &grid, reach);
            let most = cells(r_in)
                .map(|(mean, thin)| most(mean, thin, true))
                .or_else(|| cells(r_out).map(|(mean, thin)| most(mean, thin, false)))
                .unwrap_or(0);
            let next =
                [0, 1].map(|way| if short[way] { (2 * steps[way]).min(most).max(steps[way]) } else { steps[way] });
            if next == steps {
                return Ok(grid);
            }
            steps = next;
            grid = self.grid(chart, f, i, j, m, reference, steps[0], steps[1], 1.0)?;
            if grid.held {
                return Ok(self.ends_short(f, i, j, m, reference, r_out, grid));
            }
        }
    }

    /// How long a grid's steps are, and how thin its cells (a cell's height over its longer side: a skewed one's may be
    /// far less than its shorter side), on the whole along the lines where it stops short the ways asked, by their
    /// places within reach
    fn cells_where_it_stops(
        i: &IBig,
        j: &IBig,
        m: &IBig,
        [di, dj]: [i64; 2],
        ways: [bool; 2],
        grid: &Grid,
        reach: f64,
    ) -> Option<(f64, f64)> {
        let (rows, width) = (grid.rows(), grid.width());
        let (di, dj) = (whole(di), whole(dj));
        let stops = [
            (ways[0] && i > &di).then_some((0, 1, true)),
            (ways[0] && &(i + &di) < m).then_some((rows - 1, rows - 2, true)),
            (ways[1] && j > &dj).then_some((0, 1, false)),
            (ways[1] && &(j + &dj) < m).then_some((width - 1, width - 2, false)),
        ];
        let (mut length, mut height, mut count) = (0.0, 0.0, 0.0);
        for (last, before, row) in stops.into_iter().flatten() {
            let place =
                |line: usize, along: usize| grid.places[if row { line * width + along } else { along * width + line }];
            for n in 1..if row { width } else { rows } {
                let at = place(last, n);
                let [across, along] = [place(before, n), place(last, n - 1)].map(|p| [0, 1, 2].map(|k| at[k] - p[k]));
                let (a, b) = (norm(across), norm(along));
                let thin = norm(cross(across, along)) / a.max(b);
                // (a curved triangle's places past its long side are no numbers)
                if thin > 0.0 && norm(at) <= reach {
                    (length, height, count) = (length + 0.5 * (a + b), height + thin, count + 1.0);
                }
            }
        }
        (count > 0.0).then(|| (length / count, height / count))
    }

    /// Whether any of a grid's points where it stops short of the face's sides, along I and along J, is within reach
    /// (within): then the window goes on past it
    #[allow(clippy::too_many_arguments)]
    fn short_of(
        &self,
        f: usize,
        i: &IBig,
        j: &IBig,
        m: &IBig,
        [di, dj]: [i64; 2],
        grid: &Grid,
        within: f64,
    ) -> [bool; 2] {
        let (rows, width) = (grid.rows(), grid.width());
        let near = |x: usize, y: usize| -> bool {
            let p = grid.places[x * width + y];
            let triangle_out = self.sides[f] == 3 && (grid.di.0 + x as i64 + grid.dj.0 + y as i64) as f64 > grid.rem;
            norm(p) <= within && !triangle_out
        };
        let (di, dj) = (whole(di), whole(dj));
        [
            i > &di && (0..width).any(|y| near(0, y)) || &(i + &di) < m && (0..width).any(|y| near(rows - 1, y)),
            j > &dj && (0..rows).any(|x| near(x, 0)) || &(j + &dj) < m && (0..rows).any(|x| near(x, width - 1)),
        ]
    }

    /// How long the longest of a grid's steps is along the lines where it stops short of the face's sides, and from them
    /// to the lines before
    fn last_step(i: &IBig, j: &IBig, m: &IBig, [di, dj]: [i64; 2], grid: &Grid) -> f64 {
        let (rows, width) = (grid.rows(), grid.width());
        let (di, dj) = (whole(di), whole(dj));
        let stops = [
            (i > &di).then_some((0, 1, true)),
            (&(i + &di) < m).then_some((rows - 1, rows - 2, true)),
            (j > &dj).then_some((0, 1, false)),
            (&(j + &dj) < m).then_some((width - 1, width - 2, false)),
        ];
        let mut longest = 0.0f64;
        for (last, before, row) in stops.into_iter().flatten() {
            let place =
                |line: usize, along: usize| grid.places[if row { line * width + along } else { along * width + line }];
            let step = |a: V3, b: V3| norm([0, 1, 2].map(|k| a[k] - b[k]));
            for along in 0..if row { width } else { rows } {
                longest = longest.max(step(place(last, along), place(before, along)));
                if along > 0 {
                    longest = longest.max(step(place(last, along), place(last, along - 1)));
                }
            }
        }
        longest
    }

    /// The surface's normal at a key: its face's, or on an edge or a corner, the mean of its faces' (each as the
    /// chart's normals() take it); where those cancel (the mesh folds back on itself there), its first face's
    fn key_normals(&self, chart: &Chart, keys: &[&Key], m: &IBig) -> Result<Vec<V3>, Stop> {
        let (mut rows, mut faces, mut us, mut vs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (r, key) in keys.iter().enumerate() {
            for (f, i, j) in self.params(key, m) {
                rows.push(r);
                faces.push(f as i64);
                us.push(quotient(&i, m));
                vs.push(quotient(&j, m));
            }
        }
        let normals = chart.normals(&faces, &us, &vs)?;
        let mut sums = vec![[0.0; 3]; keys.len()];
        let mut counts = vec![0usize; keys.len()];
        let mut first: Vec<Option<V3>> = vec![None; keys.len()];
        for (&r, n) in rows.iter().zip(&normals) {
            for x in 0..3 {
                sums[r][x] += n[x];
            }
            counts[r] += 1;
            first[r].get_or_insert(*n);
        }
        Ok((0..keys.len())
            .map(|r| {
                let length = norm(sums[r]);
                if length > NORMALS_CANCEL * counts[r] as f64 {
                    [sums[r][0] / length, sums[r][1] / length, sums[r][2] / length]
                } else {
                    first[r].unwrap_or([0.0; 3])
                }
            })
            .collect())
    }

    /// How steeply the surface falls away from each key's tangent plane: the tangent of the most any of its faces is
    /// tilted from its normal (the mean of theirs), at most 5; 0 inside a face
    fn slopes(&self, chart: &Chart, points: &[Point], m: &IBig) -> Result<Vec<f64>, Stop> {
        let mut out = vec![0.0; points.len()];
        let (mut rows, mut faces, mut us, mut vs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (r, point) in points.iter().enumerate() {
            let Point::Shared(key) = point else { continue };
            if matches!(key, Key::Face(..)) {
                continue;
            }
            for (f, i, j) in self.params(key, m) {
                rows.push(r);
                faces.push(f as i64);
                us.push(quotient(&i, m));
                vs.push(quotient(&j, m));
            }
        }
        if rows.is_empty() {
            return Ok(out);
        }
        let normals = chart.normals(&faces, &us, &vs)?;
        let mut sums = vec![[0.0; 3]; points.len()];
        let mut counts = vec![0usize; points.len()];
        let mut first: Vec<Option<V3>> = vec![None; points.len()];
        for (&r, n) in rows.iter().zip(&normals) {
            for x in 0..3 {
                sums[r][x] += n[x];
            }
            counts[r] += 1;
            first[r].get_or_insert(*n);
        }
        let mean: Vec<V3> = (0..points.len())
            .map(|r| {
                let length = norm(sums[r]);
                if length > NORMALS_CANCEL * counts[r] as f64 {
                    [sums[r][0] / length, sums[r][1] / length, sums[r][2] / length]
                } else {
                    first[r].unwrap_or([0.0; 3])
                }
            })
            .collect();
        for (&r, n) in rows.iter().zip(&normals) {
            let c = dot(*n, mean[r]);
            let tilt = (1.0 - c * c).max(0.0).sqrt() / c.max(0.2);
            out[r] = out[r].max(tilt);
        }
        Ok(out)
    }

    /// The radius in the level's own units (radius times `step`, the mean one from center to its neighbors, or as far as
    /// [`Mesh::past_corner`] has it if that's less) and the reach a point has to be within to be a neighbor of one
    /// inside it
    pub(crate) fn reach(
        &self,
        chart: &Chart,
        m: &IBig,
        center: &Key,
        radius: f64,
        step: f64,
    ) -> Result<(f64, f64), Stop> {
        let r_in = (radius * step).min(self.past_corner(chart, m, center, radius, step)?);
        Ok((r_in, r_in + 2.0 * self.sigma_most))
    }

    /// By a corner of many faces: how far from center (a `step` from its neighbors), in the level's own units, every
    /// point is over `radius` of its own cells off; anywhere else no end. On a subdivision's surface steps grow toward
    /// such a corner ([`Mesh::corner_power`]), so cells as big as center's are far more than what's wanted: right on a
    /// corner of 32 quads 14 of them were 75 cells each way, 72 times the usual points, on six levels at once.
    pub(crate) fn past_corner(
        &self,
        chart: &Chart,
        m: &IBig,
        center: &Key,
        radius: f64,
        step: f64,
    ) -> Result<f64, Stop> {
        let mut least = f64::INFINITY;
        if !self.subdivided {
            return Ok(least);
        }
        let across = crate::numbers::int_float(m);
        for (f, i, j) in self.params(center, m) {
            for k in 0..self.sides[f] {
                let Some(power) = self.corner_power(f, k).filter(|&power| power < MANY_FACES) else { continue };
                let (ci, cj) = Self::corner_point(self.sides[f], k, m);
                let (Some(di), Some(dj)) = (small(&(ci - &i)), small(&(cj - &j))) else { continue };
                // (the way to the corner in cells, as off_corner() has it: a triangle's J runs along its first side's
                // far end)
                let off = match (self.sides[f], k) {
                    (3, 0) => (di + dj).abs(),
                    (3, 1) => di.abs(),
                    (3, _) => dj.abs(),
                    _ => di.abs().max(dj.abs()),
                } as f64;
                // The x-th step off the corner is x^power of a unit long, x of them x^whole / whole of one: a point
                // (whole PAST radius) steps off, (PAST radius)^whole whole^power of a unit, is PAST radius of its own
                // steps from the corner. (Past the faces round the corner, on the coarsest levels, steps go otherwise.)
                let whole = 1.0 + power;
                if off > radius || off + whole * PAST * radius > across {
                    continue;
                }
                let (way, unit) = if off < 1.0 {
                    (0.0, step * whole)
                } else {
                    let way = norm(Self::grid_offsets(chart, f, &i, &j, m, &[di as f64], &[dj as f64])?[0]);
                    (way, way * whole / off.powf(whole))
                };
                least = least.min(way + unit * (PAST * radius).powf(whole) * whole.powf(power));
            }
        }
        Ok(least)
    }

    /// A level's cells at its point center (M cells across a face): the mean distance to its neighbors, in the level's
    /// own units, which [`Mesh::near`] counts its radius in
    pub fn cell_at(&self, chart: &Chart, m: &IBig, center: &Key) -> Result<f64, Stop> {
        Ok(self.steps_at(chart, m, center)?.0)
    }

    /// The mean distance from a level's point center to its neighbors, in the level's own units, and the least
    fn steps_at(&self, chart: &Chart, m: &IBig, center: &Key) -> Result<(f64, f64), Stop> {
        let lengths: Vec<f64> = self.steps_from(chart, m, center)?.into_iter().map(norm).collect();
        let total: f64 = lengths.iter().sum();
        Ok((total / lengths.len().max(1) as f64, lengths.into_iter().fold(f64::INFINITY, f64::min)))
    }

    /// The steps from a level's point center to its neighbors, in the level's own units
    fn steps_from(&self, chart: &Chart, m: &IBig, center: &Key) -> Result<Vec<V3>, Stop> {
        let step = |f: usize, (i0, j0): &(IBig, IBig), (i1, j1): &(IBig, IBig)| {
            let (si, sj) = (small(&(i1 - i0)).unwrap_or(0) as f64, small(&(j1 - j0)).unwrap_or(0) as f64);
            Ok(Self::grid_offsets(chart, f, i0, j0, m, &[si], &[sj])?[0])
        };
        self.neighbors(center, m).iter().map(|(_key, f, from, to)| step(*f, from, to)).collect()
    }

    /// The mean distance from a level's point to its neighbors, in the level's own units, and how narrow the cells round
    /// it are: the shortest step, or less where two lean together (a slanted face's next row is nearer than a step)
    pub(crate) fn widths_at(&self, chart: &Chart, m: &IBig, at: &Key) -> Result<(f64, f64), Stop> {
        let steps = self.steps_from(chart, m, at)?;
        let lengths: Vec<f64> = steps.iter().copied().map(norm).collect();
        let mut narrow = lengths.iter().copied().fold(f64::INFINITY, f64::min);
        for (n, (a, la)) in steps.iter().zip(&lengths).enumerate() {
            for (b, lb) in steps.iter().zip(&lengths).skip(n + 1).filter(|(b, _)| dot(*a, **b) > 0.0) {
                narrow = narrow.min(norm(cross(*a, *b)) / la.max(*lb));
            }
        }
        Ok((lengths.iter().sum::<f64>() / lengths.len().max(1) as f64, narrow))
    }

    /// How sharply the surface folds at a level's point of face f, up or down: half the angle between the face and the
    /// one there that's turned the most from it, as its tangent (1 at a right angle, less at a sharper one); None where
    /// it goes on without a fold
    pub(crate) fn fold_at(&self, chart: &Chart, m: &IBig, at: &Key, f: usize) -> Result<Option<f64>, Stop> {
        let (mut faces, mut us, mut vs) = (Vec::new(), Vec::new(), Vec::new());
        for (g, i, j) in self.params(at, m) {
            faces.push(g as i64);
            us.push(quotient(&i, m));
            vs.push(quotient(&j, m));
        }
        let normals = chart.normals(&faces, &us, &vs)?;
        let Some(own) = faces.iter().position(|&g| g == f as i64) else { return Ok(None) };
        let least = normals.iter().map(|n| dot(normals[own], *n)).fold(1.0, f64::min).max(-1.0);
        Ok((least < 1.0 - FOLD_LEAST).then(|| ((1.0 + least) / (1.0 - least)).sqrt()))
    }

    /// A level's points (M cells across a face) near its point center out to radius cells (the mean distance from
    /// center to its neighbors) and a ring more, found face by face from center's, with the edges between them and
    /// their ranks: in each face reached, the grid of its points within reach, from a point of it already placed, then
    /// the faces across the sides its points within reach are on, from those points.
    pub fn near(&self, chart: &Chart, m: &IBig, center: &Key, radius: f64) -> Result<Near, Stop> {
        self.near_from(chart, m, center, radius, None, &mut |_| Ok(None))
    }

    /// How far a walk's points go from its center where it goes on from a point `at` (the level's own units): out to
    /// radius of the smaller cells of the two; or as far as the walk where only faces passed over ([`InPart`]) keep it
    /// from there. And the cells there, the mean step to at's neighbors and the least
    pub(crate) fn goes(
        &self,
        chart: &Chart,
        m: &IBig,
        at: &Key,
        radius: f64,
        walked: &Walked,
        in_part: Option<&InPart>,
    ) -> Result<([f64; 2], f64), Stop> {
        let (mean, least) = self.steps_at(chart, m, at)?;
        if in_part.is_some_and(|faces| self.params(at, m).iter().any(|&(f, ..)| self.part_of(f) == faces.of)) {
            return Ok(([mean, least], walked.reach));
        }
        Ok(([mean, least], walked.reach.min(self.reach(chart, m, at, radius, mean)?.0)))
    }

    /// The longest step ([`Mesh::longest`]) of the faces round face f's corners, its own too
    fn longest_round(&self, f: usize) -> f64 {
        self.corners[f].iter().flat_map(|&corner| self.faces_at(corner)).map(|g| self.longest(g)).fold(0.0, f64::max)
    }

    /// A level's longest step on face f (the level's own units), or the mesh's where f has no longest: by a corner of
    /// many faces
    pub(crate) fn longest(&self, f: usize) -> f64 {
        let grows = |k: usize| self.corner_power(f, k).is_some_and(|power| power < -1e-9);
        if self.subdivided && (0..self.sides[f]).any(grows) { self.sigma_most } else { self.sigma_hi[f] }
    }

    /// How long a cell's longest side is at most on face f of a level of m cells across it (the level's own units): off
    /// its corners, and anywhere, by a corner of many faces as much longer as steps have grown a cell off it
    /// ([`Mesh::growth`])
    pub(crate) fn longest_cell(&self, f: usize, m: &IBig) -> [f64; 2] {
        let most = |k: usize| match self.corner_powers(f, k) {
            Some([power, _]) if self.subdivided && power < -1e-9 => {
                (-power * (log_int(m) + TOLD_FROM.ln())).max(0.0).exp() / (1.0 + power)
            }
            _ => 1.0,
        };
        let grown = (0..self.sides[f]).map(most).fold(1.0, f64::max);
        // (a triangle's long side goes across its parameters)
        let across = if self.sides[f] == 3 { SQRT_2 } else { 1.0 };
        [1.0, grown].map(|grown| across * self.sigma_hi[f] * grown)
    }

    /// [`Mesh::near`], its walk gone on with where it doesn't come to from face to face: each time it's done, `more` says
    /// the next point to go on from, or that there's none. There it goes out to radius of the smaller cells of the two.
    /// (A monkey's eye's are a third as big as its head's: out to the head's radius it had up to 20 times the pieces.)
    /// It takes in no more round the points within the radius than their faces' steps ask for ([`Mesh::longest_round`]):
    /// by the mesh's longest, 8 units where the eye's cells are 0.6, it was 2,400 points for the 160 wanted, and on a
    /// finely cut patch in a big face 6.6 million for 613.
    /// Some faces only in part ([`InPart`]), or each as far as the walk goes.
    #[allow(clippy::too_many_arguments)]
    pub fn near_from(
        &self,
        chart: &Chart,
        m: &IBig,
        center: &Key,
        radius: f64,
        in_part: Option<&InPart>,
        more: &mut dyn FnMut(&Walked) -> Result<Option<Start>, Stop>,
    ) -> Result<Near, Stop> {
        if chart.len() != self.len() {
            return bad(format!("a chart of {} faces for a mesh of {}", chart.len(), self.len()));
        }
        if *m <= IBig::ZERO {
            return bad("a level of no cells");
        }
        let (mean, least) = self.steps_at(chart, m, center)?;
        let (r_in, r_out) = self.reach(chart, m, center, radius, mean)?;
        let ring = r_out - r_in;
        // (on long thin cells the radius, in mean steps, is many of the short ones; not where cells only get smaller
        // away from center, by a corner of many faces: there it would be many times the usual points)
        let most_steps = |mean: f64, least: f64| {
            let long = (mean / least).clamp(LEAST_STEPS, MOST_STEPS);
            (radius.ceil() * long).ceil() as i64 + 16
        };
        let cap = most_steps(mean, least);
        let inv_m = quotient(&IBig::ONE, m);
        let mut points: Vec<Point> = Vec::new();
        let mut places: Vec<V3> = Vec::new();
        let mut normals: Vec<V3> = Vec::new();
        // The shared points by key; a point inside a face is found by its face's grid (grid_of)
        let mut index: Map<Key, usize> = Map::default();
        let mut grids: Vec<FaceRows> = Vec::new();
        let mut grid_of: Vec<Option<usize>> = vec![None; self.len()];
        // The faces to walk, in turn, and where each is entered: at the nearest to center of the points it shares with
        // those walked so far. (It was at the first met, often one at the edge of what's within reach, and a grid's
        // steps ran out on the way back.)
        let mut queue: VecDeque<usize> = VecDeque::new();
        let mut entered: Vec<Option<Entry>> = vec![None; self.len()];
        let passed_over = |f: usize| in_part.is_some_and(|faces| faces.out[f]);
        for (f, i, j) in self.params(center, m).into_iter().filter(|&(f, ..)| !passed_over(f)) {
            queue.push_back(f);
            entered[f] = Some(Entry { point: (i, j), place: [0.0; 3], part: (r_in, cap) });
        }
        let mut parts = in_part.iter().flat_map(|faces| &faces.parts);
        // Whether each point is one of the level's, not only a neighbor of one
        let mut wanted: Vec<bool> = Vec::new();
        let mut done = vec![false; self.len()];
        let most_points = MOST_POINTS.max(5 * self.len());
        let mut short = false;
        while points.len() < most_points {
            let Some(f) = queue.pop_front() else {
                let walked = Walked { done: &done, grids: &grids, grid_of: &grid_of, reach: r_in };
                let Some(Start { face, point, place }) = more(&walked)? else {
                    let Some((reach, Start { face, point, place })) = parts.next() else { break };
                    let (mean, least) = self.steps_at(chart, m, &self.key(*face, &point.0, &point.1, m))?;
                    let far = (reach / mean).min(FINER * in_part.map_or(radius, |faces| faces.cells));
                    let cap = (far * (mean / least).clamp(LEAST_STEPS, MOST_STEPS)).ceil() as i64 + 16;
                    queue.push_back(*face);
                    entered[*face] = Some(Entry { point: point.clone(), place: *place, part: (*reach, cap) });
                    done[*face] = false;
                    continue;
                };
                let at = self.key(face, &point.0, &point.1, m);
                let ([mean, least], goes) = self.goes(chart, m, &at, radius, &walked, in_part)?;
                queue.push_back(face);
                entered[face] = Some(Entry { point, place, part: (goes, most_steps(mean, least)) });
                // (it may be another fold of a face walked)
                done[face] = false;
                continue;
            };
            if done[f] {
                continue;
            }
            done[f] = true;
            let Some(Entry { point: (ir, jr), place: reference, part }) = entered[f].take() else { continue };
            let (r_in, cap) = part;
            // (a face taken in part: round the eye, not round the walk's center, and with no ring but the neighbors of
            // what's there: by a corner of many faces its longest step may be a million of those by the eye)
            let from_eye = in_part.filter(|faces| faces.out[f]);
            // (each face to its own two longest steps past the radius, and its sides as far as the faces round it, or on
            // a coarse level the way round a bend or a rim, may need to be come to)
            let [ring, sides] = match from_eye {
                Some(_) => [0.0; 2],
                None => {
                    let bend = if m.bit_len() <= COARSE_BITS { BEND_ROOM * r_in } else { 0.0 };
                    [self.longest(f), self.longest_round(f).max(bend / 2.0)].map(|step| ring.min(2.0 * step))
                }
            };
            let (radius, round) = from_eye.map_or((radius, [0.0; 3]), |faces| (faces.cells, faces.eye));
            let [r_own, r_out] = [r_in + ring, r_in + sides];
            let reference = [0, 1, 2].map(|x| reference[x] - round[x]);
            let k = self.sides[f];
            let mut grid = self.face_grid(chart, f, &ir, &jr, m, reference, r_out, cap, 1.0)?;
            if !grid.held && grid.steps.iter().any(|&steps| steps >= cap) {
                let most = |mean: f64, thin: f64, wanted: bool| {
                    let long = (mean / thin).clamp(LEAST_STEPS, MOST_STEPS);
                    // (where the surface bends the way to a point within reach is longer than it's far. Not on cells
                    // so long or fine that they have no more steps than these: they'd have twice the points)
                    let held = mean > MOST_STEPS * thin || r_in > mean * FINER * radius;
                    let bend = if wanted && !held && !chart.flat() { 2.0 } else { 1.0 };
                    ((r_in / mean).min(FINER * radius) * long * bend).ceil() as i64 + 16
                };
                grid = self.further(chart, f, &ir, &jr, m, reference, [r_in, r_out], grid, most)?;
            }
            let (rows_n, width) = (grid.rows(), grid.width());
            let (di0, dj0) = (grid.di.0, grid.dj.0);
            let origin = (&ir + whole(di0), &jr + whole(dj0));
            let first_i = origin.0 == IBig::ZERO;
            let first_j = origin.1 == IBig::ZERO;
            let last_i = &(&ir + whole(grid.di.1)) == m;
            let last_j = &(&jr + whole(grid.dj.1)) == m;
            let mut keep = vec![true; rows_n * width];
            let mut inner = vec![true; rows_n * width];
            for x in 0..rows_n {
                for y in 0..width {
                    let q = x * width + y;
                    if x == 0 && first_i || y == 0 && first_j {
                        inner[q] = false;
                    }
                    if k == 4 {
                        if x == rows_n - 1 && last_i || y == width - 1 && last_j {
                            inner[q] = false;
                        }
                    } else {
                        let sum = (di0 + x as i64 + dj0 + y as i64) as f64;
                        keep[q] &= sum <= grid.rem;
                        inner[q] &= sum < grid.rem;
                    }
                    keep[q] &= norm(grid.places[q]) <= if inner[q] { r_own } else { r_out };
                }
            }
            let within: Vec<bool> = grid.places.iter().map(|&p| norm(p) <= r_in).collect();
            if passed_over(f) {
                for q in (0..rows_n * width).filter(|&q| keep[q] && within[q]).collect::<Vec<_>>() {
                    for &(sx, sy) in steps(k) {
                        let (x, y) = ((q / width) as i64 + sx, (q % width) as i64 + sy);
                        let there = (0..rows_n as i64).contains(&x) && (0..width as i64).contains(&y);
                        let sum = (di0 + x + dj0 + y) as f64;
                        if there && (k == 4 || sum <= grid.rem) {
                            keep[x as usize * width + y as usize] = true;
                        }
                    }
                }
                grid.places.iter_mut().for_each(|p| *p = [0, 1, 2].map(|x| p[x] + round[x]));
            }
            let mut rows = vec![-1i64; rows_n * width];
            // (a face's points are told from its first grid's first)
            let before = grid_of[f];
            let (origin, shift) = match before.map(|at| &grids[at].origin) {
                None => (origin, (0, 0)),
                Some(first) => {
                    let shift = (small(&(&origin.0 - &first.0)), small(&(&origin.1 - &first.1)));
                    let (Some(x), Some(y)) = shift else { continue };
                    for q in 0..rows_n * width {
                        if !keep[q] {
                            continue;
                        }
                        let (i, j) = (x + (q / width) as i64, y + (q % width) as i64);
                        if let Some((row, _)) = before.and_then(|at| FaceRows::row(&grids, at, i, j)) {
                            (rows[q], keep[q]) = (row as i64, false);
                        }
                    }
                    (first.clone(), (x, y))
                }
            };
            // No more of them than there's room for, the nearest
            let off = |q: usize| norm(grid.places[q]);
            let mut new: Vec<usize> = (0..rows_n * width).filter(|&q| keep[q]).collect();
            let room = most_points - points.len();
            let full = new.len() > room;
            if full {
                let (_, &mut first, further) = new.select_nth_unstable_by(room, |&a, &b| off(a).total_cmp(&off(b)));
                keep[first] = false;
                further.iter().for_each(|&q| keep[q] = false);
            }
            // Inside the face: its own points, all at once
            let inside: Vec<usize> = (0..rows_n * width).filter(|&q| keep[q] && inner[q]).collect();
            let (u0, v0) = (quotient(&ir, m), quotient(&jr, m));
            let faces = vec![f as i64; inside.len()];
            let us: Vec<f64> = inside.iter().map(|&q| u0 + (di0 + (q / width) as i64) as f64 * inv_m).collect();
            let vs: Vec<f64> = inside.iter().map(|&q| v0 + (dj0 + (q % width) as i64) as f64 * inv_m).collect();
            let frames = Self::jacobians(chart, &faces, &us, &vs)?;
            for (&q, (ju, jv)) in inside.iter().zip(frames) {
                let n = cross(ju, jv);
                let length = norm(n).max(1e-300);
                rows[q] = points.len() as i64;
                points.push(Point::Inside(f, shift.0 + (q / width) as i64, shift.1 + (q % width) as i64));
                places.push(grid.places[q]);
                wanted.push(within[q]);
                normals.push([n[0] / length, n[1] / length, n[2] / length]);
            }
            // On its sides: the points shared with the faces round it, and on to those faces
            let shared: Vec<usize> = (0..rows_n * width).filter(|&q| keep[q] && !inner[q]).collect();
            let mut fresh: Vec<(usize, Key)> = Vec::new();
            for &q in &shared {
                let (i, j) = (shift.0 + (q / width) as i64, shift.1 + (q % width) as i64);
                let (i, j) = (&origin.0 + whole(i), &origin.1 + whole(j));
                let key = self.key(f, &i, &j, m);
                let row = match index.get(&key) {
                    Some(&row) => row,
                    None => {
                        let row = points.len();
                        index.insert(key.clone(), row);
                        points.push(Point::Shared(key.clone()));
                        places.push(grid.places[q]);
                        wanted.push(within[q]);
                        normals.push([0.0; 3]);
                        fresh.push((row, key.clone()));
                        row
                    }
                };
                rows[q] = row as i64;
                if passed_over(f) {
                    wanted[row] |= within[q];
                    continue;
                }
                for s in self.sides_on(f, &i, &j, m) {
                    let place = grid.places[q];
                    let nearer = |then: &Entry| norm(place) < norm(then.place);
                    if let Some(g) = self.across(f, s)
                        && !done[g]
                        && !passed_over(g)
                        && entered[g].as_ref().is_none_or(nearer)
                        && let Some(point) = self.param_in(&key, m, g)
                        && entered[g].replace(Entry { point, place, part }).is_none()
                    {
                        queue.push_back(g);
                    }
                }
            }
            if !fresh.is_empty() {
                let found = self.key_normals(chart, &fresh.iter().map(|(_, key)| key).collect::<Vec<_>>(), m)?;
                for ((row, _), n) in fresh.iter().zip(found) {
                    normals[*row] = n;
                }
            }
            grid_of[f] = Some(grids.len());
            grids.push(FaceRows { face: f, origin, shift, before, rows, count: rows_n, width, inner, sides: k });
            short |= full || grid.short.is_some();
            // (some hundred fewer than there's room for, where some were on the sides of faces before)
            if full {
                break;
            }
        }
        short |= points.len() >= most_points;
        // A key's row: a shared one's by key, one inside a face by its face's grid
        let row_of = |index: &Map<Key, usize>, key: &Key| -> Option<usize> {
            if let Key::Face(f, i, j) = key
                && let Some(at) = grid_of[*f]
                && let first = &grids[at].origin
                && let (Some(x), Some(y)) = (small(&(i - &first.0)), small(&(j - &first.1)))
                && let Some((row, true)) = FaceRows::row(&grids, at, x, y)
            {
                return Some(row);
            }
            index.get(key).copied()
        };
        // On a side of a face passed over, or taken as far as from the eye: what the points there have for neighbors on
        // it too, for a post's size and lean are told by all of them
        if in_part.is_some() {
            let first = points.len();
            let mut new: Vec<Key> = Vec::new();
            for row in (0..first).filter(|&row| wanted[row]) {
                let Point::Shared(key) = &points[row] else { continue };
                for (nb, f, (i0, j0), (i1, j1)) in self.neighbors(key, m) {
                    if row_of(&index, &nb).is_some() || first + new.len() >= most_points {
                        continue;
                    }
                    let (Some(si), Some(sj)) = (small(&(i1 - &i0)), small(&(j1 - &j0))) else { continue };
                    let step = Self::grid_offsets(chart, f, &i0, &j0, m, &[si as f64], &[sj as f64])?[0];
                    index.insert(nb.clone(), first + new.len());
                    places.push([0, 1, 2].map(|x| places[row][x] + step[x]));
                    new.push(nb);
                }
            }
            wanted.resize(first + new.len(), false);
            normals.extend(self.key_normals(chart, &new.iter().collect::<Vec<_>>(), m)?);
            points.extend(new.into_iter().map(Point::Shared));
        }
        let count = points.len();
        let center_row =
            row_of(&index, center).ok_or_else(|| Stop::Bad("the center isn't among the points found".into()))?;
        let mut inner = wanted;
        let slopes = self.slopes(chart, &points, m)?;
        // Neighbors: inside a face from its grid, along its steps; a shared point's by key
        let shared: Vec<(usize, Vec<Key>)> = points
            .iter()
            .enumerate()
            .filter_map(|(row, point)| match point {
                Point::Shared(key) => Some((row, self.neighbors(key, m).into_iter().map(|(nb, ..)| nb).collect())),
                Point::Inside(..) => None,
            })
            .collect();
        let width = grids
            .iter()
            .map(|g| steps(g.sides).len())
            .chain(shared.iter().map(|(_, nbs)| nbs.len()))
            .chain([4])
            .max()
            .unwrap_or(4);
        let mut neighbors = vec![-1i64; count * width];
        for grid in &grids {
            let last = grid_of[grid.face].filter(|&at| grids[at].before.is_some());
            for x in 0..grid.count {
                for y in 0..grid.width {
                    let q = x * grid.width + y;
                    if grid.rows[q] < 0 || !grid.inner[q] {
                        continue;
                    }
                    for (slot, &(sx, sy)) in steps(grid.sides).iter().enumerate() {
                        let (tx, ty) = (x as i64 + sx, y as i64 + sy);
                        let there = if let Some(at) = last {
                            // (of a face walked more than once, one grid's points go on in another)
                            let (x, y) = (grid.shift.0 + tx, grid.shift.1 + ty);
                            FaceRows::row(&grids, at, x, y).map_or(-1, |(row, _)| row as i64)
                        } else if tx < 0 || ty < 0 || tx >= grid.count as i64 || ty >= grid.width as i64 {
                            -1
                        } else {
                            grid.rows[tx as usize * grid.width + ty as usize]
                        };
                        neighbors[grid.rows[q] as usize * width + slot] = there;
                    }
                }
            }
        }
        for (row, nbs) in &shared {
            for (slot, nb) in nbs.iter().enumerate() {
                neighbors[row * width + slot] = row_of(&index, nb).map_or(-1, |r| r as i64);
            }
        }
        // Where points were left out, one next to them is no more than a neighbor: its post would be laid out by those
        // on its other side alone
        if short {
            let sides = shared.iter().map(|(row, nbs)| (*row, nbs.len()));
            let own = points.iter().enumerate().filter_map(|(row, point)| match point {
                Point::Inside(f, ..) => Some((row, steps(self.sides[*f]).len())),
                Point::Shared(_) => None,
            });
            for (row, count) in sides.chain(own).filter(|&(row, _)| row != center_row) {
                inner[row] &= neighbors[row * width..row * width + count].iter().all(|&nb| nb >= 0);
            }
        }
        // Each point's rank among the keys in order, and the edges between inner points, each once, the smaller key
        // first, slot by slot
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|&a, &b| key_order(&points[a], &points[b]));
        let mut rank = vec![0usize; count];
        for (r, &row) in order.iter().enumerate() {
            rank[row] = r;
        }
        let inner_rows: Vec<usize> = (0..count).filter(|&r| inner[r]).collect();
        let mut edges = Vec::new();
        for slot in 0..width {
            for &i in &inner_rows {
                let j = neighbors[i * width + slot];
                if j >= 0 && (j as usize) > i && inner[j as usize] {
                    let j = j as usize;
                    edges.push(if rank[i] > rank[j] { [j as i64, i as i64] } else { [i as i64, j as i64] });
                }
            }
        }
        let mut origins = vec![None; self.len()];
        for grid in grids {
            origins[grid.face] = Some(grid.origin);
        }
        Ok(Near { points, origins, places, normals, slopes, inner, neighbors, width, edges, center_row, short })
    }
}

/// A coarse level's whole lattice (kept while it's at most GLOBAL_POINTS points): every face's grid of points, each key
/// once in the order the faces first have it (face by face, I then J), its place (the mesh's units), normal (its faces'
/// normals summed, as key_normal() has it where they cancel), slope, neighbors (rows, -1 for none: inside a face along
/// its steps, a shared point's as [`Mesh::neighbors`] lists them) and rank among the keys in order. Unlike a walk from
/// a point ([`Mesh::near`]), it has every island of a mesh (Suzanne's eyes) and every point however far round the
/// surface it is.
#[derive(Debug, Clone)]
pub struct Whole {
    keys: Vec<Key>,
    index: Map<Key, usize>,
    places: Vec<V3>,
    normals: Vec<V3>,
    slopes: Vec<f64>,
    neighbors: Vec<i64>,
    width: usize,
    rank: Vec<usize>,
}

impl Mesh {
    /// The whole lattice of a level of m cells across ([`Whole`])
    pub fn whole(&self, chart: &Chart, m: &IBig) -> Result<Whole, Stop> {
        let size = small(m)
            .filter(|&s| s > 0 && s <= 1 << 20)
            .ok_or_else(|| Stop::Bad("a whole level too fine to keep".into()))?;
        let mf = size as f64;
        let mut keys: Vec<Key> = Vec::new();
        let mut index: Map<Key, usize> = Map::default();
        let (mut faces, mut us, mut vs, mut first) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut rows_of: Vec<Vec<i64>> = Vec::with_capacity(self.len());
        // Each face's grid (I, J) to its rows, and every occurrence's row (for the normals' sums)
        let mut occurrences: Vec<usize> = Vec::new();
        for f in 0..self.len() {
            let triangle = self.sides[f] == 3;
            let mut rows = vec![-1i64; ((size + 1) * (size + 1)) as usize];
            for i in 0..=size {
                for j in 0..=size {
                    if triangle && i + j > size {
                        continue;
                    }
                    let key = self.key(f, &whole(i), &whole(j), m);
                    let row = match index.get(&key) {
                        Some(&row) => row,
                        None => {
                            let row = keys.len();
                            index.insert(key.clone(), row);
                            keys.push(key);
                            first.push(faces.len());
                            row
                        }
                    };
                    rows[(i * (size + 1) + j) as usize] = row as i64;
                    faces.push(f as i64);
                    us.push(i as f64 / mf);
                    vs.push(j as f64 / mf);
                    occurrences.push(row);
                }
            }
            rows_of.push(rows);
        }
        let count = keys.len();
        let points = chart.points(
            &first.iter().map(|&o| faces[o]).collect::<Vec<_>>(),
            &first.iter().map(|&o| us[o]).collect::<Vec<_>>(),
            &first.iter().map(|&o| vs[o]).collect::<Vec<_>>(),
        )?;
        let mut total = vec![[0.0; 3]; count];
        let mut counts = vec![0usize; count];
        for (o, (ju, jv)) in Self::jacobians(chart, &faces, &us, &vs)?.into_iter().enumerate() {
            let n = cross(ju, jv);
            let length = norm(n).max(1e-300);
            let r = occurrences[o];
            for x in 0..3 {
                total[r][x] += n[x] / length;
            }
            counts[r] += 1;
        }
        let mut normals: Vec<V3> = total
            .iter()
            .map(|t| {
                let l = norm(*t).max(1e-300);
                [t[0] / l, t[1] / l, t[2] / l]
            })
            .collect();
        // (Not "<=": a NaN sum cancels too)
        #[allow(clippy::neg_cmp_op_on_partial_ord)]
        let cancelled: Vec<usize> =
            (0..count).filter(|&r| !(norm(total[r]) > NORMALS_CANCEL * counts[r] as f64)).collect();
        if !cancelled.is_empty() {
            let found = self.key_normals(chart, &cancelled.iter().map(|&r| &keys[r]).collect::<Vec<_>>(), m)?;
            for (&r, n) in cancelled.iter().zip(found) {
                normals[r] = n;
            }
        }
        let as_points: Vec<Point> = keys.iter().map(|key| Point::Shared(key.clone())).collect();
        let slopes = self.slopes(chart, &as_points, m)?;
        // Neighbors: a point inside a face along its face's steps, the rest by key
        let around: Vec<(usize, Vec<Key>)> = keys
            .iter()
            .enumerate()
            .filter(|(_, key)| !matches!(key, Key::Face(..)))
            .map(|(row, key)| (row, self.neighbors(key, m).into_iter().map(|(nb, ..)| nb).collect()))
            .collect();
        let inside_sides: Vec<usize> = keys
            .iter()
            .filter_map(|key| if let Key::Face(f, ..) = key { Some(self.sides[*f]) } else { None })
            .collect();
        let width = around
            .iter()
            .map(|(_, nbs)| nbs.len())
            .chain(inside_sides.iter().map(|&k| steps(k).len()))
            .max()
            .unwrap_or(4);
        let mut neighbors = vec![-1i64; count * width];
        for (row, nbs) in &around {
            for (slot, nb) in nbs.iter().enumerate() {
                neighbors[row * width + slot] = index.get(nb).map_or(-1, |&r| r as i64);
            }
        }
        for (row, key) in keys.iter().enumerate() {
            let Key::Face(f, i, j) = key else { continue };
            let (Some(i), Some(j)) = (small(i), small(j)) else { continue };
            for (slot, &(di, dj)) in steps(self.sides[*f]).iter().enumerate() {
                let (ti, tj) = (i + di, j + dj);
                if ti < 0 || tj < 0 || ti > size || tj > size {
                    continue;
                }
                neighbors[row * width + slot] = rows_of[*f][(ti * (size + 1) + tj) as usize];
            }
        }
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|&a, &b| keys[a].cmp(&keys[b]));
        let mut rank = vec![0usize; count];
        for (r, &row) in order.iter().enumerate() {
            rank[row] = r;
        }
        Ok(Whole { keys, index, places: points, normals, slopes, neighbors, width, rank })
    }
}

impl Whole {
    /// Its points within radius cells of center and a ring more, as [`Mesh::near`] gives a level's: every point within
    /// reach in a straight line, in the whole lattice's order, places in the level's own units from center
    pub fn near(&self, mesh: &Mesh, chart: &Chart, m: &IBig, center: &Key, radius: f64) -> Result<Near, Stop> {
        let (r_in, r_out) = mesh.reach(chart, m, center, radius, mesh.cell_at(chart, m, center)?)?;
        let c = *self.index.get(center).ok_or_else(|| Stop::Bad("the center isn't a point of the level".into()))?;
        let mf = crate::numbers::int_float(m);
        let from = self.places[c];
        let all: Vec<V3> =
            self.places.iter().map(|p| [(p[0] - from[0]) * mf, (p[1] - from[1]) * mf, (p[2] - from[2]) * mf]).collect();
        let rows: Vec<usize> = (0..all.len()).filter(|&r| norm(all[r]) <= r_out).collect();
        let mut new = vec![-1i64; all.len()];
        for (n, &r) in rows.iter().enumerate() {
            new[r] = n as i64;
        }
        let width = self.width;
        let mut neighbors = vec![-1i64; rows.len() * width];
        for (n, &r) in rows.iter().enumerate() {
            for slot in 0..width {
                let nb = self.neighbors[r * width + slot];
                neighbors[n * width + slot] = if nb >= 0 { new[nb as usize] } else { -1 };
            }
        }
        let places: Vec<V3> = rows.iter().map(|&r| all[r]).collect();
        let inner: Vec<bool> = places.iter().map(|&p| norm(p) <= r_in).collect();
        let rank: Vec<usize> = rows.iter().map(|&r| self.rank[r]).collect();
        let inner_rows: Vec<usize> = (0..rows.len()).filter(|&r| inner[r]).collect();
        let mut edges = Vec::new();
        for slot in 0..width {
            for &i in &inner_rows {
                let j = neighbors[i * width + slot];
                if j >= 0 && (j as usize) > i && inner[j as usize] {
                    let j = j as usize;
                    edges.push(if rank[i] > rank[j] { [j as i64, i as i64] } else { [i as i64, j as i64] });
                }
            }
        }
        Ok(Near {
            points: rows.iter().map(|&r| Point::Shared(self.keys[r].clone())).collect(),
            origins: vec![None; mesh.len()],
            places,
            normals: rows.iter().map(|&r| self.normals[r]).collect(),
            slopes: rows.iter().map(|&r| self.slopes[r]).collect(),
            inner,
            neighbors,
            width,
            edges,
            center_row: new[c].max(0) as usize,
            short: false,
        })
    }
}
