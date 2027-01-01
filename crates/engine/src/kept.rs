//! A substitution map's level as it's kept between builds, as much of it as is whole numbers: its tiles near where the
//! drone was ([`crate::level::Tiles`]), each face's root (an exact ring point of the level, the same point at every
//! level below: LAMBDA times its coefficients), and each tile's place from its face's root as floats (`rel`: what
//! [`crate::keep::keep_near`] and the bars' builds take).
//!
//! Level 0 is the faces' own tiles ([`Kept::zero`]); each level below is its parent's tiles' children ([`Kept::below`],
//! level_below()); a build trims a level to the rows it keeps ([`Kept::take`]) and gives a face whose tiles'
//! coefficients have grown a new root among them ([`Kept::reroot`]).
//!
//! What a build takes of a level beyond its tiles is here too: each tile's face's root placed on the map
//! ([`Kept::face_params`]) and, on a map whose tiles are cut to their faces, the face's sides from that root
//! ([`Kept::face_sides`]). A level kept loops ago is the same tiles in today's map ([`Kept::rebased`]), and says how
//! far it covers there ([`Kept::placed_at`], [`Kept::covers`]). A copy shares its tiles until one of the two is
//! trimmed or re-rooted, and with them the grid the giant levels' tint finds a point's tiles by ([`Kept::index`]).
//!
//! The roots, tiles and re-rooting are whole numbers, the add-on's to the last digit (which tile a face is re-rooted
//! at too). The places are the coefficients times the ring's basis, summed in numpy's order ([`places`]): the
//! add-on's to the bit in all but about 1 of 5,000 (its numpy hands that product to a BLAS, whose kernel sums a few
//! rows another way).

use crate::chart::{Chart, V3};
use crate::faces::Faces;
use crate::inside;
use crate::keep::{self, Center, Root};
use crate::level::{BadTiles, Tiles, children_listed};
use crate::mesh::Mesh;
use crate::numbers::Element;
use crate::rule::{Rule, Tile};
use crate::settle::py_dist;
use crate::smooth::Stop;
use dashu::integer::IBig;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

/// A kept level re-roots a face once one of its tiles' coefficients is this big (a root stays where it is as levels
/// split, so the tiles near the drone get further from it in their own units, by the loop factor a level)
pub const COEF_LIMIT: i64 = 1 << 40;
/// ... and on a chart with the vertex fix (the game's), whose tiles by a corner of few faces are far smaller than their
/// units: placed from a root a whole face off, ten billion units, those of level 11 by a corner of three came out all
/// at one place, and the level left them out
const COEF_LIMIT_FIXED: i64 = 1 << 20;

/// What a tile is in any world, from any roots: its face, its place in the ring (its root's plus its own from it), its
/// kind, turn and mirroring (Kept::identity_of())
pub type Identity = (i64, Element, i8, i8, bool);

/// A level's tiles near where the drone was: level `d` of the world `world` (its text), round `center` out to
/// `window` (that world's map units; 0 until [`crate::keep::keep_near`] says how far the tiles kept cover), a level
/// unit `scale` map units. A clone is a level of its own (a build trims and re-roots what it's given) that shares
/// the tiles' arrays until one of the two changes them: a giant level's tens of thousands are copied only then.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub d: i64,
    pub world: String,
    pub center: V3,
    pub window: f64,
    pub scale: f64,
    /// Whether it was cut for less than was asked, as much as a level may hold (by a corner of few faces:
    /// [`crate::levels::cut_levels`]): cut again it would cover no more ([`Kept::covers`])
    pub full: bool,
    pub roots: BTreeMap<i64, Root>,
    pub tiles: Arc<Tiles>,
    /// Each tile's place from its face's root (level units)
    pub rel: Arc<Vec<[f64; 2]>>,
    /// The tiles as the giant levels' tint reads them, made when first asked for ([`Kept::index`])
    indexed: Shared,
}

/// A level's tiles as [`inside::bar_indexed`] takes them (its arrays' types, the rule's tables flat) with their grid
/// by face: made once for a level's tiles and shared by every copy that still has those tiles
pub struct Indexed {
    pub face: Vec<i64>,
    pub rel: Vec<f64>,
    pub rot: Vec<i64>,
    pub mirror: Vec<i64>,
    pub kind: Vec<i64>,
    pub orient: Vec<f64>,
    pub middles: Vec<f64>,
    pub radii: Vec<f64>,
    pub reach: f64,
    pub index: inside::Index,
}

impl Indexed {
    /// The tiles, borrowed
    pub fn tiles(&self) -> inside::Tiles<'_> {
        inside::Tiles { face: &self.face, rel: &self.rel, rot: &self.rot, mirror: &self.mirror, kind: &self.kind }
    }

    /// The rule's tables, borrowed, with the kinds an ask goes through in order
    pub fn rule<'a>(&'a self, kinds: &'a [i64]) -> inside::Rule<'a> {
        inside::Rule { orient: &self.orient, middles: &self.middles, radii: &self.radii, kinds, reach: self.reach }
    }
}

/// What copies of a level share beside its tiles: no part of what the level is (two levels of the same tiles are
/// equal whichever has been asked for its grid)
#[derive(Clone, Default)]
struct Shared(Arc<OnceLock<Arc<Indexed>>>);

impl PartialEq for Shared {
    fn eq(&self, _other: &Shared) -> bool {
        true
    }
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.get().is_some() { "indexed" } else { "not indexed" })
    }
}

/// Each tile's face's root as placed on the map ([`Kept::face_params`]): its map place (three numbers a tile) and
/// its face's (u, v) there with what it's past those floats, as [`crate::bars::Tiles`] takes them
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Params {
    pub place: Vec<f64>,
    pub ur: Vec<f64>,
    pub vr: Vec<f64>,
    pub rest: Vec<[f64; 2]>,
}

/// The world a level is made in: its text, its levels (the add-on's world.n) and rho
#[derive(Debug, Clone, Copy)]
pub struct In<'a> {
    pub text: &'a str,
    pub levels: i64,
    pub rho: f64,
}

/// Each tile's place from its face's root as floats: its four coefficients times the ring's basis powers' x and y,
/// summed as two interleaved fused pairs (the even terms, then the odd, added). That is the order of the add-on's
/// numpy matrix product on the macOS its vectors are recorded on (found, not guessed: every place of a recorded
/// level is the same to the last bit), and the engine's only one: a Darb-i Imam bar lies along its face's side to
/// the last digit, and whether its clip keeps a corner twice there is decided by those last bits. Shared by the
/// kept levels and the bars' builds ([`crate::sub_floor`]).
pub fn places(rule: &Rule, coef: &[i64]) -> Vec<[f64; 2]> {
    let dot = |c: &[i64], basis: &[f64; 4]| {
        let even = (c[2] as f64).mul_add(basis[2], c[0] as f64 * basis[0]);
        let odd = (c[3] as f64).mul_add(basis[3], c[1] as f64 * basis[1]);
        even + odd
    };
    coef.chunks_exact(4).map(|c| [dot(c, &rule.basis_x), dot(c, &rule.basis_y)]).collect()
}

impl Kept {
    /// A level of no tiles yet
    fn empty(rule: &Rule, d: i64, world: &In, center: V3) -> Kept {
        Kept {
            d,
            world: world.text.to_owned(),
            center,
            window: 0.0,
            scale: world.rho * rule.shrink_float(d, world.levels),
            full: false,
            roots: BTreeMap::new(),
            tiles: Arc::default(),
            rel: Arc::default(),
            indexed: Shared::default(),
        }
    }

    /// A level from its parts (a host's own, a test's): [`Kept::zero`] and [`Kept::below`] make the map's
    #[allow(clippy::too_many_arguments)]
    pub fn of(
        d: i64,
        world: &str,
        center: V3,
        window: f64,
        scale: f64,
        roots: BTreeMap<i64, Root>,
        tiles: Tiles,
        rel: Vec<[f64; 2]>,
    ) -> Kept {
        Kept {
            d,
            world: world.to_owned(),
            center,
            window,
            scale,
            full: false,
            roots,
            tiles: Arc::new(tiles),
            rel: Arc::new(rel),
            indexed: Shared::default(),
        }
    }

    fn set_tiles(&mut self, rule: &Rule, tiles: Tiles) {
        self.rel = Arc::new(places(rule, &tiles.coef));
        self.tiles = Arc::new(tiles);
        self.indexed = Shared::default();
    }

    /// Level 0: the tiles of the faces `near` (`faces[f]`: face f's level 0 tiles, in its own ideal frame), in that
    /// order. Each face's root is its first tile's place; `on_face` (a curved chart's), its corner 0, its own
    /// frame's origin, always on the face: a girih tile's place is often a face or more off its pieces, and a point
    /// off its face is the surface's beyond its sides, which round a cone corner is two places.
    pub fn zero(
        rule: &Rule,
        world: &In,
        center: V3,
        faces: &[Vec<Tile>],
        near: &[i64],
        on_face: bool,
    ) -> Result<Kept, BadTiles> {
        let mut level = Kept::empty(rule, 0, world, center);
        let mut tiles = Tiles::default();
        for &f in near {
            let Some(own) = usize::try_from(f).ok().and_then(|f| faces.get(f)) else {
                return Err(BadTiles(format!("face {f} of {}", faces.len())));
            };
            let Some(first) = own.first() else { return Err(BadTiles(format!("face {f} has no tiles"))) };
            let root = if on_face { [IBig::ZERO, IBig::ZERO, IBig::ZERO, IBig::ZERO] } else { first.tau.clone() };
            for tile in own {
                let from = rule.ring.sub(&tile.tau, &root);
                let mut coef = [0i64; 4];
                for (c, x) in coef.iter_mut().zip(&from) {
                    *c = i64::try_from(x)
                        .map_err(|_| BadTiles(format!("face {f}'s tiles are too far from its root")))?;
                }
                tiles.face.push(f);
                tiles.kind.push(tile.kind as i8);
                tiles.rot.push(tile.rot as i8);
                tiles.mirror.push(tile.mirror);
                tiles.coef.extend_from_slice(&coef);
            }
            level.roots.insert(f, Root { tau: root, placed: None });
        }
        tiles.validate(rule)?;
        level.set_tiles(rule, tiles);
        Ok(level)
    }

    /// The next level, in a world (this level's, or one it's been placed in): every tile's children, each once
    /// ([`children`]), and the roots LAMBDA times this level's (the same points), not placed yet
    pub fn below(&self, rule: &Rule, world: &In, center: V3) -> Result<Kept, BadTiles> {
        self.below_listed(rule, world, center).map(|(level, _)| level)
    }

    /// [`Kept::below`], and the row of this level each child is listed under ([`children_listed`])
    pub fn below_listed(&self, rule: &Rule, world: &In, center: V3) -> Result<(Kept, Vec<u32>), BadTiles> {
        let (tiles, listed) = children_listed(rule, &self.tiles)?;
        let mut level = self.below_empty(rule, world, center);
        level.set_tiles(rule, tiles);
        Ok((level, listed))
    }

    /// [`Kept::below`] with no tiles yet (its tiles given after: [`Kept::with_tiles`])
    pub fn below_empty(&self, rule: &Rule, world: &In, center: V3) -> Kept {
        let mut level = Kept::empty(rule, self.d + 1, world, center);
        level.roots = self
            .roots
            .iter()
            .map(|(&f, root)| (f, Root { tau: rule.ring.mul(&rule.lambda, &root.tau), placed: None }))
            .collect();
        level
    }

    /// The roots of a level just split from `parent` in its world ([`Kept::below`]) are where their parent's are: placed
    /// there, those the parent has placed. Placed again, each exactly, every level of a cut waited for the trees of a
    /// smooth chart its faces' roots need, and was split anew for each.
    pub(crate) fn placed_as(&mut self, parent: &Kept) {
        for (f, root) in &mut self.roots {
            root.placed = parent.roots.get(f).and_then(|parent| parent.placed);
        }
    }

    /// This level (its world, middle, window and roots) with the tiles `tiles` in place of its own
    pub fn with_tiles(&self, rule: &Rule, tiles: Tiles) -> Kept {
        let mut level = Kept { tiles: Arc::default(), rel: Arc::default(), indexed: Shared::default(), ..self.clone() };
        level.set_tiles(rule, tiles);
        level
    }

    /// Only the tiles `rows`, in that order (the roots stay: the caller drops those of faces with no tile left
    /// once it's done)
    pub fn take(&mut self, rows: &[usize]) -> Result<(), BadTiles> {
        let n = self.tiles.len();
        if let Some(bad) = rows.iter().find(|&&t| t >= n) {
            return Err(BadTiles(format!("tile {bad} of {n}")));
        }
        // (every tile in its order: the same level, and what its copies share stays shared)
        if rows.len() == n && rows.iter().enumerate().all(|(at, &r)| at == r) {
            return Ok(());
        }
        self.tiles = Arc::new(self.tiles.rows(rows));
        self.rel = Arc::new(rows.iter().map(|&r| self.rel[r]).collect());
        self.indexed = Shared::default();
        Ok(())
    }

    /// Keep the tiles whose pieces come within `window` (map units) of the point below (`center`; deep down also
    /// `seen`, the point as each face near it sees it: [`crate::centers::Centers::seen`]), as [`keep::keep_near`] picks
    /// them: the level is round `center` then and covers what the tiles kept do, the roots of faces left without tiles
    /// go, and faces whose coefficients have grown are re-rooted. A level none of whose tiles was its own (a rule whose
    /// tiles are cut to their faces) is left empty where it was. A smooth chart may stop at what it needs given: the
    /// level is as it was then, but for the roots placed so far, and the call is made again.
    #[allow(clippy::too_many_arguments)]
    pub fn keep_near(
        &mut self,
        rule: &Rule,
        chart: &Chart,
        mesh: Option<&Mesh>,
        faces: &Faces,
        world: &keep::World,
        seen: &BTreeMap<i64, Center>,
        window: f64,
        center: V3,
    ) -> Result<(), Stop> {
        self.keep_near_placing(rule, chart, mesh, faces, world, seen, window, center, None).map(|_| ())
    }

    /// [`Kept::keep_near`] with its tiles' places given or handed back ([`keep::keep_near_placing`]: each tile's as
    /// the level's rows were before it's cut, NaN where not placed), and which of those rows it kept, in order
    #[allow(clippy::too_many_arguments)]
    pub fn keep_near_placing(
        &mut self,
        rule: &Rule,
        chart: &Chart,
        mesh: Option<&Mesh>,
        faces: &Faces,
        world: &keep::World,
        seen: &BTreeMap<i64, Center>,
        window: f64,
        center: V3,
        given: Option<&[V3]>,
    ) -> Result<(Vec<usize>, Option<Vec<V3>>), Stop> {
        let mut level = keep::Level {
            d: self.d,
            scale: self.scale,
            tiles: &self.tiles,
            rel: &self.rel,
            roots: std::mem::take(&mut self.roots),
        };
        let found =
            keep::keep_near_placing(rule, chart, mesh, &faces.frames, world, &mut level, seen, window, center, given);
        self.roots = level.roots;
        let (found, places) = found?;
        let fixed = mesh.is_some() && keep::fixes_corners(chart);
        self.keep_found(rule, &found, center, if fixed { COEF_LIMIT_FIXED } else { COEF_LIMIT })?;
        Ok((found.rows, places))
    }

    /// [`Kept::keep_near`] by floats in a deep world, for a level they can tell there ([`keep::keep_near_by_floats`])
    pub(crate) fn keep_near_by_floats(
        &mut self,
        rule: &Rule,
        chart: &Chart,
        mesh: &Mesh,
        faces: &Faces,
        world: &keep::World,
        window: f64,
        center: V3,
    ) -> Result<(), Stop> {
        let mut level = keep::Level {
            d: self.d,
            scale: self.scale,
            tiles: &self.tiles,
            rel: &self.rel,
            roots: std::mem::take(&mut self.roots),
        };
        let found = keep::keep_near_by_floats(rule, chart, mesh, &faces.frames, world, &mut level, window, center);
        self.roots = level.roots;
        self.keep_found(rule, &found?, center, if keep::fixes_corners(chart) { COEF_LIMIT_FIXED } else { COEF_LIMIT })
    }

    /// Only the tiles found near `center` kept, as [`Kept::keep_near`] says
    fn keep_found(&mut self, rule: &Rule, found: &keep::Kept, center: V3, limit: i64) -> Result<(), Stop> {
        self.take(&found.rows).map_err(|error| Stop::Bad(error.0))?;
        if found.none_its_own {
            self.window = 0.0;
            return Ok(());
        }
        self.center = center;
        let faces: BTreeSet<i64> = self.tiles.face.iter().copied().collect();
        self.roots.retain(|f, _| faces.contains(f));
        self.window = found.window;
        self.reroot(rule, limit);
        Ok(())
    }

    /// Keep only the tiles in any of the discs over the faces ([`keep::keep_discs`]): the level says no more of where it
    /// is or how far it covers than it did
    pub(crate) fn keep_discs(
        &mut self,
        rule: &Rule,
        chart: &Chart,
        faces: &Faces,
        world: &keep::World,
        discs: &[keep::Round],
        whole: &dyn Fn(i64, bool) -> bool,
    ) -> Result<(), Stop> {
        let level = keep::Level {
            d: self.d,
            scale: self.scale,
            tiles: &self.tiles,
            rel: &self.rel,
            roots: std::mem::take(&mut self.roots),
        };
        let found = keep::keep_discs(rule, chart, &faces.frames, world, &level, discs, whole);
        self.roots = level.roots;
        self.take(&found?).map_err(|error| Stop::Bad(error.0))
    }

    /// Each tile placed at its middle, and how far what lies within `out` level units of it on its face reaches on the
    /// chart ([`keep::tile_reaches`]: where floats hold the world)
    pub fn tile_reaches(
        &mut self,
        rule: &Rule,
        chart: &Chart,
        faces: &Faces,
        world: &keep::World,
        out: &[f64],
    ) -> Result<Vec<keep::Ring>, Stop> {
        let mut level = keep::Level {
            d: self.d,
            scale: self.scale,
            tiles: &self.tiles,
            rel: &self.rel,
            roots: std::mem::take(&mut self.roots),
        };
        let found = keep::tile_reaches(rule, chart, &faces.frames, world, &mut level, out);
        self.roots = level.roots;
        found
    }

    /// Faces whose tiles have a coefficient as big as `limit` get the tile nearest their tiles' middle as their
    /// root (its place added to the root, taken from every tile of the face), their root to be placed again. The
    /// middle is the mean of the tiles' places, each coordinate summed in the tiles' order, and the nearest the
    /// first of the least distances, as numpy's mean and argmin have them: which tile it is decides every
    /// coefficient after.
    pub fn reroot(&mut self, rule: &Rule, limit: i64) {
        // (each face's rows by one walk of the tiles: near the top level 0 has a tile on each of a mesh's faces, and a walk
        // a face was most of its cut)
        let mut by_face: BTreeMap<i64, Vec<usize>> = self.roots.keys().map(|&f| (f, Vec::new())).collect();
        for (t, f) in self.tiles.face.iter().enumerate() {
            if let Some(rows) = by_face.get_mut(f) {
                rows.push(t);
            }
        }
        let mut moved_any = false;
        for (f, rows) in by_face {
            let most =
                rows.iter().flat_map(|&t| self.tiles.coef[4 * t..4 * t + 4].iter()).map(|c| c.unsigned_abs()).max();
            if !most.is_some_and(|most| most >= limit.unsigned_abs()) {
                continue;
            }
            let count = rows.len() as f64;
            let sum =
                rows.iter().fold([0.0, 0.0], |sum: [f64; 2], &t| [sum[0] + self.rel[t][0], sum[1] + self.rel[t][1]]);
            let mean = [sum[0] / count, sum[1] / count];
            let mut middle = rows[0];
            let mut least = f64::INFINITY;
            for &t in &rows {
                let (x, y) = (self.rel[t][0] - mean[0], self.rel[t][1] - mean[1]);
                let off = (x * x + y * y).sqrt();
                if off < least {
                    (middle, least) = (t, off);
                }
            }
            let shift: [i64; 4] = std::array::from_fn(|k| self.tiles.coef[4 * middle + k]);
            let root = self.roots.get_mut(&f).expect("a face of the roots");
            let moved: Element = std::array::from_fn(|k| IBig::from(shift[k]));
            *root = Root { tau: rule.ring.add(&root.tau, &moved), placed: None };
            // (the level's own arrays from here on: what it was copied from keeps its roots and coefficients)
            let coef = &mut Arc::make_mut(&mut self.tiles).coef;
            for &t in &rows {
                for k in 0..4 {
                    coef[4 * t + k] -= shift[k];
                }
            }
            // Its tiles' places from the new root (the other faces' are as they were: each face's rows are its own)
            let own: Vec<i64> = rows.iter().flat_map(|&t| coef[4 * t..4 * t + 4].iter().copied()).collect();
            let rel = Arc::make_mut(&mut self.rel);
            for (&t, place) in rows.iter().zip(places(rule, &own)) {
                rel[t] = place;
            }
            moved_any = true;
        }
        if moved_any {
            // (the grid the tint finds tiles by is of their places from the old roots)
            self.indexed = Shared::default();
        }
    }

    /// The roots of faces `fs` placed on the map, those that aren't yet (in float64 from the mesh's own coordinates
    /// shallow, exactly from the anchor deep down, some milliseconds a face on a big mesh). A smooth chart may stop at
    /// what it needs given: the roots placed so far stay placed, and the call is made again.
    pub fn place_roots(
        &mut self,
        rule: &Rule,
        chart: &Chart,
        faces: &Faces,
        world: &keep::World,
        fs: &[i64],
    ) -> Result<(), Stop> {
        let frames = &faces.frames;
        let known =
            chart.len().min(frames.ev_x.len()).min(frames.ev_y.len()).min(frames.q_ev_x.len()).min(frames.q_ev_y.len());
        if let Some(bad) = fs.iter().find(|&&f| f < 0 || f as usize >= known) {
            return Err(Stop::Bad(format!("face {bad} of {known}")));
        }
        let ctx = keep::Ctx::new(rule, chart, frames, world, self.d);
        let mut level = keep::Level {
            d: self.d,
            scale: self.scale,
            tiles: &self.tiles,
            rel: &self.rel,
            roots: std::mem::take(&mut self.roots),
        };
        let mut placed = Vec::new();
        let found = fs.iter().try_for_each(|&f| ctx.place_root(&mut level, f, &mut placed).map(drop));
        self.roots = level.roots;
        found
    }

    /// Each tile's face's root's map place and (u, v): the roots of the tiles' faces placed first, those that aren't
    /// ([`Kept::place_roots`]), in the faces' order. The roots keep their places, so asking again is a walk of the
    /// tiles.
    pub fn face_params(
        &mut self,
        rule: &Rule,
        chart: &Chart,
        faces: &Faces,
        world: &keep::World,
    ) -> Result<Params, Stop> {
        let mut fs = self.tiles.face.clone();
        fs.sort_unstable();
        fs.dedup();
        if let Some(lost) = fs.iter().find(|f| !self.roots.contains_key(f)) {
            return Err(Stop::Bad(format!("no root for face {lost}")));
        }
        self.place_roots(rule, chart, faces, world, &fs)?;
        let count = self.tiles.len();
        let mut params = Params {
            place: Vec::with_capacity(3 * count),
            ur: Vec::with_capacity(count),
            vr: Vec::with_capacity(count),
            rest: Vec::with_capacity(count),
        };
        for f in &self.tiles.face {
            let root = self.roots[f].placed.expect("a root just placed");
            params.place.extend_from_slice(&root.place);
            params.ur.push(root.uv[0]);
            params.vr.push(root.uv[1]);
            params.rest.push(root.rest);
        }
        Ok(params)
    }

    /// On a map whose tiles are cut to their faces: each tile's face's sides as half planes in the level's units from
    /// the face's root: four outward unit normals (eight numbers a tile) and four offsets, a point p inside its face
    /// normal . p <= offset on all four (a triangle's third side twice), as [`crate::bars::Tiles::sides`] takes them.
    /// Each face's are worked out once ([`keep::side_offsets`]: exactly once its corners are big).
    pub fn face_sides(&self, rule: &Rule, faces: &Faces) -> Result<(Vec<f64>, Vec<f64>), Stop> {
        let frames = &faces.frames;
        let mut fs = self.tiles.face.clone();
        fs.sort_unstable();
        fs.dedup();
        let mut roots = Vec::with_capacity(fs.len());
        for &f in &fs {
            if f < 0 || f as usize >= frames.side_normals.len().min(frames.side_lengths.len()) {
                return Err(Stop::Bad(format!("no sides for face {f}")));
            }
            let root = self.roots.get(&f).ok_or_else(|| Stop::Bad(format!("no root for face {f}")))?;
            roots.push((f, root.tau.clone()));
        }
        let offsets = keep::side_offsets(rule, frames, self.d, &roots)?;
        let of: BTreeMap<i64, [f64; 4]> = fs.iter().copied().zip(offsets).collect();
        let count = self.tiles.len();
        let (mut normals, mut out) = (Vec::with_capacity(8 * count), Vec::with_capacity(4 * count));
        for f in &self.tiles.face {
            normals.extend(frames.side_normals[*f as usize].iter().flatten());
            out.extend_from_slice(&of[f]);
        }
        Ok((normals, out))
    }

    /// The level with its map places worked out in another world: `world`, in whose map this level's own is at `offset`
    /// and `scale` times as big ([`crate::below::World::place_of`]: where a level kept before a loop or a recenter is
    /// today). The same tiles and roots, the tiles' arrays shared and their grid with them; the roots are to be placed
    /// again.
    pub fn rebased(&self, rule: &Rule, world: &In, offset: V3, scale: f64) -> Kept {
        Kept {
            d: self.d,
            world: world.text.to_owned(),
            center: [0, 1, 2].map(|k| offset[k] + scale * self.center[k]),
            window: scale * self.window,
            scale: world.rho * rule.shrink_float(self.d, world.levels),
            full: self.full,
            roots: self.roots.iter().map(|(&f, root)| (f, Root { tau: root.tau.clone(), placed: None })).collect(),
            tiles: Arc::clone(&self.tiles),
            rel: Arc::clone(&self.rel),
            indexed: self.indexed.clone(),
        }
    }

    /// The level's tiles as they are in any world, from any roots: each one's face, place in the ring (its root's plus
    /// its own from it), kind, turn and mirroring, sorted. Two levels with the same are the same tiles, however they
    /// were cut (a rung cut again from the faces at every loop is the same 270 tiles near the top: sub_patches.rs)
    pub fn identity(&self, rule: &Rule) -> Vec<Identity> {
        let mut out: Vec<Identity> = (0..self.tiles.len()).filter_map(|r| self.identity_of(rule, r)).collect();
        out.sort_unstable();
        out
    }

    /// What tile r is, in any world (None if its face has no root here)
    pub fn identity_of(&self, rule: &Rule, r: usize) -> Option<Identity> {
        let t = &self.tiles;
        let root = self.roots.get(&t.face[r])?;
        let coef: Element = std::array::from_fn(|k| IBig::from(t.coef[4 * r + k]));
        Some((t.face[r], rule.ring.add(&root.tau, &coef), t.kind[r], t.rot[r], t.mirror[r]))
    }

    /// Whether the two levels are the same tiles (one a copy of the other, or the other's in another world, neither
    /// trimmed or re-rooted since)
    pub fn same_tiles(&self, other: &Kept) -> bool {
        Arc::ptr_eq(&self.tiles, &other.tiles)
    }

    /// Where the level is in a map its world's is at `offset` and `scale` in: its middle there, and how far its window
    /// reaches
    pub fn placed_at(&self, offset: V3, scale: f64) -> (V3, f64) {
        ([0, 1, 2].map(|k| offset[k] + scale * self.center[k]), scale * self.window)
    }

    /// Whether the level covers `window` round `center` of a map its world's is at `offset` and `scale` in (the
    /// distance is math.dist's, and a window that isn't a number covers nothing). One that's full ([`Kept::full`]) will
    /// do for any window till the center is halfway out of what it covers: cut again for each, right by a corner of
    /// three faces the same levels were cut at every question of a frame, and it never ended.
    pub fn covers(&self, offset: V3, scale: f64, center: V3, window: f64) -> bool {
        let (place, reach) = self.placed_at(offset, scale);
        let off = py_dist(place, center);
        off + window <= reach || self.full && off <= 0.5 * reach
    }

    /// The tiles as the giant levels' tint reads them, a point's looked up `reach` level units round it: made the first
    /// time and kept while the tiles are the same, by every copy of them
    pub fn index(&self, rule: &Rule, reach: f64) -> Arc<Indexed> {
        let made = self.indexed.0.get_or_init(|| {
            let orient: Vec<f64> = rule.orient.iter().flatten().flatten().flatten().copied().collect();
            let middles: Vec<f64> = rule.middles.iter().flatten().copied().collect();
            let radii = rule.radii.clone();
            let index = inside::Index::new(&inside::Rule {
                orient: &orient,
                middles: &middles,
                radii: &radii,
                kinds: &[],
                reach,
            });
            Arc::new(Indexed {
                face: self.tiles.face.clone(),
                rel: self.rel.iter().flatten().copied().collect(),
                rot: self.tiles.rot.iter().map(|&r| r as i64).collect(),
                mirror: self.tiles.mirror.iter().map(|&m| m as i64).collect(),
                kind: self.tiles.kind.iter().map(|&k| k as i64).collect(),
                orient,
                middles,
                radii,
                reach,
                index,
            })
        });
        Arc::clone(made)
    }
}
