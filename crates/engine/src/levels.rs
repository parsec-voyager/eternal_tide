//! A substitution map's kept levels (the add-on's surface_substitution State, as much of it as is its levels, with
//! kept_levels(), tiles(), kept(), want_tiles(), keep_copy() and let_go()): each level's tiles near where the drone
//! was ([`Kept`]), kept from build to build so a level is cut from the one above it once, not from the faces down
//! every time.
//!
//! A level here is never changed, only replaced (the tick and the builds' threads read them at once: each takes an
//! `Arc`). A build asks for its level's tiles ([`Levels::tiles`]): the kept level if it covers the build's window,
//! else cut from the finest kept level that does, with the levels between, each as wide as the builds asking for it
//! lately need ([`Levels::want_tiles`]: the floor's and the frames' builds share the levels). Two builds wanting a
//! level not kept yet cut it once: the second waits for the first's cut. The tick keeps the giant levels itself
//! ([`Levels::kept_levels`]: the tint reads them where it stands), and lets go of the levels finer than any drawn
//! ([`Levels::let_go`]).
//!
//! A level kept in another world (before a loop or a recenter) covers what it covered, placed in today's map
//! ([`crate::below::World::place_of`]); asked for, it's made today's ([`Kept::rebased`]) and kept as that.
//!
//! On a smooth chart any call may stop at what the chart needs given ([`Stop::Need`]): nothing is half done then,
//! and the call is made again.

use crate::below::{self, Below};
use crate::centers::{centers, unfolded};
use crate::chart::{Chart, V3};
use crate::faces::Faces;
use crate::keep::{self, Center, FLOAT_N};
use crate::kept::{In, Kept};
use crate::mesh::Mesh;
use crate::numbers::quotient;
use crate::rule::Rule;
use crate::settle::{py_max, py_min};
use crate::smooth::Stop;
use crate::tick::{Shrink, Under, surface_tile};
use dashu::integer::IBig;
use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// A level's tiles are kept for a window this much wider than wanted, plus this many of its tiles
pub const SLACK: f64 = 1.5;
pub const SLACK_TILES: f64 = 2.0;
/// [`Levels::kept_levels`] asks this many levels coarser than the finest by default
pub const KEPT_ASKED: i64 = 48;
/// A build's need of a level's tiles is widened to the other builds' needs of it asked for within this long (s), as
/// far as this many times the wider of the two
pub const NEED_TIME: f64 = 0.5;
pub const NEED_MOST: f64 = 4.0;
/// How much a face may stretch a tile beyond the level's tile edge where the drone is, for the reach of a parent's
/// children past it
pub const PAD_STRETCH: f64 = 4.0;
/// A level is trimmed before it's split only if its children would be more than this many: trimming a few is more
/// work than it saves
pub const TRIM_MIN: usize = 4000;
/// A rule's map's faces split 2 x 2 a level of its world
pub(crate) const K: i64 = 2;
/// How many pairs of worlds' places are kept
const PLACES_KEPT: usize = 256;

/// What the levels read of a map, never changed in flight: its rule, mesh, chart and the point below's search, its
/// faces as the rule sees them, each mesh vertex's tile edge (the tick's), and how many times wider than wanted a
/// level may be before it's trimmed (the host's tunable, the one its builds are due by)
pub struct Map<'a> {
    pub rule: &'a Rule,
    pub mesh: &'a Mesh,
    pub chart: &'a Chart<'a>,
    pub search: &'a below::Search,
    pub faces: &'a Faces,
    pub corner_edges: &'a [f64],
    pub overbuilt: f64,
}

/// The world a level is asked for in: its text, the world, and its levels
#[derive(Clone, Copy)]
pub struct Here<'a> {
    pub text: &'a str,
    pub world: &'a below::World,
    pub levels: i64,
}

impl Here<'_> {
    pub(crate) fn within(&self) -> In<'_> {
        In { text: self.text, levels: self.levels, rho: self.world.rho }
    }
}

/// A level's tiles handed to a build ([`Levels::tiles`]): a level of its own, to trim and re-root, and the kept
/// level it's a copy of (for [`Levels::keep_copy`])
#[derive(Debug, Clone)]
pub struct Taken {
    pub level: Kept,
    source: Arc<Kept>,
}

/// What a build needs of a level's tiles: round where, out to how far, in which world's map units
#[derive(Debug, Clone)]
struct Need {
    world: String,
    center: V3,
    window: f64,
}

#[derive(Debug, Default)]
struct Inner {
    levels: BTreeMap<i64, Arc<Kept>>,
    /// Each level's builds' needs, by engine ("floor", "parts"): the latest, and when
    needs: BTreeMap<i64, BTreeMap<String, (Need, f64)>>,
    /// The levels being cut by a build, each with its cut's number
    cutting: BTreeMap<i64, u64>,
    cuts: u64,
    /// How many cuts have ended (a build's look at the kept levels is stale once one has: [`Levels::tiles`])
    ended: u64,
    /// Where one world's map is in another's, by their texts (here, then)
    places: BTreeMap<(String, String), (V3, f64)>,
}

/// A map's kept levels (see the module's notes): shared by the tick and the builds' threads
#[derive(Debug, Default)]
pub struct Levels {
    inner: Mutex<Inner>,
    cut: Condvar,
}

/// A cut under way: its levels' marks go when it ends, however it ends, and those waiting for it are woken
struct Cutting<'a> {
    levels: &'a Levels,
    id: u64,
}

impl Drop for Cutting<'_> {
    fn drop(&mut self) {
        let mut inner = self.levels.lock();
        inner.cutting.retain(|_, id| *id != self.id);
        inner.ended += 1;
        drop(inner);
        self.levels.cut.notify_all();
    }
}

pub(crate) fn under(below: &Below) -> Under<'_> {
    Under { face: below.face, base: (&below.base.0, &below.base.1), d: below.d, height: below.height, foot: below.foot }
}

/// Level d's tile edge at a point below (map units)
fn tile(map: &Map, here: &Here, below: &Below, d: i64) -> f64 {
    surface_tile(
        map.mesh,
        map.corner_edges,
        &here.world.n,
        here.levels,
        here.world.rho,
        &under(below),
        &Shrink::Rule(map.rule),
        d,
    )
}

/// The distance of two points as numpy's norm of their difference sums it (the squares left to right)
pub(crate) fn apart(a: V3, b: V3) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// How wide a level is cut for a window wanted: SLACK times it, and SLACK_TILES of its tiles (no more than eight
/// windows: a giant level's tile is far past any window)
fn cut_window(map: &Map, here: &Here, below: &Below, d: i64, wanted: f64) -> f64 {
    wanted * SLACK + py_min(SLACK_TILES * tile(map, here, below, d), 8.0 * wanted)
}

/// Where the drone is on a smooth chart, for how far round the point below over the faces a window on the map reaches
/// ([`Near::radius`]). [`Kept::keep_near`] goes by the least and the most a face stretches a tile anywhere on it, and
/// on a smooth chart the most is 2 to 37 times what it is where the drone is, more by a corner of few faces, where
/// tiles shrink to nothing: deep down the smooth Darb torus a level kept 10 to 5,000 tiles for the 5 to 20 in its
/// window at ordinary places, and 22,000 a tenth of a face off a corner of three (seconds a cut, some on the frame's
/// thread: the game froze there). A cut takes the tiles within that radius first, and of those the ones in the window.
struct Near {
    /// The least a step of the face's ideal units moves its point where the drone is (mesh units)
    stretch: f64,
    /// How far from the nearest of its face's corners the drone is, of the face's parameters
    corner: f64,
}

/// No radius ([`Near::radius`]) past this share of a face: how much the surface stretches a tile changes over it
const NEAR_SHARE: f64 = 0.02;
/// How much wider the radius is than the window over the stretch where the drone is, for how that changes within it;
/// and by a corner, toward which a surface's steps may shrink (by one of three faces as the way to it does: w off it on
/// the map, a window of w reaches 2.4 times as far as by the steps' size there, at most)
const NEAR_SLACK: f64 = 1.25;
const CORNER_SLACK: f64 = 3.0;

impl Near {
    fn at(map: &Map, here: &Here, below: &Below) -> Result<Near, Stop> {
        let n = &here.world.n;
        let step = quotient(&IBig::ONE, n);
        let [u, v] = [(&below.base.0, below.d[0]), (&below.base.1, below.d[1])]
            .map(|(base, d)| [quotient(base, n) + d * step, quotient(&(n - base), n) - d * step]);
        // (a triangle's corners are off by u + v, 1 - u and 1 - v; a quad's by the further of its two ways)
        let corner = if map.mesh.sides(below.face) == 3 {
            (u[0] + v[0]).min(u[1]).min(v[1])
        } else {
            u[0].min(u[1]).max(v[0].min(v[1]))
        };
        Ok(Near { stretch: keep::least_stretch(map.chart, &map.faces.frames, below, n)?, corner: corner.max(0.0) })
    }

    /// A radius (level k's units) round the point below, over the faces, that every tile within `window` of it on the
    /// map comes within; None where that's not a small share of a face
    fn radius(&self, rule: &Rule, here: &Here, k: i64, window: f64) -> Option<f64> {
        let radius = window / (here.world.rho * rule.shrink_float(k, here.levels) * self.stretch);
        // (a level's window is said to be this many of its tiles at least, however little is asked)
        let radius = radius.max(keep::MIN_KEEP);
        let share = radius * rule.shrink_float(k, 0);
        let slack = if share < 0.05 * self.corner { NEAR_SLACK } else { CORNER_SLACK };
        // (a stretch of 0, right at a corner of few faces, says nothing)
        (radius.is_finite() && slack * share < NEAR_SHARE).then_some(slack * radius)
    }

    /// The discs level k is cut by, for a window: None where the stretch where the drone is doesn't tell them
    /// ([`Near::radius`])
    fn disc(&self, map: &Map, here: &Here, below: &Below, k: i64, window: f64) -> Result<Option<Disc>, Stop> {
        let rule = map.rule;
        let Some(radius) = self.radius(rule, here, k, window) else { return Ok(None) };
        // (a tile's middle is in its parent, or no further past it than the rule's reach, and the tile round that)
        let widest = rule.radii.iter().fold(0.0, |most: f64, &r| most.max(r));
        let parents = (radius + widest + rule.child_reach) / rule.loop_factor;
        let reach = keep::DISC_ACROSS * parents * rule.shrink_float(k - 1, here.levels);
        let seen = unfolded(map.mesh, map.faces, here.levels, &under(below), reach)?;
        Ok(Some(Disc { seen, parents, radius }))
    }
}

/// Discs round the point below, over the faces ([`Near::disc`]): a level's, and its parents'
struct Disc {
    /// The point below as the faces about it see it ([`unfolded`])
    seen: BTreeMap<i64, Center>,
    /// How far round it a parent is of any tile within the level's own (the level above's units)
    parents: f64,
    /// ... and the level's own (its units)
    radius: f64,
}

impl Disc {
    /// Keep only a level's tiles within `radius` of its units. Shallow, those of faces that share no corner with the
    /// one the drone is over stay, unless they're seen to be out of it: another part of the surface may come by (the
    /// smooth monkey's eyes in its head), which only the tiles' places on the map tell. (Deep, a cut has never had
    /// those: [`centers`] goes from side to side too.)
    fn keep(&self, map: &Map, here: &Here, below: &Below, level: &mut Kept, radius: f64) -> Result<(), Stop> {
        let world = keep::World::of(here.world, map.chart, here.levels)?;
        let corners = map.mesh.face_corners(below.face);
        let apart = |f: i64| {
            here.levels < FLOAT_N && !map.mesh.face_corners(f as usize).iter().any(|corner| corners.contains(corner))
        };
        level.keep_disc(map.rule, map.chart, map.faces, &world, &self.seen, (below.face as i64, &apart), radius)
    }
}

/// Levels cut round `center` (the add-on's cut_levels()): `cuts` are (level, window) in order, each kept for its
/// window from the level above it (the one cut here before it, or `parents`' : in this world; level 0 from the
/// faces), and said to hold what its parent's tiles' children reach, no more. `below` is the point below `center`;
/// deep down the point as the faces within `centers_window` of it see it is worked out once for all the cuts.
/// Nothing given is changed.
pub fn cut_levels(
    map: &Map,
    here: &Here,
    below: &Below,
    parents: &BTreeMap<i64, Arc<Kept>>,
    cuts: &[(i64, f64)],
    center: V3,
    centers_window: f64,
) -> Result<BTreeMap<i64, Arc<Kept>>, Stop> {
    let rule = map.rule;
    let world = keep::World::of(here.world, map.chart, here.levels)?;
    let seen_from = if here.levels >= FLOAT_N {
        Some(centers(map.mesh, map.chart, map.faces, &world, &under(below), center, centers_window)?)
    } else {
        None
    };
    let nothing = BTreeMap::new();
    let seen = seen_from.as_ref().map_or(&nothing, |found| &found.seen);
    let within = here.within();
    let bad = |error: crate::level::BadTiles| Stop::Bad(error.0);
    // (the game's smooth charts only: the add-on's are held to its own Python's, tile for tile)
    let near = match map.chart {
        Chart::Smooth(smooth) if smooth.vertex_fix => Some(Near::at(map, here, below)?),
        _ => None,
    };
    let mut out: BTreeMap<i64, Arc<Kept>> = BTreeMap::new();
    for &(k, window) in cuts {
        let level = if k == 0 {
            // Shallow, the faces the window reaches; deep, those the point below is seen from, as they were placed
            let near = match &seen_from {
                Some(found) => found.order.clone(),
                None => map.faces.near(&world, center, window),
            };
            let mut level =
                Kept::zero(rule, &within, center, &map.faces.tiles, &near, !map.chart.flat()).map_err(bad)?;
            level.keep_near(rule, map.chart, map.faces, &world, seen, window, center)?;
            level
        } else {
            let source = out
                .get(&(k - 1))
                .or_else(|| parents.get(&(k - 1)))
                .ok_or_else(|| Stop::Bad(format!("level {k} cut with no level above it")))?;
            let disc = match &near {
                Some(near) => near.disc(map, here, below, k, window)?,
                None => None,
            };
            let mut trimmed;
            let mut parent: &Kept = source;
            if let Some(disc) = &disc {
                trimmed = Kept::clone(source);
                disc.keep(map, here, below, &mut trimmed, disc.parents)?;
                parent = &trimmed;
            }
            // A parent kept far wider than this window (a coarse level the floor keeps out to the clip end) is cut
            // to what its children can reach first: they straddle it by its rule's pad at most (stretched faces
            // allowed for). Cut whole, a Darb-i Imam parent's 211 children a tile were made and thrown away, up to a
            // million a cut.
            let reach = window + PAD_STRETCH * rule.pad * tile(map, here, below, k - 1);
            if parent.tiles.len() * rule.most_children > TRIM_MIN && source.window > map.overbuilt * reach {
                trimmed = Kept::clone(parent);
                trimmed.keep_near(rule, map.chart, map.faces, &world, seen, reach, center)?;
                parent = &trimmed;
            }
            let mut level = parent.below(rule, &within, center).map_err(bad)?;
            if let Some(disc) = &disc {
                disc.keep(map, here, below, &mut level, disc.radius)?;
            }
            level.keep_near(rule, map.chart, map.faces, &world, seen, window, center)?;
            let held = source.window - apart(source.center, center);
            if held.is_finite() {
                level.window = py_min(level.window, held);
            }
            level
        };
        out.insert(k, Arc::new(level));
    }
    Ok(out)
}

impl Levels {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Level d as it's kept (in whatever world it was cut or last asked for in)
    pub fn get(&self, d: i64) -> Option<Arc<Kept>> {
        self.lock().levels.get(&d).cloned()
    }

    /// Every level kept
    pub fn all(&self) -> BTreeMap<i64, Arc<Kept>> {
        self.lock().levels.clone()
    }

    /// Where the map of the world of that text is in today's ([`below::World::place_of`]): worked out once a pair of
    /// worlds
    fn place(&self, map: &Map, here: &Here, text: &str) -> Result<(V3, f64), Stop> {
        if text == here.text {
            return Ok(([0.0; 3], 1.0));
        }
        let key = (here.text.to_owned(), text.to_owned());
        if let Some(&found) = self.lock().places.get(&key) {
            return Ok(found);
        }
        let (then, other) = below::World::from_text(text, here.world.rho, K, map.mesh)
            .ok_or_else(|| Stop::Bad(format!("a world's text: {text}")))?;
        let found = here.world.place_of(map.chart, &other, K, here.levels, then)?;
        let mut inner = self.lock();
        if inner.places.len() >= PLACES_KEPT {
            inner.places.clear();
        }
        inner.places.insert(key, found);
        Ok(found)
    }

    /// Whether a level (kept in any world) covers `window` round `center` of today's map
    pub fn covers(&self, map: &Map, here: &Here, level: &Kept, center: V3, window: f64) -> Result<bool, Stop> {
        let (offset, scale) = self.place(map, here, &level.world)?;
        Ok(level.covers(offset, scale, center, window))
    }

    /// A kept level made today's, if it's another world's, and kept as that if it's still the one kept
    fn todays(&self, map: &Map, here: &Here, level: Arc<Kept>) -> Result<Arc<Kept>, Stop> {
        if level.world == here.text {
            return Ok(level);
        }
        let (offset, scale) = self.place(map, here, &level.world)?;
        let fresh = Arc::new(level.rebased(map.rule, &here.within(), offset, scale));
        let mut inner = self.lock();
        if inner.levels.get(&level.d).is_some_and(|kept| Arc::ptr_eq(kept, &level)) {
            inner.levels.insert(level.d, Arc::clone(&fresh));
        }
        Ok(fresh)
    }

    /// Level d as kept, in today's world (the add-on's parent_of(), and what its tint reads); None if it isn't kept
    pub fn level(&self, map: &Map, here: &Here, d: i64) -> Result<Option<Arc<Kept>>, Stop> {
        match self.get(d) {
            Some(level) => self.todays(map, here, level).map(Some),
            None => Ok(None),
        }
    }

    /// Kept level d if it covers `window` round `center` (map units, today's), in today's world, else None (the
    /// add-on's kept())
    pub fn kept(&self, map: &Map, here: &Here, d: i64, center: V3, window: f64) -> Result<Option<Arc<Kept>>, Stop> {
        let Some(level) = self.get(d) else { return Ok(None) };
        if !self.covers(map, here, &level, center, window)? {
            return Ok(None);
        }
        self.todays(map, here, level).map(Some)
    }

    /// Levels 0 to `finest`, each covering `need(d)` round `center` (map units), cut here and now (the add-on's
    /// kept_levels()): each that doesn't (or isn't kept yet) cut again from the one above it, which does by then
    /// (needs shrink down the levels). Every level from `lowest` (finest - KEPT_ASKED by default) is asked; coarser
    /// ones only up to the first that still covers (deep down there are a thousand and more). `below` is the point
    /// below the drone: a `center` that isn't its foot gets its own.
    ///
    /// Only for the levels read in the tick, the giant ones: the levels the builds draw are cut where they're built
    /// ([`Levels::tiles`]).
    #[allow(clippy::too_many_arguments)]
    pub fn kept_levels(
        &self,
        map: &Map,
        here: &Here,
        below: &Below,
        finest: i64,
        center: V3,
        need: &dyn Fn(i64) -> f64,
        lowest: Option<i64>,
    ) -> Result<(), Stop> {
        let lowest = match lowest {
            None => (finest - KEPT_ASKED).max(0),
            Some(lowest) => lowest.min(finest).max(0),
        };
        // (each level that covers held as it was looked at: the tick lets finer levels go on its own thread, and one
        // looked up again for a parent below was gone, "level 102 isn't kept", the smooth Penrose monkey's flight
        // followed at twice its speed, battery 29 and 31)
        let mut covering_now: BTreeMap<i64, Arc<Kept>> = BTreeMap::new();
        let mut covering = |k: i64| -> Result<bool, Stop> {
            let Some(level) = self.get(k) else { return Ok(false) };
            let covers = self.covers(map, here, &level, center, need(k))?;
            if covers {
                covering_now.insert(k, level);
            }
            Ok(covers)
        };
        let mut now = Vec::new();
        for k in (0..lowest).rev() {
            if covering(k)? {
                break;
            }
            now.insert(0, k);
        }
        for k in lowest..=finest {
            if !covering(k)? {
                now.push(k);
            }
        }
        if now.is_empty() {
            return Ok(());
        }
        // The point below the cut's own center: deep down a level's tiles are kept round the point its faces see,
        // and said to be round the center given. Cut round where the drone will be from the point below it now, a
        // level said it held tiles it didn't, and every level cut from it came out empty.
        let rho = here.world.rho;
        let own;
        let cut_below = if (0..3).all(|k| center[k] == rho * below.foot[k]) {
            below
        } else {
            own = below::below(map.mesh, map.chart, map.search, here.world, center, None)?;
            &own
        };
        // One cut for them all, each from the one cut before it or the kept one above it
        let mut parents = BTreeMap::new();
        for &k in &now {
            if k > 0 && !now.contains(&(k - 1)) {
                let parent = match covering_now.remove(&(k - 1)) {
                    Some(level) => self.todays(map, here, level)?,
                    None => {
                        self.level(map, here, k - 1)?.ok_or_else(|| Stop::Bad(format!("level {} isn't kept", k - 1)))?
                    }
                };
                parents.insert(k - 1, parent);
            }
        }
        let cuts: Vec<(i64, f64)> = now.iter().map(|&k| (k, cut_window(map, here, cut_below, k, need(k)))).collect();
        let cut = cut_levels(map, here, cut_below, &parents, &cuts, center, need(0) * SLACK * 2.0)?;
        self.lock().levels.extend(cut);
        Ok(())
    }

    /// The kept levels finer than `finest`, and what builds needed of them, let go
    pub fn let_go(&self, finest: i64) {
        let mut inner = self.lock();
        inner.levels.retain(|&k, _| k <= finest);
        inner.needs.retain(|&k, _| k <= finest);
    }

    /// A build of `engine`'s ("floor", "parts") round `center` out to `window` (map units of the world of that text)
    /// needs level d's tiles: for NEED_TIME from `now` (s), every cut of the level is that wide too
    pub fn want_tiles(&self, engine: &str, d: i64, world: &str, center: V3, window: f64, now: f64) {
        let need = Need { world: world.to_owned(), center, window };
        self.lock().needs.entry(d).or_default().insert(engine.to_owned(), (need, now));
    }

    /// How far round `center` (map units, today's) level d's tiles are wanted: `window`, or as far as the builds
    /// asking for the level lately need ([`Levels::want_tiles`])
    pub fn wanted_window(
        &self,
        map: &Map,
        here: &Here,
        d: i64,
        center: V3,
        window: f64,
        now: f64,
    ) -> Result<f64, Stop> {
        let lately: Vec<Need> = match self.lock().needs.get(&d) {
            Some(needs) => {
                needs.values().filter(|(_, when)| now - when <= NEED_TIME).map(|(need, _)| need.clone()).collect()
            }
            None => Vec::new(),
        };
        let mut widest = window;
        for need in lately {
            let (offset, scale) = self.place(map, here, &need.world)?;
            let reach = scale * need.window;
            let far = apart([0, 1, 2].map(|k| offset[k] + scale * need.center[k]), center) + reach;
            if far.is_finite() {
                widest = py_max(widest, py_min(far, NEED_MOST * py_max(window, reach)));
            }
        }
        Ok(widest)
    }

    /// Level d's tiles covering `window` round `center` (map units, today's), as a level of its own for the caller
    /// to trim and re-root (the add-on's tiles()): the kept level's, or cut from the finest kept level that covers
    /// the window, with the levels between, each round `center` and as wide as the builds asking for it lately need
    /// (`now`: the time, s, as [`Levels::want_tiles`] was told it), and kept for the next build. A level being cut
    /// by another build is waited for. Levels apart are cut at once: nothing is locked while a cut is worked out.
    pub fn tiles(&self, map: &Map, here: &Here, d: i64, center: V3, window: f64, now: f64) -> Result<Taken, Stop> {
        self.tiles_by(map, here, d, center, window, now, true)
    }

    /// [`Levels::tiles`] for a build that doesn't wait for another's cut (the frames'): the level cut for its own
    /// window at once, beside whatever cut of it is under way, and kept unless a level that covers the window has
    /// been kept meanwhile. The floor's builds keep a level out to the clip end and the frames want a few cells of
    /// it round the drone: waiting for the floor's cut, a frames build stood idle a third of its time (the level
    /// builder's thread sampled through a dive on the smooth Darb torus, 10 December 2026), and following that flight
    /// again the frames' finest level was behind the drone twice as long as with the builds cutting their own.
    pub fn tiles_apart(
        &self,
        map: &Map,
        here: &Here,
        d: i64,
        center: V3,
        window: f64,
        now: f64,
    ) -> Result<Taken, Stop> {
        self.tiles_by(map, here, d, center, window, now, false)
    }

    #[allow(clippy::too_many_arguments)]
    fn tiles_by(
        &self,
        map: &Map,
        here: &Here,
        d: i64,
        center: V3,
        window: f64,
        now: f64,
        wait: bool,
    ) -> Result<Taken, Stop> {
        if d < 0 {
            return Err(Stop::Bad(format!("level {d}")));
        }
        let (k, parent, cutting) = loop {
            let seen = self.lock().ended;
            if let Some(found) = self.kept(map, here, d, center, window)? {
                return Ok(Taken { level: Kept::clone(&found), source: found });
            }
            let (mut k, mut parent) = (d - 1, None);
            while k >= 0 {
                parent = self.kept(map, here, k, center, window)?;
                if parent.is_some() {
                    break;
                }
                k -= 1;
            }
            if !wait {
                // (its own cut, marked nowhere: no build waits for it, and another's marks are left as they are)
                break (k, parent, None);
            }
            let mut inner = self.lock();
            if inner.ended != seen {
                // (another build's cut ended since the kept levels were looked at, unlocked: it may have kept this
                // one. Cut again, the level was cut twice and the first build's copy never kept: 1 in 13 runs of
                // two_builds_cut_a_level_once on the CI's Windows arm64, 14 December 2026)
                continue;
            }
            if (k + 1..=d).any(|j| inner.cutting.contains_key(&j)) {
                // Another build's cut of one of these: once it's done, looked at afresh
                drop(self.cut.wait(inner).unwrap_or_else(|poisoned| poisoned.into_inner()));
                continue;
            }
            inner.cuts += 1;
            let id = inner.cuts;
            for j in k + 1..=d {
                inner.cutting.insert(j, id);
            }
            break (k, parent, Some(Cutting { levels: self, id }));
        };
        // Each level cut as wide as it's wanted, and as any finer one cut from it (its children reach only as far)
        let mut windows = BTreeMap::new();
        let mut widest = window;
        for j in (k + 1..=d).rev() {
            widest = py_max(widest, if wait { self.wanted_window(map, here, j, center, window, now)? } else { window });
            windows.insert(j, widest);
        }
        let below = below::below(map.mesh, map.chart, map.search, here.world, center, None)?;
        let cuts: Vec<(i64, f64)> = (k + 1..=d).map(|j| (j, cut_window(map, here, &below, j, windows[&j]))).collect();
        let parents: BTreeMap<i64, Arc<Kept>> = parent.into_iter().map(|parent| (k, parent)).collect();
        let cut = cut_levels(map, here, &below, &parents, &cuts, center, widest * SLACK * 2.0)?;
        let found = Arc::clone(&cut[&d]);
        if wait {
            self.lock().levels.extend(cut);
        } else {
            // (a level another build kept meanwhile that covers this window stays: it's the wider one)
            for (j, level) in cut {
                let covered = match self.get(j) {
                    Some(kept) => self.covers(map, here, &kept, center, windows[&j])?,
                    None => false,
                };
                if !covered {
                    self.lock().levels.insert(j, level);
                }
            }
        }
        drop(cutting);
        Ok(Taken { level: Kept::clone(&found), source: found })
    }

    /// A build's copy of a kept level, re-rooted and its roots placed (exactly, deep down), kept in the level's
    /// place if it still holds what it was copied from (not trimmed) and that's still the level kept: the same
    /// tiles, worked out once. Thrown away, every coarse build re-rooted its copy and placed its roots again.
    pub fn keep_copy(&self, taken: Taken) {
        let Taken { level, source } = taken;
        if level.window < source.window || level.tiles.len() != source.tiles.len() {
            return;
        }
        let mut inner = self.lock();
        if inner.levels.get(&level.d).is_some_and(|kept| Arc::ptr_eq(kept, &source)) {
            inner.levels.insert(level.d, Arc::new(level));
        }
    }
}
