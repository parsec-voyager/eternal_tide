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
//! A level far coarser than the finest drawn (KEPT_FAR) keeps only its tiles near the point below
//! ([`Levels::trim_far`], after a build's cut, on its thread): each stayed as wide as it was cut, some 2,000 to
//! 3,000 tiles, and a dive kept every level from 0 down, 0.5 to 1.2 MB a loop of depth never given back.
//!
//! A level kept in another world (before a loop or a recenter) covers what it covered, placed in today's map
//! ([`crate::below::World::place_of`]); asked for, it's made today's ([`Kept::rebased`]) and kept as that.
//!
//! On a smooth chart any call may stop at what the chart needs given ([`Stop::Need`]): nothing is half done then,
//! and the call is made again.

use crate::below::{self, Below, Others, parts_reach};
use crate::centers::{Centers, centers, own, unfolded};
use crate::chart::{Chart, V3};
use crate::faces::{Faces, balls_near};
use crate::keep::{self, Center, FLOAT_N, STRETCH_FROM};
use crate::kept::{In, Kept};
use crate::mesh::Mesh;
use crate::numbers::ldexp;
use crate::rule::Rule;
use crate::settle::{py_max, py_min};
use crate::smooth::Stop;
use crate::tick::{Shrink, Under, ends, surface_tile};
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
/// A level this many coarser than the finest drawn is far: nothing asks for more of it than what is right at the point
/// below (the tint, [`crate::rule_giants::inside_bar`]) until a climb brings it near again, and it's cut again then,
/// from the levels above it, as a dive cuts it (in 30 s dives 2,300 levels down the Penrose plane, 1,000 down the
/// smooth Penrose monkey and 280 down the smooth Darb torus nothing but the tint read a level more than 96 coarser,
/// 22 December 2026)
pub const KEPT_FAR: i64 = 96;
/// A far level keeps the tiles within this many times the tint's reach of the point below
/// ([`crate::rule_giants::inside_reach`], in the level's tile edges where the drone is)
pub const FAR_REACH: f64 = 2.0;
/// A far level is trimmed only where what it keeps is this many times further from the sides of the face below
/// than it reaches (as the tint reckons the sides' distance, [`crate::rule_giants::from_sides`]): the tiles it keeps
/// are that face's alone then, picked as a dive's own cuts pick theirs. A map's few coarsest levels, whose tiles are
/// its faces' size, never are: trimmed round the point as the faces across the sides see it, and cut again from each
/// other on the climb back to the top, they came back 40 to 400 tiles short of what they were said to hold (the
/// smooth Penrose monkey's levels 0 to 5 and the smooth Darb torus's 0 and 1, each beside its untrimmed copy,
/// 22 December 2026), and every such trim asked a smooth chart for faces nothing else needed.
pub const FAR_SIDES: f64 = 2.0;
/// A far level of no more tiles than this is left as it is
pub const FAR_FEW: usize = 256;
/// The most levels looked at for trimming after one cut
pub const FAR_AT_ONCE: i64 = 16;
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

impl Map<'_> {
    /// The faces a shallow level 0 takes its tiles from: those that come within a window ([`Faces::near`]). On the
    /// game's smooth charts told by the balls round the surface itself: a face bulges out of the ball round its corners
    /// here and there (at one place in a thousand of the smooth Penrose monkey), and a map opened there, 3 to 23
    /// halvings deep, had no tiles of the drone's own face: no ground at all (26 December 2026).
    pub(crate) fn faces_near(&self, world: &keep::World, center: V3, window: f64) -> Vec<i64> {
        let (middle, radius) = self.balls();
        balls_near(middle, radius, world, center, window)
    }

    /// The ball round each face that [`Map::faces_near`] goes by, its middle and its radius (the mesh's units)
    pub(crate) fn balls(&self) -> (&[V3], &[f64]) {
        if keep::fixes_corners(self.chart) {
            return (&self.search.middle, &self.search.radius);
        }
        (&self.faces.middle, &self.faces.radius)
    }

    /// The faces any of whose level `k` tiles may come within `window` of `center` in a world of `levels` halvings that
    /// floats tell them in, on a chart with the vertex fix: a tile's place there is a point of its own face
    /// ([`keep::points_of`]), in the ball round it, and the tile with all that's split from it reaches no further from
    /// that than [`keep::farthest`]. Going by how far a parent's own, ten times bigger tile may reach, the smooth Darb
    /// torus's level 1 was split from up to all of its 1,980 faces to keep the tiles of 70, 41 ms eight halvings down for
    /// 11 now.
    pub(crate) fn faces_split_near(
        &self,
        world: &keep::World,
        center: V3,
        window: f64,
        (k, levels): (i64, i64),
    ) -> Vec<i64> {
        let (rule, frames) = (self.rule, &self.faces.frames);
        let (scale, small) = (world.rho * rule.shrink_float(k, levels), rule.shrink_float(k, 0));
        // (a little more, for the floats' own rounding)
        let past = |f: usize| 1.001 * scale * frames.sigma_hi[f] * keep::farthest(rule, self.mesh, f, small);
        let unit = world.rho * ldexp(1.0, world.n);
        let wide: Vec<f64> = self.search.radius.iter().enumerate().map(|(f, ball)| ball + past(f) / unit).collect();
        balls_near(&self.search.middle, &wide, world, center, window)
    }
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
    /// The finest level drawn, as the tick last said ([`Levels::let_go`]), and the level up to which the far ones
    /// have been looked at for trimming ([`Levels::trim_far`]): a climb brings it back with the finest
    finest: i64,
    far: i64,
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

/// The point below, as a tick's measure takes it
pub fn under(below: &Below) -> Under<'_> {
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
    /// By a corner toward which steps shrink or grow: the power of the way to it they go as
    /// ([`Mesh::corner_power`]), and the least a step would move its point a whole face's side off it by that
    pinch: Option<(f64, f64)>,
    /// About how many of a level's tiles a window holds that a step of one of its units there reaches across at least
    /// (more of them the longer the steps, squared)
    dense: f64,
}

/// No radius ([`Near::radius`]) past this share of a face: how much the surface stretches a tile changes over it
const NEAR_SHARE: f64 = 0.02;
/// How much wider the radius is than the window over the stretch where the drone is, for how that changes within it;
/// and by a corner, toward which a surface's steps may shrink (by one of three faces as the way to it does: w off it on
/// the map, a window of w reaches 2.4 times as far as by the steps' size there, at most)
const NEAR_SLACK: f64 = 1.25;
const CORNER_SLACK: f64 = 3.0;
/// ... and than what a window with such a corner in it reaches by how steps grow past the corner (at 180 places by
/// corners of three to five faces, 1 left out no tile, 0.8 some)
const ACROSS_SLACK: f64 = 1.5;
/// How much further than a level's window its faces are looked for ([`centers`] looks along one of a face's two ways
/// for its side, which may be nearer another way)
const FACES_SLACK: f64 = 4.0;
/// ... no further than so many map units
const FARTHEST: f64 = 1e300;
/// ... nor, where more than what's asked is looked for, than so many of the mesh's loose parts come: each found takes a
/// look over all that's near
const MOST_PARTS: usize = 32;
/// Nearer a corner than this, of the face's parameters, the drone is at it (so many times as far off is past a float's
/// range)
const AT_CORNER: f64 = 1e-290;
/// A level is cut for a window of no more of its tiles than this, about, and said to cover that: by a corner of three
/// faces a window a few of a level's tiles wide holds more of them the deeper the level (five million were made there
/// for the 60,000 a level may keep, [`keep::MAX_TILES`]). Not far under those: a floor's builds draw what a level
/// covers, and one that's short of what they ask is built again at every small move. At 15,000 a dive on a smooth cone
/// tiled by Penrose's rhombs, down by its tip of seven faces, where a floor's window holds 35,000, made 3,400 builds
/// for 900.
const MOST_CUT: f64 = 50000.0;
/// ... the window brought down to that in so many steps at most
const CAP_STEPS: usize = 16;

/// How big a rule's tiles are, its kinds' mean (square level units)
fn tile_area(rule: &Rule) -> f64 {
    let area = |corners: &Vec<crate::numbers::Element>| {
        let at: Vec<(f64, f64)> = corners.iter().map(|corner| rule.ring.xy_float(corner)).collect();
        (0..at.len()).map(|i| (at[i], at[(i + 1) % at.len()])).map(|(a, b)| a.0 * b.1 - a.1 * b.0).sum::<f64>().abs()
            / 2.0
    };
    rule.prototile.iter().map(area).sum::<f64>() / rule.prototile.len() as f64
}

/// The point below as the faces a deep level's tiles are kept on for a window round `center` see it ([`centers`]): on a
/// chart with the vertex fix those within [`FACES_SLACK`] windows, as a cut's are
pub fn centers_for(
    map: &Map,
    here: &Here,
    world: &keep::World,
    below: &Below,
    center: V3,
    window: f64,
) -> Result<Centers, Stop> {
    seen_within(map, here, world, below, center, FACES_SLACK * window)
}

/// The point below as the faces within a window of it see it, those too that no side within it leads to
fn seen_within(
    map: &Map,
    here: &Here,
    world: &keep::World,
    below: &Below,
    center: V3,
    window: f64,
) -> Result<Centers, Stop> {
    let others = Others::new(map.mesh, map.chart, map.search, here.world, center, window)?;
    centers(map.mesh, map.chart, map.faces, world, &under(below), center, window, Some(others))
}

impl Near {
    fn at(map: &Map, here: &Here, below: &Below) -> Result<Near, Stop> {
        let (mesh, n, f) = (map.mesh, &here.world.n, below.face);
        let ends = ends(n, &under(below));
        let corners = (0..mesh.sides(f)).map(|k| (mesh.off_corner(f, k, ends), k));
        let (corner, k) = corners.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f64::INFINITY, 0));
        let power = mesh.corner_power(f, k);
        let of = |at: [f64; 2]| {
            keep::stretches(map.chart, &map.faces.frames, &[f as i64], &[at[0]], &[at[1]]).map(|found| found[0])
        };
        // Right by a corner the chart's derivatives are all rounding (a millionth of the face off one of three faces
        // they still have four digits, a hundred-millionth none): told from so many times as far off it, where the
        // steps are as many times longer or shorter as the corner's power says
        let ([stretch, most], off) = if corner >= STRETCH_FROM {
            (of(ends.map(|way| way[0]))?, corner)
        } else if power.is_none() {
            ([0.0, 1.0], corner)
        } else {
            let corner_at = mesh.corner_ends(f, k);
            // (at the corner itself, or as good as at it, any way off it will do)
            let off = corner > AT_CORNER;
            let ways = [0, 1].map(|way| if off { ends[way][corner_at[way]].max(0.0) } else { STRETCH_FROM / 2.0 });
            let out = if off { (STRETCH_FROM / corner).log2().ceil().exp2() } else { 1.0 };
            let at = [0, 1].map(|way| if corner_at[way] == 0 { ways[way] * out } else { 1.0 - ways[way] * out });
            (of(at)?, if off { corner * out } else { STRETCH_FROM })
        };
        // (a disc's tiles over its faces, of the sizes the rule's kinds are on the whole, and more by a corner of many)
        let round = (mesh.corner_faces(f, k) as f64 / if mesh.sides(f) == 3 { 6.0 } else { 4.0 }).max(1.0);
        let dense = std::f64::consts::PI * round / tile_area(map.rule) * (stretch / most);
        let pinch = power.filter(|&power| power != 0.0).map(|power| (power, stretch / off.powf(power)));
        let stretch = if off > corner { stretch * (corner / off).powf(power.unwrap_or(0.0)) } else { stretch };
        Ok(Near { stretch, corner, pinch, dense })
    }

    /// The window a level can be cut for of the one asked, by how many tiles it may keep, and the radius for it (level
    /// k's units, [`Near::reach`]); None where that's not a small share of a face (nor is it told there how many tiles
    /// the window holds: 25,000 by a corner of seven faces, where 430,000 were told)
    fn radius(&self, rule: &Rule, here: &Here, k: i64, window: f64) -> Option<(f64, f64)> {
        let (mut window, (mut way, mut slack)) = (window, self.reach(rule, here, k, window));
        // (a stretch of 0, at a corner itself, says nothing by itself)
        let small = |reach: f64| reach.is_finite() && reach * rule.shrink_float(k, 0) < NEAR_SHARE;
        if !small(slack * way) {
            return None;
        }
        let most = (MOST_CUT / self.dense).sqrt();
        for _ in 0..CAP_STEPS {
            if way <= most * (1.0 + 1e-3) {
                break;
            }
            // (the way over the faces goes as the way on the map, or slower by a corner of few)
            window *= most / way;
            (way, slack) = self.reach(rule, here, k, window);
        }
        let reach = slack * way;
        small(reach).then_some((window, reach))
    }

    /// About how far round the point below, over the faces, a window on the map reaches (level k's units), and how many
    /// times as far every tile within the window comes
    fn reach(&self, rule: &Rule, here: &Here, k: i64, window: f64) -> (f64, f64) {
        // (a level's window is said to be this many of its tiles at least, however little is asked)
        let radius = window / (here.world.rho * rule.shrink_float(k, here.levels) * self.stretch);
        let radius = radius.max(keep::MIN_KEEP);
        // (how many times as far off as the corner that is, by logs: past 340 levels a tile's share of a face is too small
        // a number for a float)
        let beside = (radius.ln() + rule.log_shrink(k, 0) - self.corner.ln()).exp();
        let share = (1.0 + self.pinch.map_or(0.0, |(power, _)| power)) * beside;
        let reach = match self.pinch {
            // (toward a corner of few faces steps shrink as the corner's power says, up to it)
            Some((power, _)) if power > 0.0 && share < 1.0 => {
                // (1 - (1 - share)^(1 / (1 + power)), to its own last digit: past 55 halvings the share is lost beside 1,
                // the radius came to nothing, and a level held a few tiles and said it covered its window, or none)
                let far = -((-share).ln_1p() / (1.0 + power)).exp_m1();
                (radius, NEAR_SLACK * if share < 1e-9 { 1.0 } else { far / beside })
            }
            _ => (radius, if beside < 0.05 { NEAR_SLACK } else { CORNER_SLACK }),
        };
        // A window with a corner in it reaches less far than by the steps' size where the drone is, or further: past the
        // corner they grow by one of few faces, and shrink by one of many
        let by_corner = self.pinch.and_then(|(power, stretch)| {
            // The way from the corner out to as far as the window alone reaches (its log, of the face's parameters: the
            // mesh's own units are past a float's range deep down), and in level k's units
            let whole = ((1.0 + power) * window / (here.world.rho * stretch)).ln() - rule.log_shrink(0, here.levels);
            let units = |log: f64| (log / (1.0 + power) - rule.log_shrink(k, 0)).exp();
            if power > 0.0 && beside * (1.0 + power) >= 2.0 {
                // (w across the corner is at least twice as long as from it out to half as far)
                let across = 2.0 * units(whole - std::f64::consts::LN_2);
                Some((across.max(keep::MIN_KEEP), ACROSS_SLACK)).filter(|by| by.0 * by.1 < reach.0 * reach.1)
            } else if power < 0.0 && beside >= 0.5 {
                // (the drone's own way to the corner and the window past that, and the way back to it)
                let past = ((1.0 + power) * self.corner.ln() - whole).exp().ln_1p();
                Some((2.0 * units(whole + past), ACROSS_SLACK)).filter(|by| by.0 * by.1 > reach.0 * reach.1)
            } else {
                None
            }
        });
        by_corner.unwrap_or(reach)
    }

    /// The discs level k is cut by, for a window: None where the stretch where the drone is doesn't tell them
    /// ([`Near::radius`])
    fn disc(&self, map: &Map, here: &Here, below: &Below, k: i64, window: f64) -> Result<Option<Disc>, Stop> {
        let rule = map.rule;
        let Some((window, radius)) = self.radius(rule, here, k, window) else { return Ok(None) };
        // (a tile's middle is in its parent, or no further past it than the rule's reach, and the tile round that)
        let brim = keep::child_brim(rule);
        let radius = radius + brim;
        let parents = radius / rule.loop_factor + brim;
        // (in units about as big as the level's tiles: in the world's steps a coarse level's reach is past a float's
        // range from 1,024 levels down, and every tick of a smooth map failed there)
        let shift = ((rule.log_shrink(k - 1, here.levels) / std::f64::consts::LN_2) as i64).clamp(0, here.levels);
        let reach = keep::DISC_ACROSS * parents * rule.shrink_float(k - 1, here.levels - shift);
        let seen = unfolded(map.mesh, map.faces, here.levels, &under(below), (reach, shift))?;
        Ok(Some(Disc { seen, window, parents, radius }))
    }
}

/// Discs round the point below, over the faces ([`Near::disc`]): a level's, and its parents'
struct Disc {
    /// The point below as the faces about it see it ([`unfolded`])
    seen: BTreeMap<i64, Center>,
    /// The window the level is cut for (map units): the one asked, or as much of it as its tiles are few enough
    window: f64,
    /// How far round it a parent is of any tile within the level's own (the level above's units)
    parents: f64,
    /// ... and the level's own (its units)
    radius: f64,
}

/// The discs a level is cut by: round the point below, and round the points nearest it of what else of the mesh its
/// window reaches and the disc doesn't, though near on the map: other parts of the mesh, and the drone's own, folded
/// back over it (the far wall of a narrow gap, let go once the way round to it was past the disc). None there where the
/// stretch at that point doesn't tell one ([`Near::disc`]), or it would hold more tiles than a cut may.
struct Discs {
    own: (usize, Disc),
    others: Vec<(usize, Option<Disc>)>,
}

impl Discs {
    /// Level k's, for a window round `center`, or None where the drone's own isn't told
    fn at(
        map: &Map,
        here: &Here,
        (below, near): (&Below, &Near),
        k: i64,
        window: f64,
        center: V3,
    ) -> Result<Option<Discs>, Stop> {
        let Some(own) = near.disc(map, here, below, k, window)? else { return Ok(None) };
        let mut discs = Discs { own: (below.face, own), others: Vec::new() };
        // (a tile above it whose children come within the window may be that much further off)
        let reach = window + PAD_STRETCH * map.rule.pad * tile(map, here, below, k - 1);
        let mut search = Others::new(map.mesh, map.chart, map.search, here.world, center, reach)?;
        while let Some(there) = search.next(&|f| !discs.asks(map, here, f))? {
            // (as far round it as the window reaches there)
            let window = window + there.off;
            let disc = Near::at(map, here, &there.at)?.disc(map, here, &there.at, k, window)?;
            discs.others.push((there.at.face, disc.filter(|disc| disc.window >= window)));
        }
        Ok(Some(discs))
    }

    /// Whether some disc's point is seen from a face
    fn see(&self, f: usize) -> bool {
        let within = |disc: &Disc| disc.seen.contains_key(&(f as i64));
        within(&self.own.1) || self.others.iter().any(|(_, disc)| disc.as_ref().is_some_and(within))
    }

    /// Whether a face is of a part with a point no disc is told round: it keeps its tiles, but for the drone's own
    fn open(&self, map: &Map, f: usize) -> bool {
        let part = map.mesh.part_of(f);
        f != self.own.0 && self.others.iter().any(|(at, disc)| disc.is_none() && map.mesh.part_of(*at) == part)
    }

    /// Whether a face shares no corner with the one the drone is over. Shallow, those keep their tiles, unless they're
    /// seen to be out of the discs: another part of the surface may come by (the smooth monkey's eyes in its head),
    /// which only the tiles' places on the map tell.
    fn aside(&self, map: &Map, here: &Here, f: usize) -> bool {
        let corners = map.mesh.face_corners(self.own.0);
        here.levels < FLOAT_N && !map.mesh.face_corners(f).iter().any(|corner| corners.contains(corner))
    }

    /// Whether a face's tiles would be let go for no disc's point being seen from it
    fn asks(&self, map: &Map, here: &Here, f: usize) -> bool {
        !(self.see(f) || self.open(map, f) || self.aside(map, here, f))
    }

    /// Keep only a level's tiles in a disc, each as far as `radius` says, and those of the faces that keep theirs. Deep,
    /// no part of the mesh the window doesn't come to is looked at here.
    fn keep(&self, map: &Map, here: &Here, level: &mut Kept, radius: impl Fn(&Disc) -> f64) -> Result<(), Stop> {
        let world = keep::World::of(here.world, map.chart, here.levels)?;
        let others = self.others.iter().filter_map(|(face, disc)| Some((*face, disc.as_ref()?)));
        let discs: Vec<(usize, &Disc)> = std::iter::once((self.own.0, &self.own.1)).chain(others).collect();
        let part = |f: usize| map.mesh.part_of(f);
        let whole = |f: i64, seen: bool| {
            let f = f as usize;
            self.open(map, f)
                || !seen && (self.aside(map, here, f) || !discs.iter().any(|&(face, _)| part(face) == part(f)))
        };
        let rounds: Vec<keep::Round> = discs.iter().map(|(f, disc)| (*f as i64, &disc.seen, radius(disc))).collect();
        level.keep_discs(map.rule, map.chart, map.faces, &world, &rounds, &whole)
    }
}

/// Levels cut round `center`: `cuts` are (level, window) in order, each kept for its window from the level above it
/// (the one cut here before it, or `parents`' : in this world; level 0 from the faces), and said to hold what its
/// parent's tiles' children reach, no more. `below` is the point below `center`; deep down the point as the faces
/// within `centers_window` of it see it is worked out once for all the cuts. Nothing given is changed.
pub fn cut_levels(
    map: &Map,
    here: &Here,
    below: &Below,
    parents: &BTreeMap<i64, Arc<Kept>>,
    cuts: &[(i64, f64)],
    center: V3,
    centers_window: f64,
) -> Result<BTreeMap<i64, Arc<Kept>>, Stop> {
    let world = keep::World::of(here.world, map.chart, here.levels)?;
    cut_in(map, here, &world, below, parents, cuts, center, centers_window, false)
}

/// Level d cut round `center` for a window as [`cut_levels`] cuts it; in a deep world as a shallow one's is, by floats,
/// where its tiles are so big there that floats tell them ([`keep::keep_near_by_floats`]). Not for every cut of a deep
/// world: the kept levels are the add-on's own, tile for tile. Of a smooth map's only level 0, whose exact cut places
/// each face that sees the drone: those below are split from the tiles of the faces the point below is seen from, far
/// fewer than a whole face's greatest stretch tells (level 2 of the smooth Darb torus 28 halvings down: 1,853 tiles made
/// for 67,786, 0.6 ms for 17).
pub(crate) fn cut_one(
    map: &Map,
    here: &Here,
    below: &Below,
    parents: &BTreeMap<i64, Arc<Kept>>,
    d: i64,
    window: f64,
    center: V3,
) -> Result<Kept, Stop> {
    let world = keep::World::of(here.world, map.chart, here.levels)?;
    let mut cut = (window, false);
    if here.levels >= FLOAT_N && (map.chart.flat() || d == 0 && keep::fixes_corners(map.chart)) {
        // (at least a quarter of its own tile is covered, as deep: floats tell nothing finer than they are)
        let own = tile(map, here, below, d);
        let least = window.max(keep::MIN_KEEP * own);
        let (middle, radius) = (map.faces.middle[below.face], map.faces.radius[below.face]);
        let out = middle[0].hypot(middle[1]).hypot(middle[2]) + radius;
        if keep::by_floats(&world, out, own, least) {
            cut = (least, true);
        }
    }
    let mut out = cut_in(map, here, &world, below, parents, &[(d, cut.0)], center, cut.0, cut.1)?;
    out.remove(&d).map(Arc::unwrap_or_clone).ok_or_else(|| Stop::Bad(format!("level {d} wasn't cut")))
}

/// [`cut_levels`], the world given; `floats`: as in a shallow world, however deep this one is ([`cut_one`])
#[allow(clippy::too_many_arguments)]
fn cut_in(
    map: &Map,
    here: &Here,
    world: &keep::World,
    below: &Below,
    parents: &BTreeMap<i64, Arc<Kept>>,
    cuts: &[(i64, f64)],
    center: V3,
    centers_window: f64,
    floats: bool,
) -> Result<BTreeMap<i64, Arc<Kept>>, Stop> {
    let rule = map.rule;
    let vertex_fix = keep::fixes_corners(map.chart);
    // As far as any level is to cover: a level 0 had only the faces within less, and a drone that came to another over its
    // side flew over a hole
    let asked = cuts.iter().fold(centers_window, |widest, cut| widest.max(FACES_SLACK * cut.1));
    let (mut seen_from, mut looked) = (None, f64::INFINITY);
    if here.levels >= FLOAT_N && !floats {
        looked = asked;
        if map.chart.flat() {
            // There a level covers a quarter of its own tile at least, whatever window is asked ([`keep::kept_near`]): one
            // opened deep near a corner had no floor on the faces round it once the drone had climbed to where it saw
            // them (27 December 2026). As far as that, then, but for where it's past a float's range or a map's
            // thousands of loose parts are that near: a level covers no further than its faces were looked for.
            let own_tile =
                |d: i64| here.world.rho * rule.shrink_float(d, here.levels) * map.faces.frames.sigma[below.face];
            let widest = cuts.iter().map(|&(d, _)| keep::MIN_KEEP * own_tile(d)).fold(0.0, f64::max);
            let most = parts_reach(map.mesh, map.chart, map.search, here.world, center, MOST_PARTS)?;
            looked = asked.max(py_min(py_min(FACES_SLACK * widest, FARTHEST), most));
        }
        seen_from = Some(seen_within(map, here, world, below, center, looked)?);
    }
    let looked = if map.chart.flat() { looked } else { f64::INFINITY };
    let nothing = BTreeMap::new();
    let seen = seen_from.as_ref().map_or(&nothing, |found| &found.seen);
    let within = here.within();
    let bad = |error: crate::level::BadTiles| Stop::Bad(error.0);
    let near = if vertex_fix { Some(Near::at(map, here, below)?) } else { None };
    let keep_near = |level: &mut Kept, window: f64| {
        if floats {
            return level.keep_near_by_floats(rule, map.chart, map.mesh, map.faces, world, window, center);
        }
        level.keep_near(rule, map.chart, Some(map.mesh), map.faces, world, seen, window, center)
    };
    let mut out: BTreeMap<i64, Arc<Kept>> = BTreeMap::new();
    for &(k, window) in cuts {
        let level = if k == 0 {
            // Shallow, the faces the window reaches; deep, those the point below is seen from, as they were placed
            let near = match &seen_from {
                Some(found) => found.order.clone(),
                None => map.faces_near(world, center, window),
            };
            let mut level =
                Kept::zero(rule, &within, center, &map.faces.tiles, &near, !map.chart.flat()).map_err(bad)?;
            keep_near(&mut level, window)?;
            level.window = py_min(level.window, looked);
            level
        } else {
            let source = out
                .get(&(k - 1))
                .or_else(|| parents.get(&(k - 1)))
                .ok_or_else(|| Stop::Bad(format!("level {k} cut with no level above it")))?;
            // (by the points of the mesh's other parts too: a level climbed back to is cut from one a dive kept wide,
            // half of its 21,000 tiles another part's, each placed on the map to be let go. 1 ms, 4 to 7 with them, 25
            // December 2026)
            let discs = match &near {
                Some(near) => Discs::at(map, here, (below, near), k, window, center)?,
                None => None,
            };
            let asked = window;
            let window = discs.as_ref().map_or(window, |discs| discs.own.1.window);
            let mut trimmed;
            let mut parent: &Kept = source;
            if let Some(discs) = &discs {
                trimmed = Kept::clone(source);
                discs.keep(map, here, &mut trimmed, |disc| disc.parents)?;
                parent = &trimmed;
            }
            // A parent kept far wider than this window (a coarse level the floor keeps out to the clip end) is cut
            // to what its children can reach first: they straddle it by its rule's pad at most (stretched faces
            // allowed for). Cut whole, a Darb-i Imam parent's 211 children a tile were made and thrown away, up to a
            // million a cut.
            // On a chart with the vertex fix it's cut to them however wide it was, and by what each tile's children reach
            // ([`keep::child_brim`]): a disc goes by the least the surface stretches there, and where that's a tenth of
            // the most it holds ten times the window's (12,000 tiles kept of 640,000 made).
            let reach =
                if vertex_fix { window } else { window + PAD_STRETCH * rule.pad * tile(map, here, below, k - 1) };
            let wide = vertex_fix || source.window > map.overbuilt * reach;
            if parent.tiles.len() * rule.most_children > TRIM_MIN && wide {
                trimmed = Kept::clone(parent);
                // (a climb's first level 1 comes from every face of the mesh: most are out of reach by their balls)
                let near = if vertex_fix && here.levels < FLOAT_N {
                    Some(map.faces_split_near(world, center, window, (k, here.levels)))
                } else {
                    floats.then(|| map.faces_near(world, center, reach))
                };
                if let Some(near) = near {
                    let within = |&t: &usize| near.binary_search(&trimmed.tiles.face[t]).is_ok();
                    let rows: Vec<usize> = (0..trimmed.tiles.len()).filter(within).collect();
                    trimmed.take(&rows).map_err(bad)?;
                }
                keep_near(&mut trimmed, reach)?;
                parent = &trimmed;
            }
            let mut level = parent.below(rule, &within, center).map_err(bad)?;
            if vertex_fix {
                level.placed_as(parent);
            }
            if let Some(discs) = &discs {
                discs.keep(map, here, &mut level, |disc| disc.radius)?;
            }
            keep_near(&mut level, window)?;
            level.window = py_min(level.window, looked);
            let held = source.window - apart(source.center, center);
            level.full = window < asked || source.full && held < level.window;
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
    pub(crate) fn todays(&self, map: &Map, here: &Here, level: Arc<Kept>) -> Result<Arc<Kept>, Stop> {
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

    /// Level d as kept, in today's world; None if it isn't kept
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
    /// Gives back the levels looked at that cover their need and those cut, as they were then (kept in whatever world:
    /// [`Levels::todays`]). A caller that reads one reads that: looked up again it may be another, a build's cut on
    /// another thread put in its place, for a narrower window or round where the drone was before a jump.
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
    ) -> Result<BTreeMap<i64, Arc<Kept>>, Stop> {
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
            return Ok(covering_now);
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
                    Some(level) => {
                        let level = self.todays(map, here, level)?;
                        covering_now.insert(k - 1, Arc::clone(&level));
                        level
                    }
                    None => {
                        self.level(map, here, k - 1)?.ok_or_else(|| Stop::Bad(format!("level {} isn't kept", k - 1)))?
                    }
                };
                parents.insert(k - 1, parent);
            }
        }
        let cuts: Vec<(i64, f64)> = now.iter().map(|&k| (k, cut_window(map, here, cut_below, k, need(k)))).collect();
        let cut = cut_levels(map, here, cut_below, &parents, &cuts, center, need(0) * SLACK * 2.0)?;
        covering_now.extend(cut.iter().map(|(&k, level)| (k, Arc::clone(level))));
        self.lock().levels.extend(cut);
        Ok(covering_now)
    }

    /// The kept levels finer than `finest`, and what builds needed of them, let go
    pub fn let_go(&self, finest: i64) {
        let mut inner = self.lock();
        inner.levels.retain(|&k, _| k <= finest);
        inner.needs.retain(|&k, _| k <= finest);
        inner.finest = finest;
        inner.far = inner.far.min((finest - KEPT_FAR).max(0));
    }

    /// The levels come to be far (KEPT_FAR coarser than the finest drawn, as the tick last said) since the last call,
    /// FAR_AT_ONCE of them at most, each trimmed to its tiles within FAR_REACH times the tint's reach of the point
    /// below `center` (`below`), in today's world: replaced, as every level is, if it's still the one kept. Deep down
    /// only (where a level's tiles are picked in its own units, a face at a time), and only a level whose window is
    /// well clear of the sides of the face below (FAR_SIDES). A level of FAR_FEW tiles or fewer, one already as
    /// narrow, and one too far up for today's floats to hold its window are left as they are; so is one whose trim
    /// fails. A smooth chart may stop at what it needs given: the levels not looked at yet are looked at again by
    /// the next call.
    ///
    /// On the builds' threads, after a cut, never in the tick: the tick already does a piece of work for every level
    /// the drone passes, and that is what bounds a fast dive's frame rate.
    pub fn trim_far(&self, map: &Map, here: &Here, below: &Below, center: V3) -> Result<(), Stop> {
        if here.levels < FLOAT_N {
            return Ok(());
        }
        let (from, wide) = {
            let mut inner = self.lock();
            let (from, to) = (inner.far, (inner.finest - KEPT_FAR).min(inner.far + FAR_AT_ONCE));
            if to <= from {
                return Ok(());
            }
            // (taken before they're worked on: another build's thread goes on from here)
            inner.far = to;
            let wide: Vec<Arc<Kept>> = inner
                .levels
                .range(from..to)
                .filter(|(_, level)| level.tiles.len() > FAR_FEW)
                .map(|(_, l)| Arc::clone(l))
                .collect();
            (from, wide)
        };
        match self.trim_levels(map, here, below, center, wide) {
            // (a failure that isn't the chart's need: these levels stay as they are)
            Err(Stop::Bad(_)) => Ok(()),
            Err(need) => {
                let mut inner = self.lock();
                inner.far = inner.far.min(from);
                Err(need)
            }
            Ok(()) => Ok(()),
        }
    }

    fn trim_levels(&self, map: &Map, here: &Here, below: &Below, center: V3, wide: Vec<Arc<Kept>>) -> Result<(), Stop> {
        if wide.is_empty() {
            return Ok(());
        }
        let units = FAR_REACH * crate::rule_giants::inside_reach(map.rule);
        let world = keep::World::of(here.world, map.chart, here.levels)?;
        // The point below as its own face sees it, and how far it is from that face's sides
        let found = own(map.faces, &world, &under(below))?;
        let side = match found.uv.get(&(below.face as i64)) {
            Some(uv) => crate::rule_giants::from_sides(map, here, below.face, uv),
            None => return Ok(()),
        };
        for level in wide {
            // (a failure that isn't the chart's need: the level stays as it is)
            let level = match self.todays(map, here, level) {
                Err(Stop::Bad(_)) => continue,
                other => other?,
            };
            // (so many of its tiles' edges where the drone is: by its face's greatest stretch anywhere the smooth Darb
            // torus's far levels, a level unit 0.175 to 33 map units on a face, were none of them wider than that)
            let window = units * tile(map, here, below, level.d);
            // (Not "<=": a window that isn't a number trims nothing)
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            if !window.is_finite() || !(level.window > 2.0 * window) || !(FAR_SIDES * window <= side) {
                continue;
            }
            let mut trimmed = Kept::clone(&level);
            // (narrower now than it can be: cut again when a climb asks for more of it, Kept::covers())
            trimmed.full = false;
            // (what else of the mesh comes by within the window is seen too)
            let seen = &seen_within(map, here, &world, below, center, window)?.seen;
            match trimmed.keep_near(map.rule, map.chart, Some(map.mesh), map.faces, &world, seen, window, center) {
                Err(Stop::Bad(_)) => continue,
                other => other?,
            }
            if trimmed.tiles.is_empty() || !(trimmed.window > 0.0) {
                continue;
            }
            let mut inner = self.lock();
            if inner.levels.get(&level.d).is_some_and(|kept| Arc::ptr_eq(kept, &level)) {
                inner.levels.insert(level.d, Arc::new(trimmed));
            }
        }
        Ok(())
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
        self.trim_far(map, here, &below, center)?;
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
