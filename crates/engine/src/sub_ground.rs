//! A substitution map's (Penrose's, Darb-i Imam's) floor levels where they need no build: the rule's own tiling under
//! the drone, level by level (what [`crate::ground`] is for a cells map's lattice).
//!
//! A cells map's level is one cell's pattern on a lattice; a rule's isn't, but its levels are each other's: a level's
//! tiles are the descendants of a coarser level's, and what a tile becomes `j` levels down is the same for every tile
//! of its kind and mirroring, turned as the tile is (a supertile: [`descendants`]). Its bars, made once in the
//! descendants' own units ([`super_bars`]), placed at each tile of the level j coarser near the drone, turned as that
//! tile is, are the level: as many of them as cover the sight, however fast the drone goes, with nothing built.
//!
//! The tiles near the drone are a [`Rung`] a level: the level's tiles cut round the foot from the level above's
//! ([`cut_rung`]: the kept levels' own cut, [`crate::levels::cut_levels`]), each face's root moved among them so their
//! places from it are small, and placed: its map place and the face's frame there (a level unit's two sides on the
//! map). A host keeps a rung while it covers what's drawn of it and cuts it again from the one above when it doesn't:
//! a dive cuts each level once, where a build of it was every level's whole window again and again. A level whose
//! tiles are bigger than the sight is its bars near the foot instead, cut to a box round it ([`near`]).

use crate::below::Below;
use crate::chart::{Chart, V3};
use crate::ground::{Cutter, Near};
use crate::keep;
use crate::kept::{Kept, places};
use crate::level::{BadTiles, Tiles, children};
use crate::levels::{self, Here, cut_levels};
use crate::motif::LevelBars;
use crate::rule::Rule;
use crate::smooth::Stop;
use dashu::integer::{IBig, UBig};
use crate::numbers::{Element, Q5};
use dashu::rational::{RBig, Relaxed};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A tile's descendants `j` levels down: the tiles of the level j finer that the rule makes of one tile of `kind`,
/// turned `rot` and mirrored or not, whose place is 0. Their places are that level's ring points from the tile's
/// place times LAMBDA^j (as whole numbers: [`Tiles::coef`], face 0); in [`children`]'s order, each once.
pub fn descendants(rule: &Rule, kind: usize, rot: u8, mirror: bool, j: u32) -> Result<Tiles, BadTiles> {
    let mut tiles = Tiles { face: vec![0], kind: vec![kind as i8], rot: vec![rot as i8], mirror: vec![mirror], coef: vec![0; 4] };
    tiles.validate(rule)?;
    for _ in 0..j {
        tiles = children(rule, &tiles)?;
    }
    Ok(tiles)
}

/// A supertile's bars: polygons in a row (each corner in the descendants' level units, from the parent's place times
/// LAMBDA^j), how many corners each has and each one's color code, and how far its corners reach from its middle (the
/// parent's own middle times LAMBDA^j: the descendants' places are about it)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SuperBars {
    pub corners: Vec<[f64; 2]>,
    pub sizes: Vec<usize>,
    pub codes: Vec<i8>,
    pub middle: [f64; 2],
    pub radius: f64,
}

/// The bars of tiles (whole-number places from 0, as [`descendants`] gives them) as a level's build lays them: each
/// tile's motif (`motif`: a kind and mirroring's bars, [`crate::motif::Motif::level`]) turned by its turn and
/// mirroring's matrix and moved to its place, in the tiles' level units. `middle` is where the radius is measured
/// from (the parent's middle times LAMBDA^j).
pub fn super_bars(rule: &Rule, motif: &[LevelBars], tiles: &Tiles, middle: [f64; 2]) -> SuperBars {
    let rel = places(rule, &tiles.coef);
    let mut out = SuperBars { middle, ..SuperBars::default() };
    for t in 0..tiles.len() {
        let (kind, mirror) = (tiles.kind[t] as i64, tiles.mirror[t]);
        let Some(bars) = motif.iter().find(|bars| bars.kind == kind && bars.mirror == mirror) else { continue };
        let turn = rule.orient[tiles.rot[t] as usize][mirror as usize];
        for (p, &count) in bars.counts.iter().enumerate() {
            let size = count.max(0) as usize;
            if size < 3 {
                continue;
            }
            for k in 0..size {
                let at = 2 * (p * bars.width + k);
                let c = [bars.polygons[at], bars.polygons[at + 1]];
                // (as a build turns a corner: bars.rs's polygon at a time)
                let corner = [turn[0][0] * c[0] + turn[0][1] * c[1] + rel[t][0], turn[1][0] * c[0] + turn[1][1] * c[1] + rel[t][1]];
                out.radius = out.radius.max((corner[0] - middle[0]).hypot(corner[1] - middle[1]));
                out.corners.push(corner);
            }
            out.sizes.push(size);
            out.codes.push(bars.codes[p]);
        }
    }
    out
}

/// A tile's middle (its kind's, turned as the tile is) from its place, in its level's units
pub fn tile_middle(rule: &Rule, kind: usize, rot: u8, mirror: bool) -> [f64; 2] {
    let turn = rule.orient[rot as usize][mirror as usize];
    let m = rule.middles[kind];
    [turn[0][0] * m[0] + turn[0][1] * m[1], turn[1][0] * m[0] + turn[1][1] * m[1]]
}

/// A rung's faces get a root among their tiles once a tile's whole-number place from the root is this big: the
/// places a host draws them from stay small (a kept level's roots move only at [`crate::kept::COEF_LIMIT`])
pub const ROOT_NEAR: i64 = 1 << 10;

/// A face of a rung: its root's map place (the rung's world's map units), the face's frame there (map units a level
/// unit along the face's ideal x and y: the chart's derivatives at the root times the face's skew to its
/// parameters), on a map whose tiles are cut to their faces the face's sides from the root (level units: inside
/// where `a . p <= c` for each), and the rows of the rung's tiles on it
#[derive(Debug, Clone)]
pub struct RungFace {
    pub face: i64,
    pub place: V3,
    /// The face's model: where it's taken (`about`: level units from the root), the surface there (`base`: map units
    /// from `place`), its tangents there (`frame`) and its second order (`curve`: xx, xy, yy, map units a level unit
    /// squared): the point (x, y) out is place + base + frame d + (xx dx^2 + 2 xy dx dy + yy dy^2) / 2, d = (x, y) -
    /// about. A flat chart's face is bilinear, and its model taken at the root its whole surface (`exact`): a quad not
    /// a parallelogram, a torus's, strays from its frame across its tiles, and its coarse levels were built for it. A
    /// smooth chart's is the surface only near where it's taken: taken again near the foot as the floor needs it
    /// (fitted()).
    pub about: [f64; 2],
    pub base: V3,
    pub frame: [V3; 2],
    pub curve: [V3; 3],
    /// How far the surface strays from the frame a level unit out, over that unit's square (map units: the chart's
    /// second derivatives where the model was taken, the most of the three, times the level's unit in the face's
    /// parameters)
    pub bend: f64,
    /// How far its curve is from the surface's own where it's anchored (map units a level unit squared, the most of
    /// the three): a fit's curve is the best over its whole reach, not the surface's at its middle, and a model off
    /// that way is off by half this times the distance squared near where it's anchored
    pub drift: f64,
    pub exact: bool,
    /// The model's last fit: how far round where it was taken it was measured, and the most it strayed there
    pub fit: Option<Fit>,
    pub sides: Option<Vec<([f64; 2], f64)>>,
    pub rows: Vec<usize>,
}

/// A face model's fit (fitted()): where it was taken (level units from the root), how far round that it was measured
/// (level units), and the most the surface strayed from it there (map units of the rung's world)
#[derive(Debug, Clone, Copy)]
pub struct Fit {
    pub about: [f64; 2],
    pub reach: f64,
    pub stray: f64,
}

/// A face's level unit in its parameters (`small`) under which its model stays its root's (held to the point below
/// where the drone is over it: pin()): the chart's points a
/// level apart there are too few of a float's digits apart to measure a stray by, and so small a part of a smooth
/// surface bends less than a float's last digit across a level's radius
pub const FIT_LEAST: f64 = 1e-6;
/// How much further than asked a face's model is fitted: the foot may move the difference before it's fitted again
const FIT_SLACK: f64 = 1.5;
/// How many points round the ring a fit measures the surface at
const FIT_RING: usize = 12;

impl RungFace {
    /// The surface at (x, y) from the root (level units) as the face's model has it, from its root's place (map units)
    pub fn surface_at(&self, at: [f64; 2]) -> V3 {
        let [ex, ey] = self.frame;
        let [xx, xy, yy] = self.curve;
        let (x, y) = (at[0] - self.about[0], at[1] - self.about[1]);
        std::array::from_fn(|k| self.base[k] + ex[k] * x + ey[k] * y + 0.5 * (xx[k] * x * x + 2.0 * xy[k] * x * y + yy[k] * y * y))
    }

    /// The surface's tangents at (x, y) from the root: map units a level unit along x and along y
    pub fn tangents_at(&self, at: [f64; 2]) -> [V3; 2] {
        let [ex, ey] = self.frame;
        let [xx, xy, yy] = self.curve;
        let (x, y) = (at[0] - self.about[0], at[1] - self.about[1]);
        [std::array::from_fn(|k| ex[k] + xx[k] * x + xy[k] * y), std::array::from_fn(|k| ey[k] + xy[k] * x + yy[k] * y)]
    }

    /// The point of the face nearest p (level units from the root), on a map whose tiles are cut to their faces: p
    /// itself if it's on it (a convex face: its sides' lines in turn, a few times round)
    pub fn on_face(&self, p: [f64; 2]) -> [f64; 2] {
        let Some(sides) = self.sides.as_ref() else { return p };
        let mut at = p;
        for _ in 0..4 {
            let mut moved = false;
            for &(a, c) in sides {
                let over = a[0] * at[0] + a[1] * at[1] - c;
                let n = a[0] * a[0] + a[1] * a[1];
                if over > 0.0 && n > 0.0 {
                    at = [at[0] - over * a[0] / n, at[1] - over * a[1] / n];
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        at
    }

    /// How far from p along the unit `way` the face goes, at most `most` (level units; `most` where it isn't cut to its
    /// face)
    fn on_face_along(&self, p: [f64; 2], way: [f64; 2], most: f64) -> f64 {
        let Some(sides) = self.sides.as_ref() else { return most };
        sides
            .iter()
            .filter(|(a, _)| a[0] * way[0] + a[1] * way[1] > 0.0)
            .map(|&(a, c)| ((c - (a[0] * p[0] + a[1] * p[1])) / (a[0] * way[0] + a[1] * way[1])).max(0.0))
            .fold(most, f64::min)
    }

    /// Whether the face bends at all as drawn (a curve that isn't all zeros)
    pub fn curved(&self) -> bool {
        self.curve.iter().flatten().any(|c| *c != 0.0)
    }
}

/// A level's tiles near the foot, placed (see the module's notes): the level as cut (its world, middle and window:
/// what it covers) and each of its faces
#[derive(Debug, Clone)]
pub struct Rung {
    pub level: Kept,
    pub faces: Vec<RungFace>,
}

/// Level d's tiles within `window` (map units, today's) of `foot`, cut from its parent level (today's world's: the
/// kept levels' [`crate::levels::Levels::level`], or a rung of the level above made today's; level 0 from the faces),
/// and made a rung
pub fn cut_rung(map: &levels::Map, here: &Here, below: &Below, parent: Option<Arc<Kept>>, d: i64, window: f64, foot: V3) -> Result<Rung, Stop> {
    let parents = match parent {
        Some(parent) if parent.d == d - 1 => BTreeMap::from([(d - 1, parent)]),
        None if d == 0 => BTreeMap::new(),
        other => return Err(Stop::Bad(format!("level {d} cut from level {:?}", other.map(|p| p.d)))),
    };
    let mut cut = cut_levels(map, here, below, &parents, &[(d, window)], foot, window)?;
    let level = cut.remove(&d).ok_or_else(|| Stop::Bad(format!("level {d} wasn't cut")))?;
    rung_of(map, here, Arc::unwrap_or_clone(level))
}

/// Level d's rung cut from `parent` (level d - 1, today's) as cut_rung() cuts it, and every child of the parent's tiles
/// handed back with each one's map place (NaN where its face's sides drop it), so a cut from the same tiles again
/// places none of them ([`cut_rung_placed`]). Climbing near the top, level 1 was cut again every loop from the same
/// 270 tiles of level 0, all ~28,000 of their children placed to keep ~300: 17 to 33 ms of the headset's main thread
/// a cut (the user's smooth Darb torus, 15 December 2026).
pub fn cut_rung_keeping(map: &levels::Map, here: &Here, parent: &Kept, window: f64, foot: V3) -> Result<(Rung, Kept, Vec<V3>), Stop> {
    let world = keep::World::of(here.world, map.chart, here.levels)?;
    let whole = parent.below(map.rule, &here.within(), foot).map_err(|error| Stop::Bad(error.0))?;
    let mut level = whole.clone();
    let places = level
        .keep_near_placing(map.rule, map.chart, map.faces, &world, &BTreeMap::new(), window, foot, None)?
        .ok_or_else(|| Stop::Bad(format!("level {} placed deep", level.d)))?;
    within_parent(parent, &mut level, foot);
    Ok((rung_of(map, here, level)?, whole, places))
}

/// [`cut_rung_keeping`]'s cut made again from the children it handed back (`whole`, today's: rebased if they were
/// placed in another world) and their places (moved into today's map with them): the same tiles kept, none placed
pub fn cut_rung_placed(map: &levels::Map, here: &Here, parent: &Kept, whole: Kept, places: &[V3], window: f64, foot: V3) -> Result<Rung, Stop> {
    let world = keep::World::of(here.world, map.chart, here.levels)?;
    let mut level = whole;
    // (first the tiles keep_near() would keep by its own test, the same sums: the rest of what it does, its tiles
    // checked, its faces' sides worked out and sorted, is then a few hundred tiles' work, not ~29,000's)
    let frames = &map.faces.frames;
    let tiles = Arc::clone(&level.tiles);
    let near: Vec<usize> = (0..tiles.face.len())
        .filter(|&t| {
            let p = places[t];
            let off = ((p[0] - foot[0]) * (p[0] - foot[0]) + (p[1] - foot[1]) * (p[1] - foot[1]) + (p[2] - foot[2]) * (p[2] - foot[2])).sqrt();
            let reach = map.rule.radii[tiles.kind[t] as usize] * level.scale * frames.sigma_hi[tiles.face[t] as usize];
            off - reach <= window
        })
        .collect();
    let given: Vec<V3> = if near.is_empty() {
        places.to_vec()
    } else {
        level.take(&near).map_err(|error| Stop::Bad(error.0))?;
        near.iter().map(|&t| places[t]).collect()
    };
    level.keep_near_placing(map.rule, map.chart, map.faces, &world, &BTreeMap::new(), window, foot, Some(&given))?;
    within_parent(parent, &mut level, foot);
    rung_of(map, here, level)
}

/// A level cut from its parent covers no further round the foot than the parent does (cut_levels()'s)
fn within_parent(parent: &Kept, level: &mut Kept, foot: V3) {
    let held = parent.window - levels::apart(parent.center, foot);
    if held.is_finite() {
        level.window = crate::settle::py_min(level.window, held);
    }
}

/// A level (today's world's) made a rung: each face's root moved among its tiles ([`ROOT_NEAR`]), placed, and the
/// face's frame and sides there
pub fn rung_of(map: &levels::Map, here: &Here, mut level: Kept) -> Result<Rung, Stop> {
    let rule = map.rule;
    level.reroot(rule, ROOT_NEAR);
    let world = keep::World::of(here.world, map.chart, here.levels)?;
    level.face_params(rule, map.chart, map.faces, &world)?;
    let frames = &map.faces.frames;
    let sides = if frames.clip { Some(level.face_sides(rule, map.faces)?) } else { None };
    let mut faces: Vec<RungFace> = Vec::new();
    for (t, &f) in level.tiles.face.iter().enumerate() {
        if let Some(face) = faces.iter_mut().find(|face| face.face == f) {
            face.rows.push(t);
            continue;
        }
        let (place, u, v) = level.roots.get(&f).and_then(|root| root.placed).ok_or_else(|| Stop::Bad(format!("face {f}'s root unplaced")))?;
        let found = map.chart.derivatives(&[f], &[u], &[v])?;
        let (ex, ey) = (frames.ev_x[f as usize], frames.ev_y[f as usize]);
        let exact = map.chart.flat();
        let (frame, bend, curve) = face_model(&found, ex, ey, level.scale, rule.shrink_float(level.d, 0));
        let sides = sides.as_ref().map(|(normals, offsets)| {
            let mut lines: Vec<([f64; 2], f64)> = Vec::new();
            for s in 0..4 {
                let line = ([normals[8 * t + 2 * s], normals[8 * t + 2 * s + 1]], offsets[4 * t + s]);
                // (a triangle's last side is there twice)
                if !lines.contains(&line) {
                    lines.push(line);
                }
            }
            lines
        });
        faces.push(RungFace { face: f, place, about: [0.0; 2], base: [0.0; 3], frame, curve, bend, drift: 0.0, exact, fit: None, sides, rows: vec![t] });
    }
    Ok(Rung { level, faces })
}

/// A face's frame, bend and curve at a point of it (the chart's derivatives there: d/du, d/dv, d2/du2, d2/du dv,
/// d2/dv2; the face's skew ex, ey; the level's map units a level unit, `scale`, and its level unit in the face's
/// parameters, `small`). An ideal step (x, y) is (x - y ex / ey, y / ey) of the face's parameters times `small` (bars.rs's
/// Job::map), and a parameter `scale / small` map units: the frame the first derivatives so, the curve the second
/// (a flat chart's face is bilinear, the curve its whole bend; a smooth chart's, its bend near the point).
pub fn face_model(found: &[Vec<f64>], ex: f64, ey: f64, scale: f64, small: f64) -> ([V3; 2], f64, [V3; 3]) {
    let (ju, jv): (V3, V3) = (std::array::from_fn(|k| found[0][k]), std::array::from_fn(|k| found[1][k]));
    let frame = [ju.map(|a| scale * a), std::array::from_fn(|k| scale * (jv[k] / ey - ju[k] * ex / ey))];
    // (a level unit is `small` of the face's parameters, times its skew's longest side; a second derivative's stray
    // over a step of h is half its size times h squared, the three of them at most twice that)
    let skew = (1.0f64 + (ex / ey).abs()).max(1.0 / ey.abs());
    let second = (2..5).map(|which| (0..3).map(|k| found[which][k] * found[which][k]).sum::<f64>().sqrt()).fold(0.0, f64::max);
    let bend = scale * small * second * skew * skew;
    let h: [V3; 3] = std::array::from_fn(|which| std::array::from_fn(|k| scale * small * found[2 + which][k]));
    let curve = [
        h[0],
        std::array::from_fn(|k| (h[1][k] - h[0][k] * ex) / ey),
        std::array::from_fn(|k| (h[0][k] * ex * ex - 2.0 * h[1][k] * ex + h[2][k]) / (ey * ey)),
    ];
    (frame, bend, curve)
}

/// Where a map point (the rung's world's map units) is on a face of it, from its root, in level units: the frame's
/// least squares (what's off the face's plane there dropped)
pub fn from_root(face: &RungFace, point: V3) -> [f64; 2] {
    let dot = |p: V3, q: V3| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let r = [point[0] - face.place[0], point[1] - face.place[1], point[2] - face.place[2]];
    // (the least squares in the tangents there, from the root's; on a curved face again from where that lands, a few
    // times: Newton's steps onto the surface as its curve has it)
    let mut at = face.about;
    for _ in 0..if face.curved() { 6 } else { 1 } {
        let [ex, ey] = face.tangents_at(at);
        let on = face.surface_at(at);
        let off = [r[0] - on[0], r[1] - on[1], r[2] - on[2]];
        let (a11, a12, a22, b1, b2) = (dot(ex, ex), dot(ex, ey), dot(ey, ey), dot(ex, off), dot(ey, off));
        let det = (a11 * a22 - a12 * a12).max(1e-300);
        let step = [(a22 * b1 - a12 * b2) / det, (a11 * b2 - a12 * b1) / det];
        at = [at[0] + step[0], at[1] + step[1]];
        if !(at[0].is_finite() && at[1].is_finite()) || step[0].abs().max(step[1].abs()) < 1e-12 * (1.0 + at[0].abs().max(at[1].abs())) {
            break;
        }
    }
    at
}

/// How far a face's model strays from the surface within `reach` level units of `at` (level units from its root):
/// map units of the rung's world, the most of a ring of the surface's points round the face's point nearest `at` (on
/// the face itself), its model taken again there first unless its last fit reaches that far round it (FIT_SLACK
/// further, so the foot moves on some before it's taken again). A flat chart's face is its model (0); a face whose
/// level unit is under FIT_LEAST of its parameters, or whose tiles aren't cut to it, keeps its root's, its bend out to
/// `reach` the stray. Taken where
/// the floor is drawn, a smooth chart's curve is the surface there: the smooth Darb torus's coarse levels, built for
/// their faces' bend (the model at the root, flat), are drawn as supertiles (half the levels a slow dive built).
///
/// And at the foot itself no further off the surface than `foot` (map units of the rung's world: a share of the
/// drone's height, the nearest a bar is seen from): past that, the model is anchored again at the foot, the
/// surface's point and tangents there (anchor()). The stray out to `reach` is a share of the distance there; under
/// the drone it's the height that counts. A fit kept while the foot moved on within its reach (a coarse level's
/// reach a face across) was off where the drone was by more than its height: a coarse level drawn over every finer
/// one (the smooth Darb torus's slow dive, the view one bar's color for a second, 40 to 47% of the picture when it
/// went), or under the map's own surface and not seen at all (13 December 2026: its model 1.1 to 2.2 map units off
/// at the foot, the drone 4 to 5 over it, the stray it reported nothing: measured at a reach a face across, scaled by
/// the foot's distance over that).
///
/// The face the drone is over is then held to the point below itself (`below`: map units of the rung's world; None
/// on every other face): pin().
#[allow(clippy::too_many_arguments)]
pub fn fitted(map: &levels::Map, level: &Kept, face: &mut RungFace, at: [f64; 2], reach: f64, foot: f64, below: Option<V3>) -> Result<f64, Stop> {
    if face.exact {
        return Ok(0.0);
    }
    let small = map.rule.shrink_float(level.d, 0);
    let stray = match level.roots.get(&face.face).and_then(|root| root.placed) {
        Some((_, ur, vr)) => {
            let frames = &map.faces.frames;
            let skew = (frames.ev_x[face.face as usize], frames.ev_y[face.face as usize]);
            fit_face(map.chart, skew, (ur, vr), level.scale, small, face, at, reach, foot)?
        }
        None => face.bend * reach * reach,
    };
    if let Some(point) = below {
        pin(face, at, point, foot);
    }
    Ok(stray)
}

/// A face's model held to the point below the drone (`point`: map units of the rung's world, on this face; `at` its
/// place on the face as the model has it, level units from the root): where the model is off it by more than `foot`,
/// taken again about `at`, its tangents and curve its own there and its point the point below's (true if it was moved).
/// Measured, not estimated: the point below is the surface under the drone, what the finer levels are drawn by. A
/// chart's derivatives are some eight digits short of the surface's, and a model taken at a root was off where the
/// drone was by that share of how far the root is: a coarse level deep in a dive has its root some hundred thousand of
/// the drone's heights off, so it was off by thousandths of the height under the drone, past the step the levels are
/// pushed apart by, and more each loop as the drone came down. It was drawn over every finer level, its color over
/// the view for a second, gone as the level's drawing changed (the smooth Darb torus's slow dive, the slab of 12 and
/// 13 December 2026: a level 8's model 0.02% of the height off at the foot growing to 1.4% over 40 frames).
pub fn pin(face: &mut RungFace, at: [f64; 2], point: V3, foot: f64) -> bool {
    let want: V3 = std::array::from_fn(|k| point[k] - face.place[k]);
    let model = face.surface_at(at);
    let off = (0..3).map(|k| (model[k] - want[k]).powi(2)).sum::<f64>().sqrt();
    if off.is_nan() || off <= foot {
        return false;
    }
    face.frame = face.tangents_at(at);
    face.about = at;
    face.base = want;
    true
}

/// Where the point below is in level d, on the face it's on, from the level's root there (level units): exactly, as
/// the giant levels' answer has it (rule_giants::inside_bar(): the point's (u, v), exact, as its face's ideal point,
/// times the level's size, less the root's), not as the face's model has it (from_root()). A model is off the surface
/// by an amount fixed in the map, and from_root() puts the point aside by that much: pinned there (pin()), a model
/// agreed with itself under the drone and laid the level's bars that much aside, more of the view each loop, and a
/// near cut held to the point below (sub_patches.rs's place()) was held along the surface's normal only (the smooth
/// Darb torus's slow dive, 13 December 2026: a coarse level's bar over the view in one dive of three, gone in a frame
/// when the level was cut again; held so, two of eighteen, fainter). `seen`: the point below as its face sees it
/// ([`below_seen`]); `root`: level d's root on that face.
pub fn below_at(rule: &Rule, seen: &keep::Center, root: &keep::Root, d: i64) -> [f64; 2] {
    let (x, y) = keep::exact_xy(rule, &root.tau);
    let grow = rule.q_grow(d);
    [grown_less(&seen.x, &grow, &x), grown_less(&seen.y, &grow, &y) * rule.ring.stretch]
}

/// [`below_at`] for every level near the drone each tick, from one exact anchor: each level's answer worked out exactly
/// at the anchor (the point below as it was seen then, on the face it was on), and the point's move since (one exact
/// difference a tick, as a float) times the level's growth (a float) added: below_at() is linear in the point. Exactly
/// at every level each tick it was 8% of the headset's main thread on the Penrose plane's fast dive (16 December 2026:
/// a hundred products of numbers hundreds of digits long a tick). Off from the exact answer by some 2^-52 of the move in
/// the level's units; anchored again where that's past ANCHOR_REACH (2^-32 of a level unit off at most), as at each of
/// a dive's loops (the point below jumps to its place a level down: the Penrose plane's fast dive loops nearly every
/// tick, and gains nothing).
#[derive(Default)]
pub struct BelowAt {
    /// The anchor: the face it's on and the point below there, exactly
    anchor: Option<(i64, keep::Center)>,
    /// This tick's point below, its move from the anchor exactly, and that move times 2^-bits as floats (x, y)
    now: Option<keep::Center>,
    delta: Option<(Q5, Q5)>,
    moved: [f64; 2],
    /// The anchor's power of two (the first level asked's growth's, its exponent): the moves and growths kept as
    /// floats about it, a deep level's growth past a float's range (phi^1600 at the Penrose plane's 1,600th level,
    /// its moves under it: their product a NaN, 16 December 2026)
    bits: Option<i64>,
    /// Each level's (d, face): its root's tau, the answer at the anchor, its growth times 2^bits as a float; and the
    /// most such growth among them (a move times it past ANCHOR_REACH: anchored again before any is asked)
    levels: std::collections::HashMap<(i64, i64), (Element, [f64; 2], f64)>,
    grow_most: f64,
}

/// How far (a level's units) the point below may move from the anchor before [`BelowAt`] is anchored again
const ANCHOR_REACH: f64 = 1048576.0;
/// update() anchors again at this share of ANCHOR_REACH (its most growth is the cached levels' only: a finer level asked
/// later has the rest)
const ANCHOR_SHARE: f64 = 0.5;

/// x times 2^bits, exactly
fn times_two_to(x: &Q5, bits: i64) -> Q5 {
    let power = UBig::ONE << bits.unsigned_abs() as usize;
    x.scale(&if bits >= 0 { RBig::from(power) } else { RBig::from_parts(IBig::ONE, power) })
}

impl BelowAt {
    /// This tick's point below as the face it's on sees it (None: none): its move from the anchor, or the anchor
    pub fn update(&mut self, face: i64, seen: Option<&keep::Center>) {
        let Some(seen) = seen else {
            (self.anchor, self.now, self.delta) = (None, None, None);
            self.levels.clear();
            return;
        };
        match &self.anchor {
            Some((f, at)) if *f == face => {
                self.delta = Some((seen.x.sub(&at.x), seen.y.sub(&at.y)));
                self.scale_move();
            }
            _ => self.anchor_at(face, seen),
        }
        // (a loop's jump, or a long way in the finest level's units: anchored here, each level worked out once again)
        if !(self.moved[0].abs().max(self.moved[1].abs()) * self.grow_most <= ANCHOR_SHARE * ANCHOR_REACH) {
            self.anchor_at(face, seen);
        }
        self.now = Some(seen.clone());
    }

    /// Anchored at `seen`: every level's answer worked out again as it's asked
    fn anchor_at(&mut self, face: i64, seen: &keep::Center) {
        self.anchor = Some((face, seen.clone()));
        self.levels.clear();
        (self.delta, self.bits, self.moved, self.grow_most) = (None, None, [0.0; 2], 0.0);
    }

    /// The move as floats about the anchor's power of two (none yet: no level asked since the anchor)
    fn scale_move(&mut self) {
        if let (Some((dx, dy)), Some(bits)) = (&self.delta, self.bits) {
            self.moved = [times_two_to(dx, -bits).float(), times_two_to(dy, -bits).float()];
        }
    }

    /// [`below_at`] of this tick's point below for level d's root on `face` (None off the anchor's face)
    pub fn at(&mut self, rule: &Rule, face: i64, root: &keep::Root, d: i64) -> Option<[f64; 2]> {
        if self.anchor.as_ref()?.0 != face {
            return None;
        }
        for again in [false, true] {
            let fresh = self.levels.get(&(d, face)).is_some_and(|(tau, _, _)| *tau == root.tau);
            if !fresh {
                let at = below_at(rule, &self.anchor.as_ref()?.1, root, d);
                let grow = rule.q_grow(d);
                if self.bits.is_none() {
                    // (the growth's power of two, from its logarithm, never its float, which may be infinite; not its
                    // parts' lengths: a level above the root's growth is phi^-k as (L_k - F_k sqrt 5) / 2, its parts
                    // phi^k each: the engine's review of 16 December 2026)
                    self.bits = Some((rule.log_shrink(d, 0) / std::f64::consts::LN_2).round() as i64);
                    self.scale_move();
                }
                let grow = times_two_to(&grow, self.bits.unwrap_or(0)).float();
                self.levels.insert((d, face), (root.tau.clone(), at, grow));
                if at.iter().all(|a| a.is_finite()) && grow.is_finite() {
                    self.grow_most = self.grow_most.max(grow * rule.ring.stretch.max(1.0));
                }
            }
            let (_, at, grow) = self.levels[&(d, face)];
            // (a level so much finer than the point's place that its answer is past a float's range: as below_at()
            // has it, not a NaN of infinities)
            if !(at.iter().all(|a| a.is_finite()) && grow.is_finite()) {
                return self.now.as_ref().map(|now| below_at(rule, now, root, d));
            }
            let off = [self.moved[0] * grow, self.moved[1] * grow * rule.ring.stretch];
            if off[0].abs().max(off[1].abs()) <= ANCHOR_REACH {
                return Some([at[0] + off[0], at[1] + off[1]]);
            }
            // (a level new since the anchor, finer than any before, moved too far in its units: anchored here, and asked
            // again)
            if !again && let Some(now) = self.now.clone() {
                self.anchor_at(face, &now);
            }
        }
        self.now.as_ref().map(|now| below_at(rule, now, root, d))
    }
}

/// `p grow - q` as a float: Q5's mul() and sub() worked in fractions never brought to lowest terms (dashu's Relaxed),
/// brought to them once at the end, so the float is the one they gave (Q5::float() of the same fractions). Each of
/// their steps reduced by a gcd, of numbers hundreds of digits long a deep level down, was most of the point below's
/// place on a face (below_at(), every level near the drone every tick: the Penrose plane's fast dive, 15 December 2026)
fn grown_less(p: &Q5, grow: &Q5, q: &Q5) -> f64 {
    let r = |x: &RBig| Relaxed::from_parts(x.numerator().clone(), x.denominator().clone());
    let (pa, pb, ga, gb) = (r(&p.a), r(&p.b), r(&grow.a), r(&grow.b));
    let five = Relaxed::from_parts(IBig::from(5u8), dashu::integer::UBig::ONE);
    let a = &pa * &ga + &five * &pb * &gb - r(&q.a);
    let b = &pb * &ga + &pa * &gb - r(&q.b);
    // (the float of a + b sqrt 5 from the fractions as they are: sqrt_quotient() is good to 2^-64 of the value however
    // it's written, so it's the float of the lowest terms but where the value is within that of halfway between two
    // floats; bringing them to lowest terms, a gcd of numbers a few thousand bits long each, was most of this)
    let (an, ad) = (a.numerator(), IBig::from(a.denominator().clone()));
    let (bn, bd) = (b.numerator(), IBig::from(b.denominator().clone()));
    crate::numbers::sqrt_quotient(&(an * &bd), &(bn * &ad), 5, &(&ad * &bd), 64)
}

/// The point below as its own face sees it, exactly, for [`below_at`]: its (u, v), the search's lattice point and its
/// offset in the world's level steps (as centers() takes it), as the face's ideal point; None if the face has no frame.
/// Asked of nothing but the face's frame. By centers(), with no window, the world's exact anchor and the points across
/// every side of the face were worked out as well and thrown away: on a smooth chart what they needed was taken as no
/// answer, and the place was had only from the 24th loop of the Penrose monkey's slow dive, every near cut on the face
/// below moving 5,000 to 11,000 of the drone's heights in a frame there; given it, the chart's trees were made down to
/// each new world's depth on the frame's thread, 97 to 126 ms in the headset where a dive first reached 2^36 cells
/// across a face (14 December 2026)
pub fn below_seen(map: &levels::Map, here: &Here, below: &Below) -> Result<Option<keep::Center>, Stop> {
    if below.face >= map.faces.frames.q_ev_y.len() || here.levels < 0 {
        return Err(Stop::Bad(format!("the point below on face {} of a world of {} levels", below.face, here.levels)));
    }
    let two_n = RBig::from(IBig::ONE << here.levels as usize);
    let step = |base: &IBig, d: f64| -> Result<RBig, Stop> {
        let d = crate::numbers::float_rational(d).ok_or_else(|| Stop::Bad(format!("the point below's offset isn't a number: {d}")))?;
        Ok((RBig::from(base.clone()) + d) / &two_n)
    };
    let (u, v) = (step(&below.base.0, below.d[0])?, step(&below.base.1, below.d[1])?);
    Ok(map.faces.ideal_exact(below.face, &u, &v).map(|(x, y)| keep::Center { x, y, extra: 0.0 }))
}

/// fitted()'s fit, given the chart, the face's skew (ex, ey), its root's parameters, the level's map units a level unit
/// and its level unit in the face's parameters
#[allow(clippy::too_many_arguments)]
pub fn fit_face(
    chart: &Chart, (ex, ey): (f64, f64), (ur, vr): (f64, f64), scale: f64, small: f64, face: &mut RungFace, at: [f64; 2], reach: f64, foot: f64,
) -> Result<f64, Stop> {
    // (a level unit too small a part of the face to measure by the chart's points: its root's, held to the point below
    // where the drone is over it, fitted()'s pin())
    if small < FIT_LEAST {
        return Ok(face.bend * reach * reach);
    }
    let apart = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    // (a face whose tiles aren't cut to it: they run on past its sides, a tile out, at a coarse level a face or more,
    // where the next face's surface is at other parameters and no model of its own stands for it; measured there, the
    // smooth monkey's fits strayed by whole faces. Its root's bend, as before; anchored again at the foot where the
    // foot is on the face and the model's own second order out to it is more than the foot may be off by, the whole
    // model the surface's there)
    if face.sides.is_none() {
        let on = face.on_face(at);
        if apart(on, at) == 0.0 && face.bend * apart(at, face.about).powi(2) > foot {
            anchor(chart, (ex, ey), (ur, vr), scale, small, face, at, true)?;
        }
        return Ok(face.bend * reach * reach);
    }
    let at = face.on_face(at);
    // (measured at the fit's own reach, a stray nearer in less: by the distance's square, short of a curve's third
    // order, which strays with its cube; measured so much further out, every coarse level of the smooth monkey was over)
    let within = |fit: &Fit| (apart(at, fit.about) + reach) / fit.reach;
    if let Some(fit) = face.fit
        && within(&fit) <= 1.0
    {
        // (off at the foot by its curve's drift from the surface's where it's anchored, over the distance squared, and
        // by the fit's stray by the same square, twice that to be sure: past what the foot may be, anchored again
        // there, its curve the fit's. A fit's stray alone said nothing of it: a curve best over a face's width was off
        // by the drone's height a few hundred heights from where it was anchored)
        let off = apart(at, face.about);
        if 0.5 * face.drift * off * off + 2.0 * fit.stray * (off / fit.reach).powi(2) > foot {
            anchor(chart, (ex, ey), (ur, vr), scale, small, face, at, false)?;
        }
        return Ok(fit.stray * within(&fit).powi(2));
    }
    let params = |p: [f64; 2]| (ur + small * (p[0] - p[1] * ex / ey), vr + small * p[1] / ey);
    let far = FIT_SLACK * reach;
    // The root, where it's taken, and two rings, at the fit's reach and half of it (each point as far out as the face
    // goes that way)
    let mut points: Vec<[f64; 2]> = vec![[0.0; 2], at];
    for ring in [far, 0.5 * far] {
        for k in 0..FIT_RING {
            let angle = std::f64::consts::TAU * (k as f64 + 0.5 * (ring < far) as u8 as f64) / FIT_RING as f64;
            let way = [angle.cos(), angle.sin()];
            let out = face.on_face_along(at, way, ring);
            points.push([at[0] + out * way[0], at[1] + out * way[1]]);
        }
    }
    let (us, vs): (Vec<f64>, Vec<f64>) = points.iter().map(|&p| params(p)).unzip();
    let surface = chart.points_deep(&vec![face.face; points.len()], &us, &vs)?;
    let found = chart.derivatives(&[face.face], &[us[1]], &[vs[1]])?;
    let (frame, bend, curve) = face_model(&found, ex, ey, scale, small);
    // (a parameter `scale / small` map units: the surface's points from the root's in map units)
    let to_map = scale / small;
    let from_root = |q: V3| -> V3 { std::array::from_fn(|k| to_map * (q[k] - surface[0][k])) };
    let base = from_root(surface[1]);
    // The curve that fits the rings best (least squares, the frame the surface's own there): the second derivatives
    // where it's taken bent the whole reach as the surface bends there, and by a fold or an irregular corner of the
    // smooth monkey that strayed twice what a flat frame did
    let own = curve;
    let curve = best_curve(&points[2..], &surface[2..], at, base, frame, &from_root).unwrap_or(curve);
    (face.about, face.base, face.frame, face.curve, face.bend, face.drift) = (at, base, frame, curve, bend, drift(&curve, &own));
    // (off the surface along its normal: what a bar may stray. A point past the face's sides is the next face's,
    // whose parameters run another way, and the same parameters there slide along the surface from the model's; the
    // pattern slides with them, as a build's does)
    let stray = points[2..]
        .iter()
        .zip(&surface[2..])
        .map(|(&p, &q)| {
            let (model, truth) = (face.surface_at(p), from_root(q));
            let [tx, ty] = face.tangents_at(p);
            let n = [tx[1] * ty[2] - tx[2] * ty[1], tx[2] * ty[0] - tx[0] * ty[2], tx[0] * ty[1] - tx[1] * ty[0]];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            ((0..3).map(|k| (model[k] - truth[k]) * n[k]).sum::<f64>() / length).abs()
        })
        .fold(0.0, f64::max);
    let fit = Fit { about: at, reach: far, stray };
    face.fit = Some(fit);
    Ok(stray * within(&fit).powi(2))
}

/// A face's model anchored at `at` (level units from its root): the surface's point and tangents there, and its
/// second order there too if `curve` (a face whose tiles aren't cut to it: its model is the surface's at one point),
/// else the curve it has (the one a fit found best round where it was fitted). What it's off by at `at` is then the
/// chart's rounding.
#[allow(clippy::too_many_arguments)]
fn anchor(chart: &Chart, (ex, ey): (f64, f64), (ur, vr): (f64, f64), scale: f64, small: f64, face: &mut RungFace, at: [f64; 2], curve: bool) -> Result<(), Stop> {
    let params = |p: [f64; 2]| (ur + small * (p[0] - p[1] * ex / ey), vr + small * p[1] / ey);
    let ((u0, v0), (u1, v1)) = (params([0.0; 2]), params(at));
    let surface = chart.points_deep(&[face.face, face.face], &[u0, u1], &[v0, v1])?;
    let found = chart.derivatives(&[face.face], &[u1], &[v1])?;
    let (frame, bend, second) = face_model(&found, ex, ey, scale, small);
    let to_map = scale / small;
    face.about = at;
    face.base = std::array::from_fn(|k| to_map * (surface[1][k] - surface[0][k]));
    face.frame = frame;
    if curve {
        (face.curve, face.bend) = (second, bend);
    }
    face.drift = drift(&face.curve, &second);
    Ok(())
}

/// How far one curve is from another: the most of their three terms' differences (map units a level unit squared)
fn drift(a: &[V3; 3], b: &[V3; 3]) -> f64 {
    (0..3).map(|i| (0..3).map(|k| (a[i][k] - b[i][k]).powi(2)).sum::<f64>().sqrt()).fold(0.0, f64::max)
}

/// The face's model as the surface is at `at` (level units from the root; its point of the face nearest it): its point,
/// tangents and second order there, a coarse level's bars cut near the foot drawn by it. Near where it's taken it's
/// the surface to its third order, so across a box round the foot a coarse level's face is many times wider than it
/// strays by a share of the distance a bar may; the face's own model, a fit best over a reach a face across, was off
/// at the foot by most of the drone's height. The face as it is where its chart can't say more (a flat chart's, its
/// model exact; a level unit under FIT_LEAST of its parameters; its root not placed). On the face the drone is over,
/// its point there the point below's (`below`: map units of the rung's world), as pin() holds it.
pub fn local(map: &levels::Map, level: &Kept, face: &RungFace, at: [f64; 2], below: Option<V3>) -> Result<RungFace, Stop> {
    let mut local = face.clone();
    if face.exact {
        return Ok(local);
    }
    let small = map.rule.shrink_float(level.d, 0);
    let on = face.on_face(at);
    if small >= FIT_LEAST
        && let Some((_, ur, vr)) = level.roots.get(&face.face).and_then(|root| root.placed)
    {
        let frames = &map.faces.frames;
        let skew = (frames.ev_x[face.face as usize], frames.ev_y[face.face as usize]);
        anchor(map.chart, skew, (ur, vr), level.scale, small, &mut local, on, true)?;
        local.fit = None;
    }
    if let Some(point) = below {
        pin(&mut local, on, point, 0.0);
    }
    Ok(local)
}

/// How far a near cut's model ([`local`]'s, about `at`: level units from the root) strays from the surface out to
/// `reach` round it (level units), along its normal (map units of the rung's world): the surface at two rings, at the
/// reach and half of it, each point as far out as the face goes that way. Where the chart can't say (a level unit
/// under FIT_LEAST of its parameters, its root not placed), the model's bend out there; a flat chart's face, exact,
/// none. (A near cut was judged by the face's shared model, a fit best over the reach of the level a step finer drawn
/// as supertiles from it, its stray scaled only by how far the foot had gone from where it was fitted: a coarse level
/// whose own model was the surface to a hair over its box was ruled too bent, its cut let go and nothing drawn of it
/// for as long as its build took, the drone over its bar: the floor's backdrop another color, 27 to 44% of the
/// picture, in the smooth Darb torus's slow dive, 14 December 2026.)
pub fn local_stray(map: &levels::Map, level: &Kept, model: &RungFace, at: [f64; 2], reach: f64) -> Result<f64, Stop> {
    if model.exact {
        return Ok(0.0);
    }
    let small = map.rule.shrink_float(level.d, 0);
    let Some((_, ur, vr)) = level.roots.get(&model.face).and_then(|root| root.placed).filter(|_| small >= FIT_LEAST) else {
        return Ok(model.bend * reach * reach);
    };
    let frames = &map.faces.frames;
    let (ex, ey) = (frames.ev_x[model.face as usize], frames.ev_y[model.face as usize]);
    let params = |p: [f64; 2]| (ur + small * (p[0] - p[1] * ex / ey), vr + small * p[1] / ey);
    let at = model.on_face(at);
    // (the root first: the surface's points are measured from it, as the model is)
    let mut points: Vec<[f64; 2]> = vec![[0.0; 2]];
    for ring in [reach, 0.5 * reach] {
        for k in 0..FIT_RING {
            let angle = std::f64::consts::TAU * (k as f64 + 0.5 * (ring < reach) as u8 as f64) / FIT_RING as f64;
            let way = [angle.cos(), angle.sin()];
            let out = model.on_face_along(at, way, ring);
            points.push([at[0] + out * way[0], at[1] + out * way[1]]);
        }
    }
    let (us, vs): (Vec<f64>, Vec<f64>) = points.iter().map(|&p| params(p)).unzip();
    let surface = map.chart.points_deep(&vec![model.face; points.len()], &us, &vs)?;
    let to_map = level.scale / small;
    let from_root = |q: V3| -> V3 { std::array::from_fn(|k| to_map * (q[k] - surface[0][k])) };
    Ok(points[1..]
        .iter()
        .zip(&surface[1..])
        .map(|(&p, &q)| {
            let (on, truth) = (model.surface_at(p), from_root(q));
            let [tx, ty] = model.tangents_at(p);
            let n = [tx[1] * ty[2] - tx[2] * ty[1], tx[2] * ty[0] - tx[0] * ty[2], tx[0] * ty[1] - tx[1] * ty[0]];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            ((0..3).map(|k| (on[k] - truth[k]) * n[k]).sum::<f64>() / length).abs()
        })
        .fold(0.0, f64::max))
}

/// The curve (xx, xy, yy) whose model, about `at` with `base` and `frame`, comes nearest the surface's points (`truth`
/// of each of `points`, level units from the root) in least squares; None if the points don't tell the three apart
fn best_curve(points: &[[f64; 2]], truth: &[V3], at: [f64; 2], base: V3, frame: [V3; 2], from_root: &dyn Fn(V3) -> V3) -> Option<[V3; 3]> {
    // (each point's terms of the three, dx^2 / 2, dx dy, dy^2 / 2, against what's left of it past the frame)
    let mut a = [[0.0f64; 3]; 3];
    let mut b = [[0.0f64; 3]; 3];
    for (p, q) in points.iter().zip(truth) {
        let (dx, dy) = (p[0] - at[0], p[1] - at[1]);
        let terms = [0.5 * dx * dx, dx * dy, 0.5 * dy * dy];
        let t = from_root(*q);
        let left: V3 = std::array::from_fn(|k| t[k] - base[k] - frame[0][k] * dx - frame[1][k] * dy);
        for i in 0..3 {
            for j in 0..3 {
                a[i][j] += terms[i] * terms[j];
            }
            for k in 0..3 {
                b[i][k] += terms[i] * left[k];
            }
        }
    }
    // (Cramer's rule, three right sides)
    let det = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let whole = det(a);
    let scale = a.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs()));
    if !(whole.abs() > 1e-9 * scale * scale * scale) {
        return None;
    }
    let mut curve = [[0.0; 3]; 3];
    for k in 0..3 {
        for (c, row) in curve.iter_mut().enumerate() {
            let mut m = a;
            for r in 0..3 {
                m[r][c] = b[r][k];
            }
            row[k] = det(m) / whole;
        }
    }
    curve.iter().flatten().all(|x| x.is_finite()).then_some(curve)
}

/// A face's sides from the foot (level units from its root): each its normal and how far it is along it
fn sides_about(face: &RungFace, foot: [f64; 2]) -> Vec<([f64; 2], f64)> {
    face.sides.iter().flatten().map(|&(a, c)| (a, c - (a[0] * foot[0] + a[1] * foot[1]))).collect()
}

/// Whether any of the box of half side `half` round the foot (level units from the face's root) is on the face: where
/// [`near`] cuts something, a box past the face's sides having nothing of it
pub fn reaches(face: &RungFace, foot: [f64; 2], half: f64) -> bool {
    Cutter::new(half, 0.0, sides_about(face, foot)).is_some()
}

/// A rung's bars on one of its faces near the foot (`foot`: from the face's root, level units), cut to the box of
/// half side `half` round it and to the face's sides, and finer toward the foot from `fine` out (the cells' coarse
/// levels' cut, [`crate::ground::near`]'s): each tile's motif (`outlined` where the drone, `height` over the foot,
/// is within `within` of its middle, as a build's: `cores` further, and everywhere if `within` is under 0; level
/// units), each corner from the foot. None if none of the box is on the face.
#[allow(clippy::too_many_arguments)]
pub fn near(
    rule: &Rule, rung: &Rung, face: &RungFace, outlined: &[LevelBars], cores: Option<&[LevelBars]>, within: f64, height: f64, foot: [f64; 2], half: f64,
    fine: f64,
) -> Option<Near> {
    let mut cutter = Cutter::new(half, fine, sides_about(face, foot))?;
    let tiles = &rung.level.tiles;
    let reach = half * std::f64::consts::SQRT_2;
    for &t in &face.rows {
        let (kind, rot, mirror) = (tiles.kind[t] as usize, tiles.rot[t] as u8, tiles.mirror[t]);
        let rel = rung.level.rel[t];
        let m = tile_middle(rule, kind, rot, mirror);
        let middle = (rel[0] + m[0] - foot[0]).hypot(rel[1] + m[1] - foot[1]);
        if middle - rule.radii[kind] > reach {
            continue;
        }
        let motif = match cores {
            Some(cores) if !(middle.hypot(height) <= within) => cores,
            _ => outlined,
        };
        let Some(bars) = motif.iter().find(|bars| bars.kind == kind as i64 && bars.mirror == mirror) else { continue };
        let turn = rule.orient[rot as usize][mirror as usize];
        for (p, &count) in bars.counts.iter().enumerate() {
            let polygon: Vec<[f64; 2]> = (0..count.max(0) as usize)
                .map(|k| {
                    let at = 2 * (p * bars.width + k);
                    let c = [bars.polygons[at], bars.polygons[at + 1]];
                    [turn[0][0] * c[0] + turn[0][1] * c[1] + rel[0] - foot[0], turn[1][0] * c[0] + turn[1][1] * c[1] + rel[1] - foot[1]]
                })
                .collect();
            cutter.add(polygon, bars.codes[p]);
        }
    }
    Some(cutter.out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::numbers::Element;
    use dashu::integer::IBig;

    /// A level's tiles as a sorted list of (kind, turn, mirroring, place), for comparing two as sets
    fn as_set(tiles: &Tiles) -> Vec<(i8, i8, bool, [i64; 4])> {
        let mut out: Vec<_> = (0..tiles.len())
            .map(|t| (tiles.kind[t], tiles.rot[t], tiles.mirror[t], std::array::from_fn(|k| tiles.coef[4 * t + k])))
            .collect();
        out.sort();
        out
    }

    #[test]
    fn a_faces_model_off_at_the_foot_by_more_than_the_foot_may_be_is_anchored_again_there() {
        // A fit kept while the foot moves on within its reach, its model off at the foot by more than the foot may be
        // (a share of the drone's height): anchored again at the foot, the surface's point and tangents there, the
        // fit's curve kept; within what the foot may be, left as it was. Not cut to its face, anchored at the foot
        // with the surface's own curve there. (The twisted quad, its curve made wrong so its model strays.)
        let positions = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.3, 1.1, 0.6], [-0.2, 0.9, 0.1]];
        let faces = vec![vec![0, 1, 2, 3]];
        let flat = crate::chart::Bilinear::new(&positions, &faces).unwrap();
        let chart = crate::chart::Chart::Flat(&flat);
        let (u0, v0, ex, ey, scale, small) = (0.3, 0.4, 0.3, 0.9, 2.0, 0.01);
        let found = chart.derivatives(&[0], &[u0], &[v0]).unwrap();
        let (frame, bend, _) = face_model(&found, ex, ey, scale, small);
        let far_sides = Some(vec![([1.0, 0.0], 1e3), ([0.0, 1.0], 1e3), ([-1.0, 0.0], 1e3), ([0.0, -1.0], 1e3)]);
        let mut face = RungFace { face: 0, place: [0.0; 3], about: [0.0; 2], base: [0.0; 3], frame, curve: [[0.0; 3]; 3], bend, drift: 0.0, exact: false, fit: None, sides: far_sides, rows: Vec::new() };
        let root = chart.points(&[0], &[u0], &[v0]).unwrap()[0];
        let truth = |x: f64, y: f64| -> V3 {
            let p = chart.points(&[0], &[u0 + small * (x - y * ex / ey)], &[v0 + small * y / ey]).unwrap()[0];
            std::array::from_fn(|k| scale / small * (p[k] - root[k]))
        };
        let apart = |a: V3, b: V3| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        fit_face(&chart, (ex, ey), (u0, v0), scale, small, &mut face, [20.0, 10.0], 8.0, f64::INFINITY).unwrap();
        // (its curve made wrong and its stray so measured: the model off away from where it's anchored)
        let wrong = [[0.0, 0.0, 0.5], [0.0, 0.0, 0.0], [0.0, 0.0, 0.5]];
        face.curve = wrong;
        let fit = Fit { stray: 0.5 * 0.5 * 144.0, ..face.fit.unwrap() };
        face.fit = Some(fit);
        // The foot 2 on, within the fit's reach: off there by some 1 (0.5 x 2^2 / 2), 0.25 at the most allowed: anchored
        let moved = [22.0, 10.0];
        assert!(apart(face.surface_at(moved), truth(22.0, 10.0)) > 0.5);
        fit_face(&chart, (ex, ey), (u0, v0), scale, small, &mut face, moved, 8.0, 0.25).unwrap();
        assert_eq!(face.about, moved);
        assert!(apart(face.surface_at(moved), truth(22.0, 10.0)) < 1e-9);
        assert_eq!(face.curve, wrong, "the fit's curve kept");
        assert_eq!(face.fit.unwrap().about, fit.about, "the fit as it was");
        // A step on, within what the foot may be off by: as it was
        fit_face(&chart, (ex, ey), (u0, v0), scale, small, &mut face, [22.01, 10.0], 8.0, 0.25).unwrap();
        assert_eq!(face.about, moved);
        // Not cut to its face: anchored at the foot with the surface's curve there, the whole model the surface's
        face.sides = None;
        face.curve = wrong;
        let foot = [26.0, 13.0];
        fit_face(&chart, (ex, ey), (u0, v0), scale, small, &mut face, foot, 8.0, 0.25).unwrap();
        assert_eq!(face.about, foot);
        for (x, y) in [(26.0, 13.0), (30.0, 15.0), (22.0, 9.0)] {
            assert!(apart(face.surface_at([x, y]), truth(x, y)) < 1e-9, "({x}, {y})");
        }
    }

    #[test]
    fn the_face_under_the_drone_is_held_to_the_point_below() {
        // A face's model off the point below by more than the foot may be: taken again about the foot's place on it,
        // its point the point below's, its tangents and curve its own there (the whole model moved by what it was off,
        // nothing turned or bent); within what the foot may be, left as it was. (A root's model a float's digits off,
        // far from the drone: here a plain tilted one, off by 0.3 at the foot.)
        let frame = [[2.0, 0.0, 0.1], [0.0, 2.0, -0.2]];
        let curve = [[0.0, 0.0, 0.01], [0.0, 0.0, 0.0], [0.0, 0.0, 0.02]];
        let place = [100.0, 200.0, 300.0];
        let mut face = RungFace { face: 0, place, about: [0.0; 2], base: [0.0; 3], frame, curve, bend: 0.0, drift: 0.0, exact: false, fit: None, sides: None, rows: Vec::new() };
        let at = [40.0, -25.0];
        let was = face.clone();
        let on = face.surface_at(at);
        let below: V3 = std::array::from_fn(|k| place[k] + on[k] + [0.0, 0.0, 0.3][k]);
        let apart = |a: V3, b: V3| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        assert!(!pin(&mut face, at, below, 0.5), "within what the foot may be");
        assert_eq!(face.about, was.about);
        assert!(pin(&mut face, at, below, 0.1));
        assert_eq!(face.about, at);
        let held = face.surface_at(at);
        assert!(apart(std::array::from_fn(|k| place[k] + held[k]), below) < 1e-12);
        assert_eq!(face.tangents_at(at), was.tangents_at(at));
        assert_eq!(face.curve, curve);
        for p in [[0.0, 0.0], [45.0, -20.0], [-10.0, 30.0]] {
            let moved = apart(face.surface_at(p), was.surface_at(p));
            assert!((moved - 0.3).abs() < 1e-9, "{p:?} moved {moved}");
        }
    }

    #[test]
    fn a_face_fitted_where_the_floor_is_has_its_model_there_and_measures_its_stray() {
        // A smooth chart's face fitted far from its root (the twisted quad as one, not taken as exact): its model taken
        // there is the surface there, the stray it measures round it is none (bilinear: no third order), the fit kept
        // while the foot stays within its slack, taken again where it's moved off
        let positions = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.3, 1.1, 0.6], [-0.2, 0.9, 0.1]];
        let faces = vec![vec![0, 1, 2, 3]];
        let flat = crate::chart::Bilinear::new(&positions, &faces).unwrap();
        let chart = crate::chart::Chart::Flat(&flat);
        let (u0, v0, ex, ey, scale, small) = (0.3, 0.4, 0.3, 0.9, 2.0, 0.01);
        let found = chart.derivatives(&[0], &[u0], &[v0]).unwrap();
        let (frame, bend, _) = face_model(&found, ex, ey, scale, small);
        // (taken at the root with no curve, as a smooth face's was; its tiles cut to it, at sides far out)
        let far_sides = Some(vec![([1.0, 0.0], 1e3), ([0.0, 1.0], 1e3), ([-1.0, 0.0], 1e3), ([0.0, -1.0], 1e3)]);
        let mut face = RungFace { face: 0, place: [0.0; 3], about: [0.0; 2], base: [0.0; 3], frame, curve: [[0.0; 3]; 3], bend, drift: 0.0, exact: false, fit: None, sides: far_sides, rows: Vec::new() };
        let root = chart.points(&[0], &[u0], &[v0]).unwrap()[0];
        let truth = |x: f64, y: f64| -> V3 {
            let p = chart.points(&[0], &[u0 + small * (x - y * ex / ey)], &[v0 + small * y / ey]).unwrap()[0];
            std::array::from_fn(|k| scale / small * (p[k] - root[k]))
        };
        let apart = |a: V3, b: V3| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        let stray = fit_face(&chart, (ex, ey), (u0, v0), scale, small, &mut face, [20.0, 10.0], 8.0, f64::INFINITY).unwrap();
        assert!(stray < 1e-9, "a bilinear face strays {stray} from its model");
        assert_eq!(face.about, [20.0, 10.0]);
        for (x, y) in [(20.0, 10.0), (26.0, 13.0), (14.0, 2.0), (30.0, 20.0)] {
            assert!(apart(face.surface_at([x, y]), truth(x, y)) < 1e-9, "({x}, {y})");
            let back = from_root(&face, truth(x, y));
            assert!((back[0] - x).abs() < 1e-7 && (back[1] - y).abs() < 1e-7, "({x}, {y}) found at {back:?}");
        }
        // (kept: the foot 3 on, reach 8, within the fit's 12; taken again 10 on)
        fit_face(&chart, (ex, ey), (u0, v0), scale, small, &mut face, [23.0, 10.0], 8.0, f64::INFINITY).unwrap();
        assert_eq!(face.about, [20.0, 10.0]);
        fit_face(&chart, (ex, ey), (u0, v0), scale, small, &mut face, [30.0, 10.0], 8.0, f64::INFINITY).unwrap();
        assert_eq!(face.about, [30.0, 10.0]);
        // Not cut to its face: its root's bend, its model as it was
        face.sides = None;
        let kept = (face.about, face.curve);
        let stray = fit_face(&chart, (ex, ey), (u0, v0), scale, small, &mut face, [60.0, 10.0], 8.0, f64::INFINITY).unwrap();
        assert_eq!((face.about, face.curve), kept);
        assert!((stray - face.bend * 64.0).abs() < 1e-12);
        // A face cut at its sides: fitted at the point of it nearest the foot, the ring on the face
        face.sides = Some(vec![([1.0, 0.0], 25.0), ([0.0, 1.0], 25.0), ([-1.0, 0.0], 0.0), ([0.0, -1.0], 0.0)]);
        face.fit = None;
        fit_face(&chart, (ex, ey), (u0, v0), scale, small, &mut face, [40.0, 10.0], 8.0, f64::INFINITY).unwrap();
        assert!((face.about[0] - 25.0).abs() < 1e-12 && (face.about[1] - 10.0).abs() < 1e-12, "{:?}", face.about);
    }

    #[test]
    fn a_bilinear_faces_curve_is_its_surface_and_from_root_finds_a_point_back() {
        // A quad out of its plane and not a parallelogram (as a torus's are): its frame and curve at a point of it are
        // the surface there, to rounding, however far out (bilinear: no third order), and a point of it is found back
        let positions = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.3, 1.1, 0.6], [-0.2, 0.9, 0.1]];
        let faces = vec![vec![0, 1, 2, 3]];
        let flat = crate::chart::Bilinear::new(&positions, &faces).unwrap();
        let chart = crate::chart::Chart::Flat(&flat);
        let (u0, v0, ex, ey, scale, small) = (0.3, 0.4, 0.3, 0.9, 2.0, 0.01);
        let found = chart.derivatives(&[0], &[u0], &[v0]).unwrap();
        let (frame, bend, curve) = face_model(&found, ex, ey, scale, small);
        assert!(bend > 0.0);
        let face = RungFace { face: 0, place: [0.0; 3], about: [0.0; 2], base: [0.0; 3], frame, curve, bend, drift: 0.0, exact: true, fit: None, sides: None, rows: Vec::new() };
        let root = chart.points(&[0], &[u0], &[v0]).unwrap()[0];
        for (x, y) in [(0.0, 0.0), (3.0, -2.0), (-20.0, 15.0), (40.0, 30.0), (-35.0, -5.0)] {
            let (u, v) = (u0 + small * (x - y * ex / ey), v0 + small * y / ey);
            let p = chart.points(&[0], &[u], &[v]).unwrap()[0];
            let want: V3 = std::array::from_fn(|k| scale / small * (p[k] - root[k]));
            let got = face.surface_at([x, y]);
            let off = (0..3).map(|k| (got[k] - want[k]).abs()).fold(0.0, f64::max);
            assert!(off <= 1e-9 * (1.0 + want.iter().fold(0.0f64, |m, w| m.max(w.abs()))), "({x}, {y}): {got:?} for {want:?}");
            let back = from_root(&face, want);
            assert!((back[0] - x).abs() < 1e-7 && (back[1] - y).abs() < 1e-7, "({x}, {y}) found at {back:?}");
        }
    }

    #[test]
    fn a_turned_penrose_tiles_descendants_are_its_unturned_ones_turned() {
        // What the supertiles rest on: one mesh a kind and mirroring, turned as each tile is, is that tile's
        // descendants. Penrose's to the tile, every turn, three levels down
        let rule = Rule::penrose();
        let n = rule.n as i64;
        for kind in 0..rule.kinds {
            for mirror in [false, true] {
                let unturned = descendants(&rule, kind, 0, mirror, 3).unwrap();
                for rot in 0..rule.n as u8 {
                    let turned = descendants(&rule, kind, rot, mirror, 3).unwrap();
                    let mut expected = Tiles::default();
                    for t in 0..unturned.len() {
                        let z: Element = std::array::from_fn(|k| IBig::from(unturned.coef[4 * t + k]));
                        let moved = rule.ring.rot(&z, rot as i64);
                        expected.face.push(0);
                        expected.kind.push(unturned.kind[t]);
                        expected.rot.push(((unturned.rot[t] as i64 + rot as i64).rem_euclid(n)) as i8);
                        expected.mirror.push(unturned.mirror[t]);
                        expected.coef.extend(moved.iter().map(|x| i64::try_from(x).unwrap()));
                    }
                    assert_eq!(as_set(&turned), as_set(&expected), "kind {kind} turned {rot} mirrored {mirror}");
                }
            }
        }
    }

    /// Which codes cover each of `points` (sorted, once each), of bars turned by `turn`: two supertiles' bars
    /// compared as drawn, whichever tile they're said to be of. A Darb-i Imam decagon turned is the same decagon,
    /// written unturned from another of its corners, and its outlines' strips are then cut into other pieces.
    fn covering(bars: &SuperBars, turn: [[f64; 2]; 2], points: &[[f64; 2]]) -> Vec<Vec<i8>> {
        let mut out = vec![Vec::new(); points.len()];
        let mut at = 0;
        for (&size, &code) in bars.sizes.iter().zip(&bars.codes) {
            let corners: Vec<[f64; 2]> =
                bars.corners[at..at + size].iter().map(|c| [turn[0][0] * c[0] + turn[0][1] * c[1], turn[1][0] * c[0] + turn[1][1] * c[1]]).collect();
            at += size;
            for (i, p) in points.iter().enumerate() {
                // (inside a convex polygon either way round: every side's cross product of one sign)
                let sides: Vec<f64> = (0..size)
                    .map(|k| {
                        let (a, b) = (corners[k], corners[(k + 1) % size]);
                        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
                    })
                    .collect();
                // (a point on a side, as a float's rounding has it, is undecided: -1 among its codes)
                let lengths: Vec<f64> = (0..size).map(|k| (corners[(k + 1) % size][0] - corners[k][0]).hypot(corners[(k + 1) % size][1] - corners[k][1])).collect();
                let on_side = (0..size).any(|k| sides[k].abs() <= 1e-9 * lengths[k]);
                let inside = sides.iter().all(|&x| x > 0.0) || sides.iter().all(|&x| x < 0.0);
                let code = if on_side { -1 } else { code };
                if (inside || on_side) && !out[i].contains(&code) {
                    out[i].push(code);
                }
            }
        }
        for codes in &mut out {
            codes.sort();
        }
        out
    }

    #[test]
    fn a_turned_tiles_supertile_is_its_unturned_one_turned_as_drawn() {
        // Both rules' supertiles as their bars are drawn: Penrose's three levels down, Darb-i Imam's one (a tile has
        // some seventy children)
        for (rule, j) in [(Rule::penrose(), 3), (Rule::darb_imam(), 1)] {
            let style = if rule.name == "penrose" { "hankin54" } else { "girih" };
            let Some((outlined, _cores)) = crate::motif::rule_motifs(&rule, style, 0.007, 0.25) else { panic!("{} has no {style} motif", rule.name) };
            let motif: Vec<LevelBars> =
                (0..rule.kinds).flat_map(|kind| [false, true].map(|mirror| outlined.kinds[kind].level(kind as i64, mirror))).collect();
            for kind in 0..rule.kinds {
                for mirror in [false, true] {
                    let unturned = super_bars(&rule, &motif, &descendants(&rule, kind, 0, mirror, j).unwrap(), [0.0, 0.0]);
                    // (Darb-i Imam's at three turns: its supertiles are ten thousand bars each)
                    let turns: Vec<u8> = if rule.name == "darb_imam" { vec![1, 3, 7] } else { (0..rule.n as u8).collect() };
                    for rot in turns {
                        let turned = super_bars(&rule, &motif, &descendants(&rule, kind, rot, mirror, j).unwrap(), [0.0, 0.0]);
                        // (points over the supertile, a hundred-thousandth of a unit off any lattice: a polygon's side is
                        // never on one)
                        let r = unturned.radius;
                        let points: Vec<[f64; 2]> =
                            (0..40).flat_map(|i| (0..40).map(move |k| [-r + 2.0 * r * (i as f64 + 0.50001) / 40.0, -r + 2.0 * r * (k as f64 + 0.50003) / 40.0])).collect();
                        let identity = [[1.0, 0.0], [0.0, 1.0]];
                        let (here, there) = (covering(&turned, identity, &points), covering(&unturned, rule.orient[rot as usize][0], &points));
                        let undecided = |codes: &Vec<i8>| codes.contains(&-1);
                        let differ = (0..points.len()).filter(|&i| !undecided(&here[i]) && !undecided(&there[i]) && here[i] != there[i]).count();
                        assert_eq!(differ, 0, "{} kind {kind} turned {rot} mirrored {mirror}: {differ} of {} points", rule.name, points.len());
                    }
                }
            }
        }
    }

    #[test]
    fn a_supertiles_bars_are_its_descendants_bars() {
        // Every bar of every descendant, each where a build puts it: as many polygons as the tiles' motifs have, and
        // each the tile's own bars moved to its place
        let rule = Rule::penrose();
        let (outlined, _cores) = crate::motif::rule_motifs(&rule, "hankin54", 0.007, 0.25).unwrap();
        let motif: Vec<LevelBars> =
            (0..rule.kinds).flat_map(|kind| [false, true].map(|mirror| outlined.kinds[kind].level(kind as i64, mirror))).collect();
        let tiles = descendants(&rule, 1, 0, false, 2).unwrap();
        let bars = super_bars(&rule, &motif, &tiles, [0.0, 0.0]);
        let per = |kind: i8, mirror: bool| motif.iter().find(|b| b.kind == kind as i64 && b.mirror == mirror).unwrap().counts.iter().filter(|&&c| c >= 3).count();
        let wanted: usize = (0..tiles.len()).map(|t| per(tiles.kind[t], tiles.mirror[t])).sum();
        assert_eq!(bars.sizes.len(), wanted);
        assert_eq!(bars.corners.len(), bars.sizes.iter().sum::<usize>());
        // The first tile's first bar, by hand
        let rel = places(&rule, &tiles.coef[..4])[0];
        let own = motif.iter().find(|b| b.kind == tiles.kind[0] as i64 && b.mirror == tiles.mirror[0]).unwrap();
        let turn = rule.orient[tiles.rot[0] as usize][tiles.mirror[0] as usize];
        let c = [own.polygons[0], own.polygons[1]];
        let first = [turn[0][0] * c[0] + turn[0][1] * c[1] + rel[0], turn[1][0] * c[0] + turn[1][1] * c[1] + rel[1]];
        assert_eq!(bars.corners[0], first);
        assert!(bars.radius > 0.0 && bars.radius.is_finite());
    }
}


#[cfg(test)]
mod grown_tests {
    use super::*;
    use crate::numbers::q_phi;

    /// grown_less() against Q5's own mul() and sub() and float(): the same float, bit for bit, for fractions of every
    /// size (the point below as a face sees it, LAMBDA^d of every sign and depth, a root's place): 800 of them
    #[test]
    fn grown_less_is_q5s_own() {
        let mut seed = 12345u64;
        let mut next = |bits: u32| -> IBig {
            let mut x = IBig::ZERO;
            for _ in 0..bits.div_ceil(60) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                x = (x << 60) + IBig::from(seed >> 4);
            }
            if seed & 1 == 1 { -x } else { x }
        };
        for d in [-700i64, -100, -3, 0, 2, 50, 300, 900].into_iter().cycle().take(8 * 25) {
            let grow = q_phi(d);
            for bits in [8u32, 64, 400, 1500] {
                let frac = |n: IBig, den: IBig| {
                    let (_, magnitude) = den.into_parts();
                    RBig::from_parts(n, magnitude + dashu::integer::UBig::ONE)
                };
                let p = Q5::new(frac(next(bits), next(bits / 2 + 1)), frac(next(bits), next(bits / 2 + 1)));
                let q = Q5::new(frac(next(bits), next(9)), frac(next(bits), next(9)));
                let want = p.mul(&grow).sub(&q).float();
                let got = grown_less(&p, &grow, &q);
                assert!(want.to_bits() == got.to_bits(), "d {d} bits {bits}: {want} against {got}");
            }
        }
    }

    /// BelowAt against below_at() itself: the point below a few level units from a root (deep and shallow levels, roots
    /// hundreds of digits long), moved tick by tick out to 20,000 units (past ANCHOR_REACH's anchoring nowhere, then a
    /// move that is): each answer within 2^-30 of a level unit of the exact one, and a root changed on a level heeded
    #[test]
    fn below_at_anchored_is_below_at() {
        let rule = Rule::penrose();
        let mut seed = 777u64;
        let mut next = |bits: u32| -> IBig {
            let mut x = IBig::ZERO;
            for _ in 0..bits.div_ceil(60) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                x = (x << 60) + IBig::from(seed >> 4);
            }
            if seed & 1 == 1 { -x } else { x }
        };
        let small = |n: i64, den: u64| Q5::new(RBig::from_parts(IBig::from(n), dashu::integer::UBig::from(den)), RBig::ZERO);
        // (the point a few units off a level's root: level 120, and level 1600, whose growth is past a float's range)
        for base in [120i64, 1600] {
            let levels: Vec<i64> = vec![base - 300, base - 40, base, base + 7, base + 60, base + 600];
            let roots: Vec<keep::Root> = levels.iter().map(|_| keep::Root { tau: [next(900), next(900), next(900), next(900)], placed: None }).collect();
            let (rx, ry) = keep::exact_xy(&rule, &roots[2].tau);
            let grow = rule.q_grow(base);
            let start = keep::Center { x: rx.add(&small(3, 7)).div(&grow).unwrap(), y: ry.add(&small(-5, 3)).div(&grow).unwrap(), extra: 0.0 };
            let mut cache = BelowAt::default();
            let mut point = start.clone();
            let mut roots_now = roots.clone();
            for tick in 0..12 {
                // (a move of up to 20,000 of the base level's units, then one far past the anchor's reach)
                let step = if tick == 11 { small(1 << 40, 1) } else { small(1700 * tick + 13, 9) };
                point = keep::Center { x: point.x.add(&step.div(&grow).unwrap()), y: point.y.sub(&step.div(&grow).unwrap()), extra: 0.0 };
                if tick == 6 {
                    roots_now[1] = keep::Root { tau: [next(700), next(700), next(700), next(700)], placed: None };
                }
                cache.update(3, Some(&point));
                for (k, &d) in levels.iter().enumerate() {
                    let want = below_at(&rule, &point, &roots_now[k], d);
                    let got = cache.at(&rule, 3, &roots_now[k], d).unwrap();
                    for c in 0..2 {
                        let same = if want[c].is_finite() {
                            (got[c] - want[c]).abs() <= 2f64.powi(-30) * want[c].abs().max(1.0)
                        } else {
                            got[c].to_bits() == want[c].to_bits()
                        };
                        assert!(same, "base {base} tick {tick} level {d}: {got:?} against {want:?}");
                    }
                }
                assert!(cache.at(&rule, 4, &roots_now[0], 0).is_none(), "another face's answer from this face's anchor");
            }
        }
        // The anchored answers themselves: levels within ten of each other, moves of a few hundred of the finest one's
        // units, the anchor the first tick's all through (above, the finest level's move re-anchors every tick); then
        // another face, and no point at all
        let levels: Vec<i64> = vec![70, 74, 78, 80];
        let roots: Vec<keep::Root> = levels.iter().map(|_| keep::Root { tau: [next(400), next(400), next(400), next(400)], placed: None }).collect();
        let (rx, ry) = keep::exact_xy(&rule, &roots[3].tau);
        let grow = rule.q_grow(80);
        let mut point = keep::Center { x: rx.add(&small(1, 3)).div(&grow).unwrap(), y: ry.add(&small(2, 5)).div(&grow).unwrap(), extra: 0.0 };
        let mut cache = BelowAt::default();
        let mut anchored = None;
        for tick in 0..10 {
            let step = small(37 * tick - 120, 7);
            point = keep::Center { x: point.x.add(&step.div(&grow).unwrap()), y: point.y.add(&step.div(&grow).unwrap()), extra: 0.0 };
            cache.update(2, Some(&point));
            for (k, &d) in levels.iter().enumerate() {
                let want = below_at(&rule, &point, &roots[k], d);
                let got = cache.at(&rule, 2, &roots[k], d).unwrap();
                for c in 0..2 {
                    assert!((got[c] - want[c]).abs() <= 2f64.powi(-30) * want[c].abs().max(1.0), "small moves, tick {tick} level {d}: {got:?} against {want:?}");
                }
            }
            let x = cache.anchor.as_ref().map(|(_, at)| at.x.clone());
            if tick == 0 {
                anchored = x;
            } else {
                assert!(x == anchored, "anchored again at tick {tick}, the moves small");
            }
        }
        cache.update(5, Some(&point));
        assert!(cache.at(&rule, 2, &roots[0], 70).is_none(), "the old face's answer after the point's face changed");
        cache.update(2, None);
        assert!(cache.at(&rule, 2, &roots[0], 70).is_none(), "an answer with no point below");
    }
}
