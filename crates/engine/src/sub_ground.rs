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
use crate::faces::balls_near;
use crate::ground::{Cutter, Near};
use crate::keep;
use crate::kept::{Identity, In, Kept, places};
use crate::level::{self, BadTiles, Child, Tiles, children, children_listed};
use crate::levels::{self, Here};
use crate::motif::LevelBars;
use crate::numbers::{Element, Q5, Small};
use crate::rule::Rule;
use crate::smooth::{Stop, of_float, to_float};
use dashu::integer::{IBig, UBig};
use dashu::rational::RBig;
use std::collections::BTreeMap;
use std::sync::Arc;

mod face_model;
mod point_below;
mod supertiles;
pub use face_model::{
    FaceModels, Source, face_model, fit_face, fitted, fitted_by, foot_on, from_root, local, local_stray, pin, take_by,
};
pub use point_below::{BelowAt, below_at, below_seen};
pub use supertiles::{SuperBars, descendants, super_bars, tile_middle};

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
    /// The face's extraordinary corners by its root (a smooth chart's; [`CORNER_REACH`]): by one the surface bends at
    /// every size, so its model is taken from how far the corner is ([`Source`])
    pub corners: Vec<Corner>,
    pub rows: Vec<usize>,
}

/// An extraordinary corner of a smooth chart's face: its (u, v), and its place from the face's root (level units)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub uv: [f64; 2],
    pub at: [f64; 2],
}

/// How far from a face's root (level units) an extraordinary corner of it counts as by it: some ten times as far as its
/// tiles go before they're given another root ([`ROOT_NEAR`]). Past that the surface is one curve all over them.
pub const CORNER_REACH: f64 = 16384.0;
/// How near a shallow world's root (level units; its (u, v) floats) an extraordinary corner is the root's own place
const SAME_CORNER: f64 = 1e-3;
/// Nearer than this to an extraordinary corner (level units) a place on a face is the corner's own: what's between them
/// is rounding, up to some 1e-11 where both are [`CORNER_REACH`] from the root. (A tile that starts at the corner was
/// taken to be 2e-16 off it, and the surface's slopes there, 0 or without end that near, were worked out exactly, 52
/// halvings down the face's tree: 25 to 50 ms of the headset's frame the first time a coarse level was cut by a corner
/// of the smooth Darb torus, the endurance test of 26 December 2026)
const ON_CORNER: f64 = 1e-10;
/// Nearer than this to an extraordinary corner (level units) a root's own model says nothing of the tiles round it
const AT_CORNER: f64 = 0.5;
/// How many times a model by an extraordinary corner is taken nearer the foot at most ([`take_by`]), and how near is
/// near enough, of how far the corner is
const TAKEN_BY: usize = 8;
const CORNER_SHARE: f64 = 0.1;
/// By an extraordinary corner a face's model that slides along the surface counts as off it by this share of the way
/// (it may slide half a hundredth of the distance, then, where a bar may be off the surface by a two-thousandth)
const CORNER_SLIDE: f64 = 0.1;

/// How many of the points a fit was measured at are kept with their own distance ([`Fit::nearer`])
const NEARER: usize = 4;

/// A face model's fit (fitted()): where it was taken (level units from the root), how far round that it was measured
/// (level units), and the most the surface strayed from it there (map units of the rung's world); and by an
/// extraordinary corner, of the points measured nearer than that, at the face's sides and corners, those that count:
/// how far each is, and by how much the surface strayed there (none: infinitely far, 0)
#[derive(Debug, Clone, Copy)]
pub struct Fit {
    pub about: [f64; 2],
    pub reach: f64,
    pub stray: f64,
    pub nearer: [[f64; 2]; NEARER],
}

/// No point nearer than a fit's reach
pub const NONE_NEARER: [[f64; 2]; NEARER] = [[f64::INFINITY, 0.0]; NEARER];

impl Fit {
    /// How far the surface strays from the model within so far of where it was taken (level units), no further than it
    /// was measured: by the distance's square (short of a curve's third order, which strays with its cube), but as much
    /// as at each point from there on. (One nearer than the fit reaches was taken to stray by less, as if it were as far
    /// off as that: a Darb triangle's tiles by a corner slid along the surface by a sixteenth of the drone's height, 27
    /// December 2026.)
    fn within(&self, reach: f64) -> f64 {
        let all = self.stray * (reach / self.reach).powi(2);
        self.nearer.iter().fold(all, |most, [far, off]| most.max(off * (reach / far).min(1.0).powi(2)))
    }

    /// The points that count of these, each how far it is and how much it strays: none another says as much as wherever
    /// it's asked, and the last ones together, as near as the nearest and as far off as the furthest
    fn nearer(mut points: Vec<[f64; 2]>) -> [[f64; 2]; NEARER] {
        points.sort_by(|a, b| b[1].total_cmp(&a[1]).then(a[0].total_cmp(&b[0])));
        let (mut kept, mut count) = (NONE_NEARER, 0);
        for [far, off] in points {
            let told = kept[..count].iter().any(|[there, more]| more * (far / there).min(1.0).powi(2) >= off);
            if told {
                continue;
            }
            if count < NEARER {
                kept[count] = [far, off];
                count += 1;
            } else {
                kept[count - 1][0] = kept[count - 1][0].min(far);
            }
        }
        kept
    }
}

/// A face's level unit in its parameters (`small`) under which its model stays its root's (held to the point below
/// where the drone is over it: pin()): the chart's points a
/// level apart there are too few of a float's digits apart to measure a stray by, and so small a part of a smooth
/// surface bends less than a float's last digit across a level's radius. (From its root to the foot, a thousand level
/// units and more, it may bend more than that: its model is then taken anew at the foot, foot_on().)
pub const FIT_LEAST: f64 = 1e-6;
/// How much further than asked a face's model is fitted: the foot may move the difference before it's fitted again
const FIT_SLACK: f64 = 1.5;
/// How many times more a face is fitted in one tick at most, its model having moved the foot on it, and by how much
/// that has to be (a share of the reach; [`fitted_by`])
const FITTED_AGAIN: usize = 3;
const FOOT_MOVED: f64 = 0.01;
/// How many points round the ring a fit measures the surface at
const FIT_RING: usize = 12;
/// ... and on a face cut at its sides, by an extraordinary corner: half its corner's width may be all there is of it
/// round there. (With 12, three of them lay in a corner 36 degrees wide, any curve goes through three, and between them
/// it was off the surface by up to all of a tile's distance, on Darb triangles, 27 December 2026)
const FIT_RING_BY_CORNER: usize = 24;
/// How many times as far as the foot has moved since a fit an extraordinary corner has to be for the fit's curve to be
/// kept with the tangents where the foot is now (fit_face())
const BY_CORNER: f64 = 4.0;

impl RungFace {
    /// The surface at (x, y) from the root (level units) as the face's model has it, from its root's place (map units)
    pub fn surface_at(&self, at: [f64; 2]) -> V3 {
        let [ex, ey] = self.frame;
        let [xx, xy, yy] = self.curve;
        let (x, y) = (at[0] - self.about[0], at[1] - self.about[1]);
        std::array::from_fn(|k| {
            self.base[k] + ex[k] * x + ey[k] * y + 0.5 * (xx[k] * x * x + 2.0 * xy[k] * x * y + yy[k] * y * y)
        })
    }

    /// How far a flat piece of the face, its corners on the model, can be off the model, over its width squared
    /// (map units a level unit squared): the model's curve along its normal, the larger way, over six. A flat
    /// triangle on a quadratic is off it at a point by half the curve times the corners' mean square distance from
    /// that point, at most the square of its circumradius, a third of its width's (an equilateral triangle's, at its
    /// middle). The supertiles' polygons are drawn so: their corners bent onto the model, flat between.
    pub fn piece_sag(&self) -> f64 {
        let [ex, ey] = self.frame;
        let n = [ex[1] * ey[2] - ex[2] * ey[1], ex[2] * ey[0] - ex[0] * ey[2], ex[0] * ey[1] - ex[1] * ey[0]];
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if !(length > 0.0) {
            return 0.0;
        }
        let [xx, xy, yy] = self.curve.map(|w| (w[0] * n[0] + w[1] * n[1] + w[2] * n[2]) / length);
        (((xx + yy) / 2.0).abs() + (((xx - yy) / 2.0).powi(2) + xy * xy).sqrt()) / 6.0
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

    /// Two rings of points round `at` (level units from the face's root): FIT_RING at `reach` (or FIT_RING_BY_CORNER),
    /// then as many at half of it turned half a step, each point as far out as the face goes that way (fit_face()'s and
    /// local_stray()'s)
    fn rings(&self, at: [f64; 2], reach: f64) -> Vec<[f64; 2]> {
        let count = if self.sides.is_some() && !self.corners.is_empty() { FIT_RING_BY_CORNER } else { FIT_RING };
        let mut points = Vec::with_capacity(2 * count);
        for ring in [reach, 0.5 * reach] {
            for k in 0..count {
                let angle = std::f64::consts::TAU * (k as f64 + 0.5 * (ring < reach) as u8 as f64) / count as f64;
                let way = [angle.cos(), angle.sin()];
                let out = self.on_face_along(at, way, ring);
                points.push([at[0] + out * way[0], at[1] + out * way[1]]);
            }
        }
        points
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
    /// (shared: the next finer level is cut from it, on another thread too)
    pub level: Arc<Kept>,
    pub faces: Vec<RungFace>,
}

/// Level d's tiles within `window` (map units, today's) of `foot`, cut from its parent level (today's world's: the
/// kept levels' [`crate::levels::Levels::level`], or a rung of the level above made today's; level 0 from the faces),
/// and made a rung ([`cut_level`], then [`rung_of`])
pub fn cut_rung(
    map: &levels::Map,
    here: &Here,
    below: &Below,
    parent: Option<Arc<Kept>>,
    d: i64,
    window: f64,
    foot: V3,
) -> Result<Rung, Stop> {
    rung_of(map, here, cut_level(map, here, below, parent, d, window, foot)?)
}

/// The level a rung is made of ([`cut_rung`])
pub fn cut_level(
    map: &levels::Map,
    here: &Here,
    below: &Below,
    parent: Option<Arc<Kept>>,
    d: i64,
    window: f64,
    foot: V3,
) -> Result<Kept, Stop> {
    let parents = match parent {
        Some(parent) if parent.d == d - 1 => BTreeMap::from([(d - 1, parent)]),
        None if d == 0 => BTreeMap::new(),
        other => return Err(Stop::Bad(format!("level {d} cut from level {:?}", other.map(|p| p.d)))),
    };
    levels::cut_one(map, here, below, &parents, d, window, foot)
}

/// Level 0's tiles' places, by face (each face's tiles in the map's order, Kept::zero()'s; NaN for one not placed), in
/// the world its holder says: rung 0's cuts in a shallow world ([`cut_zero`]) place only the tiles of faces no cut has
/// placed before. Near the top of the smooth Darb torus, rung 0 was cut again at every loop and near n 13 for the
/// dive's coarse level drawn out to the sight, from the same tiles each time, every one placed again (2 to 14 ms of
/// the Mac's tick, 20 December 2026).
#[derive(Debug, Clone, Default)]
pub struct ZeroPlaces(Vec<Option<Box<[V3]>>>);

impl ZeroPlaces {
    /// Moved into a world this one's map is at `offset` and `scale` in (Kept::rebased()'s)
    pub fn moved(&mut self, offset: V3, scale: f64) {
        for p in self.0.iter_mut().flatten().flat_map(|places| places.iter_mut()) {
            *p = [0, 1, 2].map(|a| offset[a] + scale * p[a]);
        }
    }

    /// How many faces' tiles are held
    pub fn faces(&self) -> usize {
        self.0.iter().flatten().count()
    }
}

/// Rung 0 as cut_rung() cuts it in a shallow world (cut_levels()' level 0: the tiles of the faces the window reaches,
/// kept within it, then rung_of()), its tiles' places taken from `held` (this world's) where it has them, the rest
/// placed and held
pub fn cut_zero(map: &levels::Map, here: &Here, held: &mut ZeroPlaces, window: f64, foot: V3) -> Result<Rung, Stop> {
    let rule = map.rule;
    let world = keep::World::of(here.world, map.chart, here.levels)?;
    if world.n >= keep::FLOAT_N {
        return Err(Stop::Bad(format!("rung 0 cut from held places deep (n {})", world.n)));
    }
    let tiles = &map.faces.tiles;
    let near = map.faces_near(&world, foot, window);
    let mut level =
        Kept::zero(rule, &here.within(), foot, tiles, &near, !map.chart.flat()).map_err(|error| Stop::Bad(error.0))?;
    held.0.resize(tiles.len(), None);
    let given: Vec<V3> = near
        .iter()
        .flat_map(|&f| match &held.0[f as usize] {
            Some(places) => places.to_vec(),
            None => vec![[f64::NAN; 3]; tiles[f as usize].len()],
        })
        .collect();
    let (_, handed) = level.keep_near_placing(
        rule,
        map.chart,
        Some(map.mesh),
        map.faces,
        &world,
        &BTreeMap::new(),
        window,
        foot,
        Some(&given),
    )?;
    if let Some(all) = handed {
        let mut at = 0;
        for &f in &near {
            let n = tiles[f as usize].len();
            held.0[f as usize] = Some(all[at..at + n].into());
            at += n;
        }
    }
    rung_of(map, here, level)
}

/// A rung's children (its parent level's, d - 1), listed and placed as the cuts of level d from them need them: a
/// parent tile's children once it can have one within a cut's window, each child once and placed only once its
/// parent's ring (keep::Ring) can't rule it out of a cut's window, so none far from the foot is listed or placed at all.
/// Climbing near the top, level 1 was cut again every loop from the same 270 tiles of level 0, all ~28,000 of their
/// children placed to keep ~300: 17 to 33 ms of the headset's main thread a cut (the user's smooth Darb torus, 15
/// December 2026); kept placed (the host holds these for its parent's tiles, Kept::identity(), across loops:
/// rebased()), a dive's first cuts of its new levels still placed every child, 50 to 480 ms of the headset's frame (the
/// soak, 19 December 2026), and every child was still listed: a level 4 rung of 38,813 tiles had 3.7 million, 1 s of
/// the Mac's frame and 2.6 s of the headset's to list (the soak again, that night). With every child of a parent near
/// placed, a level 2 cut placed 14,000 to keep 800 (the next night's soak followed again on the Mac). Where floats hold
/// the world (shallow) alone.
#[derive(Debug, Clone)]
pub struct Children {
    /// The parent level; each tile's middle (its level's units from its face's root) and its ring (its middle's place,
    /// how far what its children cover reaches from there and the surface about it: keep::tile_reaches()); whether its
    /// children are listed; and how many children they have in all (a straddling one under each of its parents)
    parent: Kept,
    middles: Vec<[f64; 2]>,
    rings: Vec<keep::Ring>,
    listed: Vec<bool>,
    all: usize,
    /// How many of the rings were carried from the rung above, taken from an earlier set and placed; where an earlier
    /// set of this level had the same parent tile, its children's places there (by slot; None where not placed), moved
    /// into today's world, taken as they're listed (Children::of()'s `before`), and how many have been; and the parent
    /// tiles by what they are (Kept::identity_of()), worked out the first time a later set asks
    ring_counts: [usize; 3],
    waiting: Vec<Option<Box<[Option<V3>]>>>,
    taken: usize,
    ids: std::sync::OnceLock<crate::hash::Map<Identity, usize>>,
    /// A child's place from the root in its parent's units: its own (its level's units) times this (1 / LAMBDA, a turn
    /// and a scale)
    up: [[f64; 2]; 2],
    /// Their level, its tiles not given (Kept::below_empty())
    level: Kept,
    /// The children listed; each one's order in the whole listing (children_listed()'s: its parent's kind, its slot,
    /// its parent's row; a straddling child's that of the first of its parents); where its parent's ring has it and how
    /// far off that may be (Ring::guess(), NaN where the ring can't say: placed when listed); and once placed, its place
    /// (map units; NaN where its face's sides drop it)
    tiles: Tiles,
    order: Vec<(usize, usize, usize)>,
    guesses: Vec<(V3, f64)>,
    /// ... how far from its guess what it covers reaches, as its parent's ring has it (Ring::child_reach(); NaN where
    /// the ring can't say)
    reaches: Vec<f64>,
    placed: Vec<bool>,
    places: Vec<V3>,
    /// Each straddling child listed, to where it is (a rule whose children straddle their parents' edges has some
    /// under two parents)
    seen: crate::hash::Map<Child, usize>,
    /// On a chart with the vertex fix, how far past a child what's split from it reaches (its level's units:
    /// keep::child_brim()), and how many times as far as by its face's greatest stretch each parent tile's children
    /// reach where they are on it (Mesh::growth()): nothing and once on the others
    brim: f64,
    growths: Vec<f64>,
    /// The rung the last cut made: its level's tiles, and the child each of them is (the next level's children of
    /// that rung take their parents' rings from these: Children::of())
    cut: Option<(Arc<Tiles>, Vec<usize>)>,
}

impl Children {
    /// `parent`'s children (today's), none listed yet, and each parent tile's ring: carried down from its own parent's
    /// where that's trusted, if `above` is the children `parent` was cut from (its last cut, with the map their world's
    /// is at in today's: `offset` and `scale`), else the same tile's from the earliest of the sets `before` (this
    /// level's children of other parent tiles, newest first, each with its offset and scale) that has it, with its
    /// children's places there, else placed. At a dive's first cuts of its deep levels, 18,000 parents' rings placed
    /// were 24 ms of the Mac's frame; near the top, level 0's rings are no quadratic to carry and rung 0 isn't cut from
    /// a rung above, so levels 1 and 2 placed every ring of each new set (240 to 590, 10 to 18 ms) and level 1 every
    /// child listed (~18,000) though half their tiles and more were in one of the last four sets (the smooth Darb
    /// torus, 20 December 2026). A set taken from is the same tiles moved, as a set kept whole is (rebased()). The sets
    /// before are asked only where the rung above carries fewer than half the rings: a ring is 9 points placed, and a
    /// tile's identity a few sums of big numbers, so where the rest are few, what they are costs about what it saves.
    pub fn of(
        map: &levels::Map,
        here: &Here,
        parent: &Kept,
        above: Option<(&Children, V3, f64)>,
        before: &[(&Children, V3, f64)],
    ) -> Result<Children, Stop> {
        let world = keep::World::of(here.world, map.chart, here.levels)?;
        let rule = map.rule;
        // (what a tile's children cover lies within its radius and the rule's pad of its middle)
        let out: Vec<f64> = parent.tiles.kind.iter().map(|&k| rule.radii[k as usize] + rule.pad).collect();
        let mut rings: Vec<Option<keep::Ring>> = vec![None; parent.tiles.len()];
        if let Some((above, offset, scale)) = above
            && let Some((_, rows)) = above
                .cut
                .as_ref()
                .filter(|(tiles, rows)| Arc::ptr_eq(tiles, &parent.tiles) && rows.len() == rings.len())
        {
            for (t, &c) in rows.iter().enumerate() {
                rings[t] = above.carried(rule, c, out[t]).map(|ring| ring.moved(offset, scale));
            }
            // (where a ring carried twice is too loose, its parent's placed again and carried from: a third as
            // many rings placed, the next level's often too loose to carry once more: level 5's 14,000 placed,
            // 20 to 30 ms of the Mac's frame, the smooth Darb torus's dives, 20 December 2026)
            let mut ups: Vec<usize> = (0..rings.len())
                .filter(|&t| rings[t].is_none())
                .map(|t| above.order[rows[t]].2)
                .filter(|&u| above.rings[u].carried)
                .collect();
            ups.sort_unstable();
            ups.dedup();
            if !ups.is_empty() {
                let mut ancestors = above.parent.rebased(rule, &here.within(), offset, scale);
                ancestors.take(&ups).map_err(|error| Stop::Bad(error.0))?;
                let up_out: Vec<f64> =
                    ups.iter().map(|&u| rule.radii[above.parent.tiles.kind[u] as usize] + rule.pad).collect();
                let placed = ancestors.tile_reaches(rule, map.chart, map.faces, &world, &up_out)?;
                for (t, &c) in rows.iter().enumerate() {
                    let u = above.order[c].2;
                    if let (None, Ok(at)) = (rings[t], ups.binary_search(&u)) {
                        rings[t] = placed[at].carried(above.off_parent(rule, &above.tiles, c, u), above.up, out[t]);
                    }
                }
            }
        }
        let carried = rings.iter().filter(|ring| ring.is_some()).count();
        let mut waiting: Vec<Option<Box<[Option<V3>]>>> = vec![None; parent.tiles.len()];
        if !before.is_empty() && 2 * carried < rings.len() {
            // (each set's parent tiles taken from, and the tile each is here)
            let mut from: Vec<Vec<(usize, usize)>> = vec![Vec::new(); before.len()];
            for t in 0..rings.len() {
                if rings[t].is_some() {
                    continue;
                }
                let Some(id) = parent.identity_of(rule, t) else { continue };
                if let Some((b, u)) =
                    before.iter().enumerate().find_map(|(b, (older, ..))| older.ids(rule).get(&id).map(|&u| (b, u)))
                {
                    let (older, offset, scale) = before[b];
                    rings[t] = Some(older.rings[u].moved(offset, scale));
                    from[b].push((u, t));
                }
            }
            for (&(older, offset, scale), from) in before.iter().zip(from).filter(|(_, from)| !from.is_empty()) {
                let mut to = vec![usize::MAX; older.parents()];
                for (u, t) in from {
                    to[u] = t;
                }
                for (c, &(kind, slot, u)) in older.order.iter().enumerate() {
                    if to[u] == usize::MAX || !older.placed[c] {
                        continue;
                    }
                    let p = older.places[c];
                    let slots = waiting[to[u]]
                        .get_or_insert_with(|| vec![None; rule.child_kind[kind].len()].into_boxed_slice());
                    slots[slot] = Some([0, 1, 2].map(|a| offset[a] + scale * p[a]));
                }
            }
        }
        let placing: Vec<usize> = (0..rings.len()).filter(|&t| rings[t].is_none()).collect();
        let ring_counts = [carried, rings.len() - carried - placing.len(), placing.len()];
        if !placing.is_empty() {
            let mut some = parent.clone();
            some.take(&placing).map_err(|error| Stop::Bad(error.0))?;
            let out: Vec<f64> = placing.iter().map(|&t| out[t]).collect();
            for (&t, ring) in placing.iter().zip(some.tile_reaches(rule, map.chart, map.faces, &world, &out)?) {
                rings[t] = Some(ring);
            }
        }
        let (x, y) = rule.ring.xy_float(&rule.lambda);
        let size = x * x + y * y;
        let middles: Vec<[f64; 2]> =
            (0..parent.tiles.len()).map(|t| keep::middle_of(rule, &parent.tiles, &parent.rel, t)).collect();
        // (by a parent tile and not by a child: a cut lists tens of thousands of those, and working out each one's own
        // took twice as long as the rest of the cut)
        let fixed = keep::fixes_corners(map.chart);
        let brim = if fixed { keep::child_brim(rule) } else { 0.0 };
        let (small, children_small) = (rule.shrink_float(parent.d, 0), rule.shrink_float(parent.d + 1, 0));
        let child = (rule.radii.iter().fold(0.0f64, |a, &b| a.max(b)) + brim) * children_small;
        let growth = |t: usize| -> Result<f64, Stop> {
            let f = parent.tiles.face[t];
            let root = parent.roots.get(&f).ok_or_else(|| Stop::Bad(format!("no root for face {f}")))?;
            let (x, y) = rule.ring.xy_float(&root.tau);
            let ends = keep::ends_from(&map.faces.frames, f, [x + middles[t][0], y + middles[t][1]], small);
            Ok(map.mesh.growth(f as usize, ends, out[t] * small, child))
        };
        let growths = (0..middles.len()).map(|t| if fixed { growth(t) } else { Ok(1.0) }).collect::<Result<_, _>>()?;
        Ok(Children {
            parent: parent.clone(),
            middles,
            brim,
            growths,
            rings: rings.into_iter().map(|ring| ring.expect("every ring carried or placed")).collect(),
            listed: vec![false; parent.tiles.len()],
            all: parent.tiles.kind.iter().map(|&k| rule.child_kind.get(k as usize).map_or(0, Vec::len)).sum(),
            ring_counts,
            waiting,
            taken: 0,
            ids: std::sync::OnceLock::new(),
            up: [[x / size, y / size], [-y / size, x / size]],
            level: parent.below_empty(rule, &here.within(), parent.center),
            tiles: Tiles::default(),
            order: Vec::new(),
            guesses: Vec::new(),
            reaches: Vec::new(),
            placed: Vec::new(),
            places: Vec::new(),
            seen: Default::default(),
            cut: None,
        })
    }

    /// Child c's ring as its parent's has it, `out` of its own level units round (Ring::carried(): None where its
    /// parent's or its own can't be trusted)
    fn carried(&self, rule: &Rule, c: usize, out: f64) -> Option<keep::Ring> {
        let t = self.order[c].2;
        self.rings[t].carried(self.off_parent(rule, &self.tiles, c, t), self.up, out)
    }

    /// Where child c of `tiles` is from parent tile t's middle, in t's level units (the root is the same point for both)
    fn off_parent(&self, rule: &Rule, tiles: &Tiles, c: usize, t: usize) -> [f64; 2] {
        let rel = crate::kept::places(rule, &tiles.coef[4 * c..4 * c + 4])[0];
        let m = keep::middle_at(rule, tiles.kind[c], tiles.rot[c], tiles.mirror[c], rel);
        [0, 1].map(|a| self.up[a][0] * m[0] + self.up[a][1] * m[1] - self.middles[t][a])
    }

    /// The same children, their places worked out in another world (Kept::rebased()'s `world`, `offset` and `scale`):
    /// moved, not copied (at a dive's bottom the host moved some 65,000 children into a new world ten times a second)
    pub fn rebased(mut self, rule: &Rule, world: &In, offset: V3, scale: f64) -> Children {
        let moved = |p: &mut V3| *p = [0, 1, 2].map(|a| offset[a] + scale * p[a]);
        self.level = self.level.rebased(rule, world, offset, scale);
        self.parent = self.parent.rebased(rule, world, offset, scale);
        for ring in &mut self.rings {
            *ring = ring.moved(offset, scale);
        }
        for (at, slack) in &mut self.guesses {
            moved(at);
            *slack *= scale;
        }
        self.reaches.iter_mut().for_each(|reach| *reach *= scale);
        self.places.iter_mut().for_each(moved);
        self.waiting.iter_mut().flatten().for_each(|slots| slots.iter_mut().flatten().for_each(moved));
        self
    }

    /// The parent tiles by what they are, to their rows
    fn ids(&self, rule: &Rule) -> &crate::hash::Map<Identity, usize> {
        self.ids.get_or_init(|| {
            (0..self.parent.tiles.len()).filter_map(|u| self.parent.identity_of(rule, u).map(|id| (id, u))).collect()
        })
    }

    /// How many of the parent tiles' rings were carried from the rung above, taken from an earlier set and placed
    /// (Children::of())
    pub fn ring_counts(&self) -> [usize; 3] {
        self.ring_counts
    }

    /// How many children's places were taken from an earlier set's (Children::of()'s `before`)
    pub fn taken(&self) -> usize {
        self.taken
    }

    /// Whether `parent` is these children's parent tiles themselves: a copy of the level they're of, or it in another
    /// world, not trimmed or re-rooted since (Kept::same_tiles()), so the same tiles with no need to ask what they are
    pub fn same_parent(&self, parent: &Kept) -> bool {
        Arc::ptr_eq(&self.parent.tiles, &parent.tiles)
    }

    /// How many parent tiles there are
    pub fn parents(&self) -> usize {
        self.parent.tiles.len()
    }

    /// What the parent tiles are, in any world (Kept::identity())
    pub fn parent_identity(&self, rule: &Rule) -> Vec<(i64, crate::numbers::Element, i8, i8, bool)> {
        self.parent.identity(rule)
    }

    /// The parent tiles' rings
    pub fn rings(&self) -> &[keep::Ring] {
        &self.rings
    }

    /// How many children the parent tiles have (a straddling one counted under each of its parents), and how many of
    /// them are placed
    pub fn counts(&self) -> (usize, usize) {
        (self.all, self.placed.iter().filter(|&&p| p).count())
    }

    /// Level d's rung cut from `parent` (these children's parent tiles, today's; this today's world's) as cut_rung()
    /// cuts it, less what its parents' rings rule out: the children of the parent tiles that can have one within
    /// `window` of `foot` listed if they aren't (keep_near()'s own test of a child, its radius at its face's greatest
    /// stretch past the window, or where its parent's ring is trusted its reach by that ring if less, against its
    /// parent's ring's reach), those of them their parents' rings can't rule out by either test placed if they aren't,
    /// then cut by their places and by the second test, in the whole listing's order. Where the faces' greatest stretch
    /// is a good bound (a flat chart), the same tiles as cut_rung()'s; where it isn't, fewer by far: never one whose own
    /// ring reaches the window (rung_cuts.rs)
    pub fn cut(&mut self, map: &levels::Map, here: &Here, parent: &Kept, window: f64, foot: V3) -> Result<Rung, Stop> {
        let world = keep::World::of(here.world, map.chart, here.levels)?;
        let rule = map.rule;
        let within = here.within();
        let frames = &map.faces.frames;
        let off = |p: V3| ((p[0] - foot[0]).powi(2) + (p[1] - foot[1]).powi(2) + (p[2] - foot[2]).powi(2)).sqrt();
        let most_child = rule.radii.iter().fold(0.0f64, |a, &b| a.max(b)) + self.brim;
        let child_radius = most_child * within.rho * rule.shrink_float(self.level.d, within.levels);
        // (a place that isn't a number is near: placing its children says where they are. A child reaches past its middle
        // by its face's greatest stretch, or by its parent's ring where that's trusted (Ring::child_reach()), whichever
        // is less: each is the most it can)
        let children_reach = |t: usize| {
            let ring = &self.rings[t];
            let by_face = child_radius * frames.sigma_hi[self.parent.tiles.face[t] as usize] * self.growths[t];
            let within = rule.radii[self.parent.tiles.kind[t] as usize] + rule.pad;
            ring.children_reach(within, self.up, most_child).map_or(by_face, |by_ring| by_ring.min(by_face))
        };
        let rows: Vec<usize> = (0..self.rings.len())
            .filter(|&t| {
                let ring = &self.rings[t];
                !self.listed[t] && !(off(ring.at) - ring.reach - children_reach(t) > window)
            })
            .collect();
        if !rows.is_empty() {
            self.list(map, &world, &rows, window, foot)?;
        }
        let scale = self.level.scale;
        let reach = |own: &Children, c: usize| {
            let (kind, f) = (own.tiles.kind[c] as usize, own.tiles.face[c] as usize);
            (rule.radii[kind] + own.brim) * scale * frames.sigma_hi[f] * own.growths[own.order[c].2]
        };
        // (a guess that isn't a number can't rule its child out; one that is, by its face's stretch or by its parent's
        // ring: a reach that isn't a number rules out none)
        let by_ring = |guesses: &[(V3, f64)], reaches: &[f64], c: usize| !(off(guesses[c].0) - reaches[c] > window);
        let maybe: Vec<usize> = (0..self.places.len())
            .filter(|&c| {
                let (at, slack) = self.guesses[c];
                !self.placed[c]
                    && !(off(at) - reach(self, c) - slack > window)
                    && by_ring(&self.guesses, &self.reaches, c)
            })
            .collect();
        self.place(map, &world, &maybe, window, foot)?;
        let mut near: Vec<usize> = (0..self.places.len())
            .filter(|&c| off(self.places[c]) - reach(self, c) <= window && by_ring(&self.guesses, &self.reaches, c))
            .collect();
        near.sort_unstable_by_key(|&c| self.order[c]);
        let empty = near.is_empty();
        let (mut level, given): (Kept, Vec<V3>) = if empty {
            // (none near: the level as every child leaves it, none placed (infinitely far), so it comes out as it
            // would, empty with the window cut, or empty of its own where no tile is its face's: every child listed,
            // as rare as a cut off its parent's tiles)
            let (tiles, _) = children_listed(rule, &self.parent.tiles).map_err(|error| Stop::Bad(error.0))?;
            let far = vec![[f64::INFINITY; 3]; tiles.len()];
            (self.level.with_tiles(rule, tiles), far)
        } else {
            (self.level.with_tiles(rule, self.tiles.rows(&near)), near.iter().map(|&c| self.places[c]).collect())
        };
        // (cut round today's foot, as one from scratch is: where it's empty of its own, its middle is the foot still)
        level.center = foot;
        let (kept, _) = level.keep_near_placing(
            rule,
            map.chart,
            Some(map.mesh),
            map.faces,
            &world,
            &BTreeMap::new(),
            window,
            foot,
            Some(&given),
        )?;
        within_parent(parent, &mut level, foot);
        let rung = rung_of(map, here, level)?;
        // (rung_of() keeps the level's rows, re-rooted)
        self.cut = (!empty).then(|| (Arc::clone(&rung.level.tiles), kept.iter().map(|&r| near[r]).collect()));
        Ok(rung)
    }

    /// The children of the parent tiles `rows` (ascending) listed, each once, with where its parent's ring has it; those
    /// it can't, placed
    fn list(
        &mut self,
        map: &levels::Map,
        world: &keep::World,
        rows: &[usize],
        window: f64,
        foot: V3,
    ) -> Result<(), Stop> {
        let rule = map.rule;
        let Children { parent, order, places, seen, .. } = self;
        let parent: &Tiles = &parent.tiles;
        let first = places.len();
        let (mut new, mut of) = (Tiles::default(), Vec::new());
        level::each_child(rule, parent, rows, |t, slot, child| {
            let at = (parent.kind[t] as usize, slot, t);
            if rule.straddle {
                // (listed under another parent, here or before: where the whole listing has it, under the first)
                match seen.entry(child) {
                    std::collections::hash_map::Entry::Occupied(found) => {
                        let c = *found.get();
                        order[c] = order[c].min(at);
                        return;
                    }
                    std::collections::hash_map::Entry::Vacant(free) => {
                        free.insert(first + new.len());
                    }
                }
            }
            let (face, kind, rot, mirror, place) = child;
            new.push(face, kind, rot, mirror, place);
            order.push(at);
            of.push((t, slot));
        })
        .map_err(|error| Stop::Bad(error.0))?;
        for (c, &(t, _)) in of.iter().enumerate() {
            let ring = &self.rings[t];
            let (guess, reach) = if ring.trusted() {
                let f = self.off_parent(rule, &new, c, t);
                (ring.guess(f), ring.child_reach(f, self.up, rule.radii[new.kind[c] as usize] + self.brim))
            } else {
                (None, None)
            };
            self.guesses.push(guess.unwrap_or(([f64::NAN; 3], f64::NAN)));
            self.reaches.push(reach.unwrap_or(f64::NAN));
        }
        let all = first + new.len();
        self.placed.resize(all, false);
        self.places.resize(all, [f64::NAN; 3]);
        self.tiles.append(new);
        // (those an earlier set of the same parent tiles placed, placed)
        for (c, &(t, slot)) in (first..all).zip(&of) {
            if let Some(at) = self.waiting[t].as_ref().and_then(|slots| slots[slot]) {
                (self.places[c], self.placed[c]) = (at, true);
                self.taken += 1;
            }
        }
        for &t in rows {
            self.listed[t] = true;
            self.waiting[t] = None;
        }
        let unguessed: Vec<usize> = (first..all).filter(|&c| !self.placed[c] && self.guesses[c].1.is_nan()).collect();
        self.place(map, world, &unguessed, window, foot)
    }

    /// The children `cs` placed
    fn place(
        &mut self,
        map: &levels::Map,
        world: &keep::World,
        cs: &[usize],
        window: f64,
        foot: V3,
    ) -> Result<(), Stop> {
        if cs.is_empty() {
            return Ok(());
        }
        let rule = map.rule;
        let mut placing = self.level.with_tiles(rule, self.tiles.rows(cs));
        let found = placing
            .keep_near_placing(rule, map.chart, Some(map.mesh), map.faces, world, &BTreeMap::new(), window, foot, None)?
            .1
            .ok_or_else(|| Stop::Bad(format!("level {} placed deep", placing.d)))?;
        for (&c, at) in cs.iter().zip(found) {
            (self.places[c], self.placed[c]) = (at, true);
        }
        Ok(())
    }
}

/// A level cut from its parent covers no further round the foot than the parent does (cut_levels()'s)
fn within_parent(parent: &Kept, level: &mut Kept, foot: V3) {
    let held = parent.window - levels::apart(parent.center, foot);
    if held.is_finite() {
        level.full = parent.full && held < level.window;
        level.window = crate::settle::py_min(level.window, held);
    }
}

/// Whether each of the map's faces comes within `reach` of a point (today's map units), by the ball round it: none that
/// does is left out
pub fn faces_within(map: &levels::Map, here: &Here, point: V3, reach: f64) -> Result<Vec<bool>, Stop> {
    let world = keep::World::of(here.world, map.chart, here.levels)?;
    let (middle, radius) = map.balls();
    // (deep down the sight is less than a float tells on the mesh: a face by the point is never further than that. Of the
    // mesh's own size and not the world's, which is past a float's range from 1,024 halvings down)
    let size = |(at, ball): (&V3, &f64)| at[0].abs() + at[1].abs() + at[2].abs() + ball;
    let told = 1e-12 * middle.iter().zip(radius).map(size).fold(0.0, f64::max);
    let wide: Vec<f64> = radius.iter().map(|ball| ball + told).collect();
    let mut within = vec![false; map.mesh.len()];
    for f in balls_near(middle, &wide, &world, point, reach) {
        within[f as usize] = true;
    }
    Ok(within)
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
    let mut at: BTreeMap<i64, usize> = BTreeMap::new();
    for (t, &f) in level.tiles.face.iter().enumerate() {
        if let Some(&at) = at.get(&f) {
            faces[at].rows.push(t);
            continue;
        }
        at.insert(f, faces.len());
        let root = level
            .roots
            .get(&f)
            .and_then(|root| root.placed)
            .ok_or_else(|| Stop::Bad(format!("face {f}'s root unplaced")))?;
        let along = |way: usize| Ok::<_, Stop>(of_float(root.uv[way])? + of_float(root.rest[way])?);
        let small = rule.shrink_float(level.d, 0);
        let found =
            map.chart.derivatives_at(f as usize, (&along(0)?, &along(1)?), &of_float(small.max(f64::MIN_POSITIVE))?)?;
        let (ex, ey) = (frames.ev_x[f as usize], frames.ev_y[f as usize]);
        let exact = map.chart.flat();
        let (frame, bend, curve) = face_model(&found, ex, ey, level.scale, small);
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
        faces.push(RungFace {
            face: f,
            place: root.place,
            about: [0.0; 2],
            base: [0.0; 3],
            frame,
            curve,
            bend,
            drift: 0.0,
            exact,
            fit: None,
            sides,
            corners: Vec::new(),
            rows: vec![t],
        });
    }
    for face in faces.iter_mut().filter(|face| !face.exact) {
        let Some(source) = Source::of(map, &level, face.face) else { continue };
        face.corners = source.corners(face.face, world.n >= keep::FLOAT_N)?;
        if !face.corners.is_empty() {
            let sum = face.rows.iter().fold([0.0; 2], |a, &t| [a[0] + level.rel[t][0], a[1] + level.rel[t][1]]);
            take_by(&source, face, sum.map(|x| x / face.rows.len() as f64), level.center)?;
        }
    }
    Ok(Rung { level: Arc::new(level), faces })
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

/// Whether a fitted face is nowhere within `reach` of the foot (both the rung's world's map units; `at`: the foot's
/// place on the face by its model, [`from_root`]), by more than its model may be off. That place drops how far the foot
/// is off the face's plane, so [`reaches`] alone took faces on a torus's far side to have the foot on them, and the
/// surface's bend at one of those ruled a level out that every face by the drone could be cut on (the smooth Darb
/// torus's level 0, 23 December 2026). A face with no fit isn't judged: its root's model may be anywhere.
pub fn clear_of(face: &RungFace, at: [f64; 2], foot: V3, reach: f64) -> bool {
    face.fit.is_some_and(|fit| {
        let near = face.surface_at(face.on_face(at));
        let off: f64 = (0..3).map(|a| (face.place[a] + near[a] - foot[a]).powi(2)).sum();
        off.sqrt() > reach + 2.0 * fit.stray
    })
}

/// How far a rung's tile's middle is from the foot (level units from its face's root), if any of the tile is within
/// `reach` of it
fn tile_within(rule: &Rule, rung: &Rung, t: usize, foot: [f64; 2], reach: f64) -> Option<f64> {
    let (tiles, rel) = (&rung.level.tiles, rung.level.rel[t]);
    let kind = tiles.kind[t] as usize;
    let m = tile_middle(rule, kind, tiles.rot[t] as u8, tiles.mirror[t]);
    let middle = (rel[0] + m[0] - foot[0]).hypot(rel[1] + m[1] - foot[1]);
    (middle - rule.radii[kind] <= reach).then_some(middle)
}

/// Whether any of a rung's tiles on one of its faces comes near the box of half side `half` round the foot: where none
/// does, [`near`] cuts nothing
pub fn tiles_near(rule: &Rule, rung: &Rung, face: &RungFace, foot: [f64; 2], half: f64) -> bool {
    face.rows.iter().any(|&t| tile_within(rule, rung, t, foot, half * std::f64::consts::SQRT_2).is_some())
}

/// A rung's bars on one of its faces near the foot (`foot`: from the face's root, level units), cut to the box of
/// half side `half` round it and to the face's sides, and finer toward the foot from `fine` out (the cells' coarse
/// levels' cut, [`crate::ground::near`]'s): each tile's motif (`outlined` where the drone, `height` over the foot,
/// is within `within` of its middle, as a build's: `cores` further, and everywhere if `within` is under 0; level
/// units), each corner from the foot. None if none of the box is on the face.
#[allow(clippy::too_many_arguments)]
pub fn near(
    rule: &Rule,
    rung: &Rung,
    face: &RungFace,
    outlined: &[LevelBars],
    cores: Option<&[LevelBars]>,
    within: f64,
    height: f64,
    foot: [f64; 2],
    half: f64,
    fine: f64,
) -> Option<Near> {
    let mut cutter = Cutter::new(half, fine, sides_about(face, foot))?;
    let tiles = &rung.level.tiles;
    let reach = half * std::f64::consts::SQRT_2;
    for &t in &face.rows {
        let Some(middle) = tile_within(rule, rung, t, foot, reach) else { continue };
        let (kind, rot, mirror) = (tiles.kind[t] as usize, tiles.rot[t] as u8, tiles.mirror[t]);
        let rel = rung.level.rel[t];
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
                    [
                        turn[0][0] * c[0] + turn[0][1] * c[1] + rel[0] - foot[0],
                        turn[1][0] * c[0] + turn[1][1] * c[1] + rel[1] - foot[1],
                    ]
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

    /// A torus's far side, as flat as the near one: the foot, 1 off the origin, is 100 straight over the face's middle,
    /// so its place by the face's model is well on the face, and the face is still nowhere near it
    #[test]
    fn a_face_across_the_torus_is_clear_of_the_foot() {
        let mut face = RungFace {
            face: 0,
            place: [0.0; 3],
            about: [0.0; 2],
            base: [0.0; 3],
            frame: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            curve: [[0.0; 3]; 3],
            bend: 0.0,
            drift: 0.0,
            exact: false,
            fit: None,
            sides: Some(vec![([1.0, 0.0], 5.0), ([-1.0, 0.0], 5.0), ([0.0, 1.0], 5.0), ([0.0, -1.0], 5.0)]),
            corners: Vec::new(),
            rows: Vec::new(),
        };
        let clear = |face: &RungFace, foot: V3| {
            let at = from_root(face, foot);
            (reaches(face, at, 2.0), clear_of(face, at, foot, 4.0))
        };
        // (no fit yet: not judged)
        assert_eq!(clear(&face, [1.0, 0.0, 100.0]), (true, false));
        face.fit = Some(Fit { about: [0.0; 2], reach: 10.0, stray: 0.5, nearer: NONE_NEARER });
        assert_eq!(clear(&face, [1.0, 0.0, 100.0]), (true, true));
        // The foot on it, off it by no more than its model may be, and past its side with its box still over it
        for foot in [[1.0, 0.0, 0.0], [1.0, 0.0, 0.9], [6.5, 0.0, 0.0]] {
            assert_eq!(clear(&face, foot), (true, false), "{foot:?}");
        }
        // ... and past its side by more than any box reaches
        assert_eq!(clear(&face, [15.0, 0.0, 0.0]), (false, true));
    }

    /// A level's tiles as a sorted list of (kind, turn, mirroring, place), for comparing two as sets
    fn as_set(tiles: &Tiles) -> Vec<(i8, i8, bool, [i64; 4])> {
        let mut out: Vec<_> = (0..tiles.len())
            .map(|t| (tiles.kind[t], tiles.rot[t], tiles.mirror[t], std::array::from_fn(|k| tiles.coef[4 * t + k])))
            .collect();
        out.sort();
        out
    }

    #[test]
    fn a_flat_piece_is_off_the_model_by_no_more_than_its_sag() {
        // A bowl and a saddle, their frames stretched and turned: an equilateral triangle a unit wide, its corners on
        // the model, flat between, is off it at its middle by piece_sag() (the bowl's: exactly), and no triangle
        // or point in it by more
        let model = |frame: [V3; 2], curve: [V3; 3]| RungFace {
            face: 0,
            place: [0.0; 3],
            about: [0.0; 2],
            base: [0.0; 3],
            frame,
            curve,
            bend: 0.0,
            drift: 0.0,
            exact: false,
            fit: None,
            sides: None,
            corners: Vec::new(),
            rows: Vec::new(),
        };
        let off = |face: &RungFace, corners: [[f64; 2]; 3], l: [f64; 3]| -> f64 {
            let p = [0, 1].map(|a| (0..3).map(|i| l[i] * corners[i][a]).sum::<f64>());
            let flat: V3 = std::array::from_fn(|k| (0..3).map(|i| l[i] * face.surface_at(corners[i])[k]).sum::<f64>());
            let on = face.surface_at(p);
            let [ex, ey] = face.frame;
            let n = [ex[1] * ey[2] - ex[2] * ey[1], ex[2] * ey[0] - ex[0] * ey[2], ex[0] * ey[1] - ex[1] * ey[0]];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            ((0..3).map(|k| (flat[k] - on[k]) * n[k]).sum::<f64>() / length).abs()
        };
        let bowl = model([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], [[0.0, 0.0, 2.0], [0.0; 3], [0.0, 0.0, 2.0]]);
        let h = 3f64.sqrt() / 2.0;
        let equilateral = [[0.0, 0.0], [1.0, 0.0], [0.5, h]];
        assert!((off(&bowl, equilateral, [1.0 / 3.0; 3]) - bowl.piece_sag()).abs() < 1e-12, "the bowl's at the middle");
        let saddle =
            model([[2.0, 0.3, 0.1], [-0.4, 1.5, 0.2]], [[0.3, -0.2, 1.7], [0.1, 0.4, -0.6], [-0.2, 0.1, -2.3]]);
        let mut seed = 7u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        for face in [&bowl, &saddle] {
            for _ in 0..2000 {
                let corners = [[next(), next()], [next(), next()], [next(), next()]]
                    .map(|c| [4.0 * c[0] - 2.0, 4.0 * c[1] - 2.0]);
                let width = (0..3)
                    .map(|i| (corners[i][0] - corners[(i + 1) % 3][0]).hypot(corners[i][1] - corners[(i + 1) % 3][1]))
                    .fold(0.0, f64::max);
                let (a, b) = (next(), next());
                let l = if a + b <= 1.0 { [a, b, 1.0 - a - b] } else { [1.0 - a, 1.0 - b, a + b - 1.0] };
                assert!(
                    off(face, corners, l) <= face.piece_sag() * width * width * (1.0 + 1e-9),
                    "a piece off by more than its sag"
                );
            }
        }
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
        let mut face = RungFace {
            face: 0,
            place: [0.0; 3],
            about: [0.0; 2],
            base: [0.0; 3],
            frame,
            curve: [[0.0; 3]; 3],
            bend,
            drift: 0.0,
            exact: false,
            fit: None,
            sides: far_sides,
            corners: Vec::new(),
            rows: Vec::new(),
        };
        let placed = keep::Placed { place: [0.0; 3], uv: [u0, v0], rest: [0.0; 2] };
        let source = Source { chart: &chart, skew: (ex, ey), root: placed, scale, small, unit: small.into() };
        let root = chart.points(&[0], &[u0], &[v0]).unwrap()[0];
        let truth = |x: f64, y: f64| -> V3 {
            let p = chart.points(&[0], &[u0 + small * (x - y * ex / ey)], &[v0 + small * y / ey]).unwrap()[0];
            std::array::from_fn(|k| scale / small * (p[k] - root[k]))
        };
        let apart = |a: V3, b: V3| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        fit_face(&source, &mut face, [20.0, 10.0], 8.0, f64::INFINITY).unwrap();
        // (its curve made wrong and its stray so measured: the model off away from where it's anchored)
        let wrong = [[0.0, 0.0, 0.5], [0.0, 0.0, 0.0], [0.0, 0.0, 0.5]];
        face.curve = wrong;
        let fit = Fit { stray: 0.5 * 0.5 * 144.0, ..face.fit.unwrap() };
        face.fit = Some(fit);
        // The foot 2 on, within the fit's reach: off there by some 1 (0.5 x 2^2 / 2), 0.25 at the most allowed: anchored
        let moved = [22.0, 10.0];
        assert!(apart(face.surface_at(moved), truth(22.0, 10.0)) > 0.5);
        fit_face(&source, &mut face, moved, 8.0, 0.25).unwrap();
        assert_eq!(face.about, moved);
        assert!(apart(face.surface_at(moved), truth(22.0, 10.0)) < 1e-9);
        assert_eq!(face.curve, wrong, "the fit's curve kept");
        assert_eq!(face.fit.unwrap().about, fit.about, "the fit as it was");
        // A step on, within what the foot may be off by: as it was
        fit_face(&source, &mut face, [22.01, 10.0], 8.0, 0.25).unwrap();
        assert_eq!(face.about, moved);
        // Not cut to its face: anchored at the foot with the surface's curve there, the whole model the surface's
        face.sides = None;
        face.curve = wrong;
        let foot = [26.0, 13.0];
        fit_face(&source, &mut face, foot, 8.0, 0.25).unwrap();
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
        let mut face = RungFace {
            face: 0,
            place,
            about: [0.0; 2],
            base: [0.0; 3],
            frame,
            curve,
            bend: 0.0,
            drift: 0.0,
            exact: false,
            fit: None,
            sides: None,
            corners: Vec::new(),
            rows: Vec::new(),
        };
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
        let mut face = RungFace {
            face: 0,
            place: [0.0; 3],
            about: [0.0; 2],
            base: [0.0; 3],
            frame,
            curve: [[0.0; 3]; 3],
            bend,
            drift: 0.0,
            exact: false,
            fit: None,
            sides: far_sides,
            corners: Vec::new(),
            rows: Vec::new(),
        };
        let placed = keep::Placed { place: [0.0; 3], uv: [u0, v0], rest: [0.0; 2] };
        let source = Source { chart: &chart, skew: (ex, ey), root: placed, scale, small, unit: small.into() };
        let root = chart.points(&[0], &[u0], &[v0]).unwrap()[0];
        let truth = |x: f64, y: f64| -> V3 {
            let p = chart.points(&[0], &[u0 + small * (x - y * ex / ey)], &[v0 + small * y / ey]).unwrap()[0];
            std::array::from_fn(|k| scale / small * (p[k] - root[k]))
        };
        let apart = |a: V3, b: V3| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        let stray = fit_face(&source, &mut face, [20.0, 10.0], 8.0, f64::INFINITY).unwrap();
        assert!(stray < 1e-9, "a bilinear face strays {stray} from its model");
        assert_eq!(face.about, [20.0, 10.0]);
        for (x, y) in [(20.0, 10.0), (26.0, 13.0), (14.0, 2.0), (30.0, 20.0)] {
            assert!(apart(face.surface_at([x, y]), truth(x, y)) < 1e-9, "({x}, {y})");
            let back = from_root(&face, truth(x, y));
            assert!((back[0] - x).abs() < 1e-7 && (back[1] - y).abs() < 1e-7, "({x}, {y}) found at {back:?}");
        }
        // (kept: the foot 3 on, reach 8, within the fit's 12; taken again 10 on)
        fit_face(&source, &mut face, [23.0, 10.0], 8.0, f64::INFINITY).unwrap();
        assert_eq!(face.about, [20.0, 10.0]);
        fit_face(&source, &mut face, [30.0, 10.0], 8.0, f64::INFINITY).unwrap();
        assert_eq!(face.about, [30.0, 10.0]);
        // Not cut to its face: its root's bend, its model as it was
        face.sides = None;
        let kept = (face.about, face.curve);
        let stray = fit_face(&source, &mut face, [60.0, 10.0], 8.0, f64::INFINITY).unwrap();
        assert_eq!((face.about, face.curve), kept);
        assert!((stray - face.bend * 64.0).abs() < 1e-12);
        // A face cut at its sides: fitted at the point of it nearest the foot, the ring on the face
        face.sides = Some(vec![([1.0, 0.0], 25.0), ([0.0, 1.0], 25.0), ([-1.0, 0.0], 0.0), ([0.0, -1.0], 0.0)]);
        face.fit = None;
        fit_face(&source, &mut face, [40.0, 10.0], 8.0, f64::INFINITY).unwrap();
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
        let face = RungFace {
            face: 0,
            place: [0.0; 3],
            about: [0.0; 2],
            base: [0.0; 3],
            frame,
            curve,
            bend,
            drift: 0.0,
            exact: true,
            fit: None,
            sides: None,
            corners: Vec::new(),
            rows: Vec::new(),
        };
        let root = chart.points(&[0], &[u0], &[v0]).unwrap()[0];
        for (x, y) in [(0.0, 0.0), (3.0, -2.0), (-20.0, 15.0), (40.0, 30.0), (-35.0, -5.0)] {
            let (u, v) = (u0 + small * (x - y * ex / ey), v0 + small * y / ey);
            let p = chart.points(&[0], &[u], &[v]).unwrap()[0];
            let want: V3 = std::array::from_fn(|k| scale / small * (p[k] - root[k]));
            let got = face.surface_at([x, y]);
            let off = (0..3).map(|k| (got[k] - want[k]).abs()).fold(0.0, f64::max);
            assert!(
                off <= 1e-9 * (1.0 + want.iter().fold(0.0f64, |m, w| m.max(w.abs()))),
                "({x}, {y}): {got:?} for {want:?}"
            );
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
            let corners: Vec<[f64; 2]> = bars.corners[at..at + size]
                .iter()
                .map(|c| [turn[0][0] * c[0] + turn[0][1] * c[1], turn[1][0] * c[0] + turn[1][1] * c[1]])
                .collect();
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
                let lengths: Vec<f64> = (0..size)
                    .map(|k| {
                        (corners[(k + 1) % size][0] - corners[k][0]).hypot(corners[(k + 1) % size][1] - corners[k][1])
                    })
                    .collect();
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
            let Some((outlined, _cores)) = crate::motif::rule_motifs(&rule, style, 0.007, 0.25) else {
                panic!("{} has no {style} motif", rule.name)
            };
            let motif: Vec<LevelBars> = (0..rule.kinds)
                .flat_map(|kind| [false, true].map(|mirror| outlined.kinds[kind].level(kind as i64, mirror)))
                .collect();
            for kind in 0..rule.kinds {
                for mirror in [false, true] {
                    let unturned =
                        super_bars(&rule, &motif, &descendants(&rule, kind, 0, mirror, j).unwrap(), [0.0, 0.0]);
                    // (Darb-i Imam's at three turns: its supertiles are ten thousand bars each)
                    let turns: Vec<u8> =
                        if rule.name == "darb_imam" { vec![1, 3, 7] } else { (0..rule.n as u8).collect() };
                    for rot in turns {
                        let turned =
                            super_bars(&rule, &motif, &descendants(&rule, kind, rot, mirror, j).unwrap(), [0.0, 0.0]);
                        // (points over the supertile, a hundred-thousandth of a unit off any lattice: a polygon's side is
                        // never on one)
                        let r = unturned.radius;
                        let points: Vec<[f64; 2]> = (0..40)
                            .flat_map(|i| {
                                (0..40).map(move |k| {
                                    [
                                        -r + 2.0 * r * (i as f64 + 0.50001) / 40.0,
                                        -r + 2.0 * r * (k as f64 + 0.50003) / 40.0,
                                    ]
                                })
                            })
                            .collect();
                        let identity = [[1.0, 0.0], [0.0, 1.0]];
                        let (here, there) = (
                            covering(&turned, identity, &points),
                            covering(&unturned, rule.orient[rot as usize][0], &points),
                        );
                        let undecided = |codes: &Vec<i8>| codes.contains(&-1);
                        let differ = (0..points.len())
                            .filter(|&i| !undecided(&here[i]) && !undecided(&there[i]) && here[i] != there[i])
                            .count();
                        assert_eq!(
                            differ,
                            0,
                            "{} kind {kind} turned {rot} mirrored {mirror}: {differ} of {} points",
                            rule.name,
                            points.len()
                        );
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
        let motif: Vec<LevelBars> = (0..rule.kinds)
            .flat_map(|kind| [false, true].map(|mirror| outlined.kinds[kind].level(kind as i64, mirror)))
            .collect();
        let tiles = descendants(&rule, 1, 0, false, 2).unwrap();
        let bars = super_bars(&rule, &motif, &tiles, [0.0, 0.0]);
        let per = |kind: i8, mirror: bool| {
            motif
                .iter()
                .find(|b| b.kind == kind as i64 && b.mirror == mirror)
                .unwrap()
                .counts
                .iter()
                .filter(|&&c| c >= 3)
                .count()
        };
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
