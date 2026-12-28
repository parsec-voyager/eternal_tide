//! A map's 3D frames round the drone (posts, beams, arches), kept from tick to tick for a
//! host that draws each level as points its pieces' meshes are instanced on, and each giant level as a mesh. What they
//! stand on is a [`Ground`]'s to say: a surface map's lattices ([`crate::frames_ground`]).
//!
//! The levels are drawn two ways, by their cells' size next to the drone's height. The drone's own levels and those a
//! little bigger (cells up to `exact_from` times its height) are instanced: each is built round the lattice point
//! below the drone, out to `build` of its cells, and stands until that point has moved `margin` cells from there. Loops
//! and recenters change only where a level is ([`Drawn::places`]), worked out exactly. The coarsest has nothing coarser
//! going on past its edge, so it reaches as far as the window does, if the ground can afford it.
//!
//! With a `fade`, each piece sinks into the surface by how far it is from the drone: within fade[0] of its cells it
//! stands in full, by fade[1] it's out of sight, so nothing pops. With none, every piece stands in full, and a level is
//! drawn from when its cells are a `fine`-th of the drone's height, too small to see come in. Each level then reaches
//! `build` of its cells round the drone and, where the camera looks, `ahead` of them: built that far all round, and
//! what a view a little wider than the camera's sees is shown ([`Levels::aim`]). Built that far only where it looks,
//! every turn of the camera was a build; shown that far all round, a level had ten times the pieces.
//!
//! The bigger levels, every one up to the map's coarsest however deep a dive goes, are giant: only their pieces within
//! a window of the camera, in one mesh a level, each corner from the camera and worked out exactly. A level goes giant
//! once its cells are 2 `exact_from` drone heights and comes back under `exact_from`, so a drone hovering between
//! doesn't build it again and again; both draw the same solids, so the hand-over doesn't show, and a level is drawn the
//! one way until it's built the other.
//!
//! A lattice's coarse levels alone may have frames: every [`Ground::step`]-th level from the first.

use crate::laid::Laid;
use crate::pool::{Asked, Key, pool};
use eternal_return_engine::below::World;
use eternal_return_engine::chart::V3;
use eternal_return_engine::frames::{self, Built, Level};
use eternal_return_engine::mesh_giants::{self, GiantShape};
use eternal_return_engine::mesh_pieces::Pieces;
use eternal_return_engine::motion::Motion;
use eternal_return_engine::own_reach::{Clear, Seen};
use eternal_return_engine::view;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

/// The pool's names for the levels' builds and the giant levels'
pub const LEVELS: &str = "parts";
pub const GIANTS: &str = "giants";

/// A level built this many dive or climb loops ago is built again: its pieces were placed in map units 2^LOOPS_STALE
/// times bigger or smaller, and float32 keeps a fixed share of their size
pub(crate) const LOOPS_STALE: i64 = 9;
/// Fade steps: a piece's sinking is written only when it changes by one of these, so a still drone writes nothing
const FADE_STEPS: i16 = 64;
/// A level's sinking is worked out again once the camera has moved this share of its cells: a step of the fade is 1/16
/// of a cell (fade[1] - fade[0] = 4 cells over 64 steps)
const FADE_MOVE: f64 = 1.0 / 32.0;
/// A sunk piece goes this far below its height, so its top isn't drawn in the same place as the surface
const SUNK: f64 = 1.05;
/// How far ahead along the drone's flight a level is measured and built, at most (s of its flight), when the camera
/// looks the way it flies: builds on the workers land a while after they're asked for. Built round where the drone was
/// when asked, the finest levels' cells passed by 15 to 40 a second at a cruise, and the drone was past the edge of a
/// level built 10 cells out.
pub(crate) const LEAD_MOST: f64 = 1.0;
/// A rising level is handed over before its instances are built once its cells are this many times smaller than
/// exact_from: its pieces in the window grow as the square of that
pub(crate) const RISING_LATE: f64 = 4.0;
/// Diving, a level wanted within EARLY_TIME s (and at most EARLY_MOST of them, the next finer ones) is built before
/// it's wanted, round where the drone will be then, and kept hidden until it is. In a fast dive (7.6 halvings a second)
/// a new level came every 0.18 s, and its first build, asked for once it was wanted, landed 0.1 to 0.3 s later: the
/// finest three or four levels were missing in nine ticks of ten.
const EARLY_TIME: f64 = 0.4;
const EARLY_MOST: usize = 2;
/// The view's reach: what a level shows past `build` is what a view this much wider than the camera's sees, on every
/// side (at most VIEW_WIDEST off its axis), worked out again once the view has turned VIEW_TURN from the one it was
/// worked out for (its axis, or its up, as in a roll), or the camera has moved as far as turns the nearest piece shown
/// only for being in view that much
const VIEW_ROOM: f64 = 10.0;
const VIEW_TURN: f64 = 5.0;
const VIEW_WIDEST: f64 = 85.0;
/// How much of the view round them a level's pieces fill, against the levels of design's bars: posts and beams standing
/// up, where those are thin bars on the ground
pub(crate) const INK: f64 = 1.0;
/// What a build is guessed to take of the workers' time until one's measured: s a cell squared, or s for a whole level
pub(crate) const COST_FIRST: f64 = 1e-4;
/// How a build's worth is weighed against the levels of design's (settle.rs's tunables)
const REFRESH: f64 = 0.001;
const URGENCY_TIME: f64 = 0.25;
const VIEW_REACH: f64 = 1.5;
/// Levels measured at a time, going finer
pub(crate) const BATCH: i64 = 8;

/// A giant level's window holds its pieces out to the lesser of LEVEL_CELLS of its own cells and the view's window
/// times views, as a cube round the camera: the finest giant levels' out to where they're handed over to instances on a
/// climb, with a cell of room for the drone to move; the coarser ones' far enough ahead to last a climb twice
/// CLIMB_LEAD s (views: the view grows by exp(rate CLIMB_LEAD) in CLIMB_LEAD s, at least VIEWS_LEAST, at most
/// VIEWS_MOST). And a build asks for every level whose window won't hold the view CLIMB_LEAD s from now, so the next
/// build has them before they're wanted. One window as wide as the view for every giant level, a fast climb outgrew in
/// some 15 ms and built again whole, landing outgrown.
pub(crate) const LEVEL_CELLS: f64 = 2.0;
pub(crate) const CLIMB_LEAD: f64 = 0.5;
pub(crate) const VIEWS_LEAST: f64 = 4.0;
pub(crate) const VIEWS_MOST: f64 = 262_144.0;
/// How much wider each cube a window's faces are split at is than the one inside it (pieces.rs's SHELL_STEP)
pub(crate) const SHELL_STEP: f64 = 4.0;
/// A window is built again once it's this many times wider than one now would be: its corners are float32 from its
/// middle, so they'd be a growing share of the drone's height off
pub(crate) const OVERBUILT: f64 = 4.0;
/// The giant levels' builds go before the levels': a level handed over waits for one, instanced, holding an object
const GIANT_PRIORITY: f64 = -1e29;
/// The giant levels are built in the tick once this many of their builds on the workers have failed in a row
const GIANT_FAILURES: u32 = 3;

/// How a map's frames are drawn, its settings as the host has them now (the add-on's parts.py has their defaults): the
/// coarsest level with frames, how far a level is built, reaches in view and lets the drone move (cells), the fade
/// (None: nothing sinks), how many times smaller than the drone's height the finest level's cells are with none, from
/// what size of cells (drone heights) a level is giant, how far the giant pieces are built (of how far the drone sees),
/// how many levels the host has objects for, and how many colors a piece's levels take in turn
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub first: i64,
    pub build: f64,
    pub ahead: f64,
    pub margin: f64,
    pub fade: Option<[f64; 2]>,
    pub fine: f64,
    pub exact_from: f64,
    pub window: f64,
    pub count: usize,
    pub phases: i64,
}

/// The camera's view: its right, up and back in map units (unit, the columns, row by row), and how wide it sees (the
/// tangents of its half angles across and up), None for one with no perspective
#[derive(Debug, Clone, Copy)]
pub struct Eye {
    pub axes: [f64; 9],
    pub tangents: Option<[f64; 2]>,
}

/// A tick asked for: the camera, how far the drone sees (map units), its view, the time (s), whether it's in flight
/// (not a flight's start), whether builds go to the workers, and how long those made here may take (s)
#[derive(Debug, Clone)]
pub struct Ask {
    pub sees: f64,
    pub eye: Option<Eye>,
    pub now: f64,
    pub flying: bool,
    pub workers: bool,
    pub budget: f64,
}

/// The world something was built in: its text, its level, and a surface map's own world of it (a sphere's is made from
/// the text)
#[derive(Debug, Clone)]
pub struct Stand {
    pub text: String,
    pub levels: i64,
    pub world: Option<Arc<World>>,
}

/// A build put off: worked out on a worker, or here
pub type Work<T> = Box<dyn FnOnce() -> Result<T, String> + Send>;

/// What frames stand on: a map's lattices where the drone is now
pub trait Ground {
    /// The world today
    fn stand(&self) -> &Stand;
    /// The camera, the point a level is built round now and the point of the surface its middle is measured from (map
    /// units), and the drone's height over it
    fn camera(&self) -> V3;
    fn over(&self) -> V3;
    fn foot(&self) -> V3;
    fn height(&self) -> f64;
    /// How many times smaller a level's cells are than the next coarser's, and how many levels apart those with frames
    /// are
    fn ratio(&self) -> f64;
    fn step(&self) -> i64;
    /// A level whose cells are about a map unit
    fn unit(&self) -> i64;
    /// Levels' cells where the drone is (map units), measured together
    fn sizes(&self, levels: &[i64]) -> Vec<f64>;
    /// How far the coarsest level is built, in its cells, wanted to reach so many: infinite for one kept whole
    fn first_radius(&self, level: i64, build: f64, wanted: f64) -> f64;
    /// Where the map of another world is in today's: where its origin is, how many times bigger its units are now
    fn place(&self, then: &Stand) -> Option<(V3, f64)>;
    /// Whether the levels' and the giant levels' builds can be made on the workers
    fn levels_apart(&self) -> bool;
    fn giants_apart(&self) -> bool;
    /// A level's pieces round the lattice point nearest the point below `over() + ahead`, out to radius cells; none
    /// that's further from the eye than so many of the cells it stands on ([`Seen`])
    fn level(&self, shape: &Arc<GiantShape>, level: i64, ahead: V3, radius: f64, seen: Seen) -> Work<Pieces>;
    /// Giant levels' pieces in their windows round the camera ((level, window, cells' size): map units), their faces
    /// split from the view's window up
    fn giants(
        &self,
        shape: &Arc<GiantShape>,
        windows: Vec<(i64, f64, f64)>,
        view: f64,
    ) -> Work<Vec<mesh_giants::Level>>;
}

/// A level's pieces as the host instances them: a point each, the frame its mesh is put by (4 x 4, column by column)
/// and which mesh: the level's color times 4, and a post, a beam, or a bent beam's first and second halves
#[derive(Debug, Clone, Default)]
pub struct Points {
    pub positions: Vec<f32>,
    pub frames: Vec<f32>,
    pub refs: Vec<i32>,
}

/// What a tick changed of what's drawn, by level: the levels let go, the pieces written (each hidden until it's shown),
/// where pieces are now they've sunk or risen (None: where they were written) and which are shown, where each level is
/// now (its origin, how many times bigger map units are than its own); the giant levels' meshes, each with whose turn
/// of its pieces' colors it is (None: nothing of it in the window), a vertex's look its piece, and where each is now
#[derive(Debug, Default)]
pub struct Drawn {
    pub freed: Vec<i64>,
    pub written: Vec<(i64, Points)>,
    pub shown: Vec<(i64, Option<Vec<f32>>, Vec<bool>)>,
    pub places: Vec<(i64, V3, f64)>,
    pub giants: Vec<(i64, i64, Option<Laid>)>,
    pub giant_places: Vec<(i64, V3, f64)>,
}

/// A level as built: its world, how far out, its middle (the lattice point it's round: its place, up and cell), and
/// each piece's place, up, size, top and the point its distance is measured from, all in map units then, which is also
/// what the host was given; and what was last written of it
struct Standing {
    stand: Stand,
    radius: f64,
    center: (V3, V3, f64),
    /// Where pieces were left out for being too small to see ([`Pieces::clear`])
    clear: Option<Clear>,
    points: Vec<V3>,
    ups: Vec<V3>,
    sizes: Vec<f64>,
    tops: Vec<f64>,
    from: Vec<V3>,
    /// The pieces with a second point of their own, their second halves (after every piece's first, in turn)
    bent: Vec<usize>,
    /// Each piece's step of the fade as written (None: just written, none shown)
    written: Option<Vec<i16>>,
    /// Whether any piece stands lower than it was built
    sunk: bool,
    /// The camera the sinking was last worked out for (its own units), and the camera and view what's shown was
    faded: Option<V3>,
    aimed: Option<(V3, [f64; 9])>,
    /// The world its place was last given for
    placed: String,
}

/// A giant level: the build that made it, its window (map units then), whether anything of it was in the window, and
/// its cells' size then
#[derive(Clone)]
struct Giant {
    build: Arc<GiantBuild>,
    reach: f64,
    faces: bool,
    size: f64,
    /// The world its mesh's place was last given for
    placed: Option<String>,
}

/// A giant levels' build: its world, its camera (every corner is from it) and the view's window then
struct GiantBuild {
    stand: Stand,
    center: V3,
    view: f64,
}

/// A map's frames from tick to tick
pub struct Levels {
    shape: Arc<GiantShape>,
    /// The levels with an object, each with what's built of it
    slots: BTreeMap<i64, Option<Standing>>,
    giants: BTreeMap<i64, Giant>,
    /// The first level that isn't giant
    boundary: Option<i64>,
    /// The levels whose last build on a worker failed: the next is made in the tick
    failed: BTreeSet<i64>,
    /// When a level's build was asked of the workers, and the world and point (map units) it was last asked round
    asked: BTreeMap<i64, f64>,
    queued: BTreeMap<i64, (String, V3)>,
    /// Whether levels' builds have gone to the workers, and the giant levels have been built
    on_workers: bool,
    giants_built: bool,
    giant_failures: u32,
    /// How many levels apart those with frames are, and how many colors a piece's take in turn
    turns: (i64, i64),
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// 1 at b and past it, 0 at a and past it, smooth between
fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The cells' sizes asked of the ground, each level's once a tick
struct Sizes<'a, G: Ground> {
    ground: &'a G,
    of: std::cell::RefCell<BTreeMap<i64, f64>>,
}

impl<G: Ground> Sizes<'_, G> {
    fn measure(&self, levels: &[i64]) {
        let mut of = self.of.borrow_mut();
        let new: Vec<i64> = levels.iter().copied().filter(|k| !of.contains_key(k)).collect();
        if !new.is_empty() {
            of.extend(new.iter().copied().zip(self.ground.sizes(&new)));
        }
    }

    fn at(&self, level: i64) -> f64 {
        self.measure(&[level]);
        self.of.borrow().get(&level).copied().unwrap_or(f64::NAN)
    }

    /// The levels with cells from low to high, one with frames more either way, none coarser than the first. Measured,
    /// not reckoned from the unit's: next to a corner a chart pinches its cells
    fn between(&self, first: i64, low: f64, high: f64) -> Vec<i64> {
        let (ratio, step, unit) = (self.ground.ratio(), self.ground.step(), self.ground.unit());
        let of = high / self.at(unit);
        let steps = if ratio == 2.0 { of.log2() } else { of.ln() / ratio.ln() };
        if !(steps.is_finite() && low.is_finite()) {
            return Vec::new();
        }
        let mut measured = BTreeSet::from([unit]);
        let mut level = first.max(unit - steps.floor() as i64);
        loop {
            let batch: Vec<i64> = (level..level + BATCH).collect();
            self.measure(&batch);
            measured.extend(&batch);
            level += BATCH;
            // (not ">=": one that can't be measured ends it)
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            if !(self.at(level - 1) >= low) {
                break;
            }
        }
        let measured = || measured.iter().copied().filter(|&k| k >= first);
        let coarse = measured().find(|&k| self.at(k) <= high);
        let fine = measured().filter(|&k| self.at(k) >= low).last();
        match (coarse, fine) {
            (Some(coarse), Some(fine)) => (first.max(coarse - step)..fine + 1 + step).collect(),
            _ => Vec::new(),
        }
    }
}

/// How much wider the view gets in CLIMB_LEAD s at rate (d(ln h)/dt, positive climbing): 1 hovering or diving
fn view_growth(rate: f64) -> f64 {
    (rate.max(0.0) * CLIMB_LEAD).min(30.0).exp()
}

/// A level's pieces as points, and what's kept of them. A bent beam (where the floor bends between its posts) is two
/// points, its two halves' meshes, each sheared so the beam stands on its posts at its ends and is lifted by its bend
/// at its middle: instances can be placed but not bent, and a straight beam stood off a bowl's floor, or sank into a
/// bulge, by its bend (8% of its length on the smooth knot's coarsest level). The giant pieces bend the same
/// (pieces::Bend); a shape made without `bends` has straight ones.
fn points_of(pieces: Pieces, stand: Stand, phase: i64, bends: bool) -> (Points, Standing) {
    let (origin, scale, count) = (pieces.origin, pieces.scale, pieces.places.len());
    let at = |p: &V3| [0, 1, 2].map(|k| origin[k] + scale * p[k]);
    let points: Vec<V3> = pieces.places.iter().map(at).collect();
    let sizes: Vec<f64> = pieces.sizes.iter().map(|s| scale * s).collect();
    let bent: Vec<usize> = (0..pieces.bends.len()).filter(|&i| bends && pieces.bends[i] != 0.0).collect();
    let mut out = Points {
        positions: Vec::with_capacity(3 * (count + bent.len())),
        frames: Vec::with_capacity(16 * (count + bent.len())),
        refs: Vec::with_capacity(count + bent.len()),
    };
    // (its x axis a column at a time, then y, z and the place: from: how much of it leans, up or down)
    let mut put = |i: usize, half: usize| {
        let frame = pieces.frames[i].map(|x| x * sizes[i]);
        let column = |c: usize| [frame[c], frame[3 + c], frame[6 + c]];
        // A half's own z as its x goes: up by twice the bend from the first post to the middle (z + 2 bend x), down
        // again to the second (z + 2 bend (1 - x)): its x axis leant along its z axis, the second half lifted too
        let lean = if half == 0 { [0.0; 3] } else { column(2).map(|z| 2.0 * pieces.bends[i] * z) };
        let x = column(0);
        let x = if half == 2 { sub(x, lean) } else { [0, 1, 2].map(|k| x[k] + lean[k]) };
        let lift = if half == 2 { lean } else { [0.0; 3] };
        for (axis, w) in [(x, 0.0), (column(1), 0.0), (column(2), 0.0), (lift, 1.0)] {
            out.frames.extend(axis.map(|v| v as f32));
            out.frames.push(w);
        }
        out.positions.extend(points[i].map(|x| x as f32));
        out.refs.push((phase * 4) as i32 + if half == 0 { pieces.kinds[i] as i32 } else { 1 + half as i32 });
    };
    let mut turns = bent.iter().peekable();
    for i in 0..count {
        let half = turns.next_if(|&&b| b == i).is_some() as usize;
        put(i, half);
    }
    bent.iter().for_each(|&i| put(i, 2));
    let (place, up, cell) = pieces.center;
    let standing = Standing {
        placed: stand.text.clone(),
        stand,
        radius: pieces.radius,
        center: (at(&place), up, scale * cell),
        clear: pieces.clear,
        from: pieces.distance_points.iter().map(at).collect(),
        points,
        ups: pieces.ups,
        sizes,
        tops: pieces.tops,
        bent,
        written: None,
        sunk: false,
        faded: None,
        aimed: None,
    };
    (out, standing)
}

/// The camera's view this tick, for the view's reach: its axes, how wide it sees (VIEW_ROOM wider than the camera), and
/// how far a level reaches all round (cells)
struct View {
    axes: [f64; 9],
    tangents: [f64; 2],
    build: f64,
}

impl View {
    fn new(axes: [f64; 9], tangents: [f64; 2], build: f64) -> View {
        let wider = |t: f64| (t.atan() + VIEW_ROOM.to_radians()).min(VIEW_WIDEST.to_radians()).tan();
        View { axes, tangents: tangents.map(wider), build }
    }

    /// How far it's turned from a camera turned as `then`: its axis's or its up's turn, radians
    fn turned(&self, then: &[f64; 9]) -> f64 {
        let of = |c: usize| (0..3).map(|r| self.axes[3 * r + c] * then[3 * r + c]).sum::<f64>().clamp(-1.0, 1.0);
        of(1).acos().max(of(2).acos())
    }
}

impl Standing {
    /// Which points are shown: every piece's first, then the bent ones' second
    fn per_point(&self, of: impl Fn(usize) -> bool) -> Vec<bool> {
        (0..self.points.len()).chain(self.bent.iter().copied()).map(of).collect()
    }

    fn hide(&mut self, level: i64, drawn: &mut Drawn) {
        let shown = self.written.as_ref().is_some_and(|steps| steps.iter().any(|&s| s != 0));
        if !shown {
            return;
        }
        self.written = Some(vec![0; self.points.len()]);
        // Worked out again once it's shown, however little the camera has moved by then
        (self.faded, self.aimed) = (None, None);
        drawn.shown.push((level, None, self.per_point(|_| false)));
    }

    /// Its pieces sunk by how far each is from the camera (its own units; in its own cells: standing within fade[0],
    /// gone by fade[1]), down its up by its height. A piece the camera is in stays drawn.
    fn fade(&mut self, level: i64, camera: V3, fade: Option<[f64; 2]>, drawn: &mut Drawn) {
        if self.faded.is_some_and(|last| norm(sub(camera, last)) < FADE_MOVE * self.center.2) {
            return;
        }
        self.faded = Some(camera);
        let steps: Vec<i16> = match fade {
            // Nothing sinks: every piece stands
            None => vec![FADE_STEPS; self.points.len()],
            Some([near, far]) => (0..self.points.len())
                .map(|i| {
                    let distance = norm(sub(self.from[i], camera)) / self.sizes[i];
                    (smoothstep(far, near, distance) * FADE_STEPS as f64).round_ties_even() as i16
                })
                .collect(),
        };
        if self.written.as_ref() == Some(&steps) {
            return;
        }
        let was_sunk = std::mem::replace(&mut self.sunk, steps.iter().any(|&s| s < FADE_STEPS) && fade.is_some());
        let places = (was_sunk || self.sunk).then(|| {
            let place = |i: usize| {
                let sunk = (1.0 - steps[i] as f64 / FADE_STEPS as f64) * self.tops[i] * SUNK * self.sizes[i];
                [0, 1, 2].map(|k| (self.points[i][k] - sunk * self.ups[i][k]) as f32)
            };
            (0..self.points.len()).chain(self.bent.iter().copied()).flat_map(place).collect()
        });
        drawn.shown.push((level, places, self.per_point(|i| steps[i] > 0)));
        self.written = Some(steps);
    }

    /// Its pieces shown (with no fade, built out past the view's `build`) within that many of its cells round the point
    /// below the camera, so the drone flies on through what's built, and those the view sees from the camera out to the
    /// window (its own units)
    fn aim(&mut self, level: i64, camera: V3, window: f64, view: &View, drawn: &mut Drawn) {
        let (point, up, cell) = self.center;
        let height = dot(sub(camera, point), up);
        if let Some((eye, axes)) = &self.aimed {
            let nearest = height.hypot(view.build * cell);
            if view.turned(axes) + norm(sub(camera, *eye)) / nearest.max(1e-300) <= VIEW_TURN.to_radians() {
                return;
            }
        }
        self.aimed = Some((camera, view.axes));
        let reach = view::Reach {
            camera,
            axes: view.axes,
            tangents: view.tangents,
            window,
            center_point: point,
            center_up: up,
            near: view.build * cell,
        };
        let steps = view::shown(&self.from, &reach, FADE_STEPS);
        if self.written.as_ref() == Some(&steps) {
            return;
        }
        self.faded = None;
        drawn.shown.push((level, None, self.per_point(|i| steps[i] > 0)));
        self.written = Some(steps);
    }
}

impl Levels {
    pub fn new(shape: Arc<GiantShape>) -> Levels {
        Levels {
            shape,
            slots: BTreeMap::new(),
            giants: BTreeMap::new(),
            boundary: None,
            failed: BTreeSet::new(),
            asked: BTreeMap::new(),
            queued: BTreeMap::new(),
            on_workers: false,
            giants_built: false,
            giant_failures: 0,
            turns: (1, 1),
        }
    }

    /// How many levels are built and how many are giant
    pub fn counts(&self) -> (usize, usize) {
        (self.slots.values().flatten().count(), self.giants.len())
    }

    /// Which of its pieces' colors a level's have: each with frames takes the next, so they all still come round
    fn turn(&self, level: i64) -> i64 {
        level.div_euclid(self.turns.0).rem_euclid(self.turns.1)
    }

    fn standing(&self, level: i64) -> bool {
        self.slots.get(&level).is_some_and(|s| s.is_some())
    }

    /// Whether the giant levels are built on the workers: in flight, or once they've been built in a tick (a flight's
    /// start draws them at once), if the ground can and its builds there haven't kept failing
    fn giants_wait(&self, ground: &impl Ground, ask: &Ask) -> bool {
        ask.workers
            && (self.giants_built || ask.flying)
            && self.giant_failures < GIANT_FAILURES
            && ground.giants_apart()
    }

    /// A tick at the end of the drone's: the levels its height wants given objects, those never built or which it has
    /// moved off built (measured ahead of it as it flies), each put where it is in today's map and its pieces sunk, or
    /// with the view's reach, those the view sees shown; then the giant levels' windows. `owner`: the map's number in
    /// the pool. The motion is the map's, shared with its levels of design.
    pub fn tick(
        &mut self,
        ground: &impl Ground,
        look: &Look,
        motion: &mut Motion,
        owner: u64,
        ask: &Ask,
    ) -> Result<Drawn, String> {
        let began = Instant::now();
        let mut drawn = Drawn::default();
        let (stand, h) = (ground.stand().clone(), ground.height());
        let window = look.window * ask.sees;
        self.turns = (ground.step().max(1), look.phases.max(1));
        // The giant levels' builds finished on the workers, taken in first: a level they hand over is hidden below in
        // this same tick (sinking)
        self.take_giants(owner, &mut drawn);
        let exact_from = self.exact_ratio(look, window / h);
        let sizes = Sizes { ground, of: Default::default() };
        let (first, step, high) = (look.first, ground.step(), exact_from * h);
        let has_frames = |k: i64| (k - first).rem_euclid(step) == 0;
        let finest_cells = |h: f64| h / look.fade.map_or(look.fine, |fade| fade[1]);
        let mut wanted = sizes.between(first, finest_cells(h), 2.0 * high);
        if wanted.is_empty() {
            // The drone is above every level: the coarsest alone, if it's kept whole. It stands already, and from afar
            // it is what the map looks like.
            let size = sizes.at(first);
            let near = size.is_finite() && h.is_finite() && 0.0 < size && size < h;
            if near && ground.first_radius(first, look.build, window / size + look.margin).is_infinite() {
                wanted = vec![first];
            }
        }
        sizes.measure(&wanted);
        let (mut boundary, rising) = self.hand_over(&wanted, &sizes, high, first, &has_frames);
        let low = wanted.first().map_or(boundary, |&coarsest| coarsest.max(first));
        // Diving, a level past the boundary whose pieces the giant levels don't have yet stays instanced until they do
        // (sinking), the way a rising level waits for its instances
        let sinking: Vec<i64> = if self.giants_wait(ground, ask) && !wanted.is_empty() {
            let apart = |k: i64| first <= k && k < boundary && has_frames(k) && !self.giants.contains_key(&k);
            self.slots.iter().filter(|(k, s)| s.is_some() && apart(**k)).map(|(k, _)| *k).collect()
        } else {
            Vec::new()
        };
        let mut instanced = rising.clone();
        instanced.extend(&sinking);
        instanced.extend(wanted.iter().copied().filter(|&k| k >= boundary && has_frames(k)));
        let early = match wanted.last() {
            Some(&finest) if ask.workers && self.on_workers => {
                self.early(look, &sizes, motion.descent, h, high, exact_from, boundary, finest, &rising, &has_frames)
            }
            _ => BTreeMap::new(),
        };
        let early_keys: Vec<i64> = early.keys().copied().collect();
        sizes.measure(&early_keys);
        let keep: BTreeSet<i64> = instanced.iter().copied().chain(early_keys).collect();
        self.slots.retain(|&level, _| {
            let kept = keep.contains(&level);
            if !kept {
                pool().cancel((owner, LEVELS, level));
                drawn.freed.push(level);
            }
            kept
        });
        self.take_levels(motion, owner, ask.now, &mut drawn);
        // What was built where, in today's map: one whose world can't be placed any more is built again
        let mut places: BTreeMap<i64, (V3, f64)> = BTreeMap::new();
        for (&level, slot) in &mut self.slots {
            if let Some(built) = slot {
                match ground.place(&built.stand) {
                    Some(at) => _ = places.insert(level, at),
                    None => *slot = None,
                }
            }
        }
        // Where the drone is over the surface, and where it will be when a build asked for now is written (soon)
        let foot = ground.foot();
        let velocity = motion.velocity(&stand.text, foot, Some(ground.camera()), h, ask.now, ask.workers, |last| {
            let then = Stand { text: last.world.to_string(), levels: 0, world: None };
            ground.place(&then).unwrap_or(([f64::NAN; 3], f64::NAN))
        });
        // In flight, or once something is drawn, a level's builds go to the workers, if the ground's can: it stays as
        // it was built until the new one is taken in, in a later tick. A flight's start, or a map just made, builds
        // here, budget seconds a tick, as does a level whose last build there failed. (Not a flight with nothing drawn:
        // that's a fast dive that has outrun its builds, and the one built here waited for its level's tiles, being cut
        // on a worker for the floor: a tick of 1 to 5 s, in a third of the smooth Penrose monkey's dives.)
        let apart = ask.workers && (ask.flying || self.slots.values().any(|s| s.is_some()));
        let wait = if apart && self.on_workers { motion.wait(LEVELS) } else { 0.0 };
        let gone = velocity.map(|v| v * motion.travel(wait));
        let soon = [0, 1, 2].map(|k| foot[k] + gone[k]);
        let speed = norm(velocity);
        // Each level's lead along the flight, as far as the view looks that way: drifting backward or sideways, or
        // looking straight down, the drone sees round itself
        let facing = match &ask.eye {
            Some(eye) if apart && speed > 0.0 => {
                let back = [eye.axes[2], eye.axes[5], eye.axes[8]];
                (dot(back.map(|x| -x), velocity) / speed).max(0.0)
            }
            _ => 0.0,
        };
        let sight = ask
            .eye
            .filter(|_| look.fade.is_none())
            .and_then(|eye| Some(View::new(eye.axes, eye.tangents?, look.build)));
        let in_view = apart && self.on_workers && sight.is_some() && look.ahead > look.build;
        // Each level due its object: the early ones soonest wanted first, should the objects run out
        let mut soonest: Vec<i64> = early.keys().copied().collect();
        soonest.sort_by(|a, b| early[a].total_cmp(&early[b]));
        let mut levels = Vec::new();
        for &level in instanced.iter().chain(&soonest) {
            // (a sinking one is only kept drawn as it was: not built again)
            if sinking.contains(&level) {
                continue;
            }
            if !self.slots.contains_key(&level) {
                if self.slots.len() >= look.count {
                    continue;
                }
                self.slots.insert(level, None);
            }
            levels.push(self.level_now(ground, look, level, sizes.at(level), &early, window, &places));
        }
        let camera_soon = [0, 1, 2].map(|k| ground.camera()[k] + gone[k]);
        let tick = frames::Tick {
            h,
            q: ground.over(),
            soon,
            camera_soon,
            velocity,
            speed,
            facing,
            descent: motion.descent,
            n: stand.levels,
            margin: look.margin,
            build: look.build,
            ahead: look.ahead,
            first,
            in_view,
            wait: motion.wait(LEVELS),
            cost_cells: motion.costs.guess("parts", 1.0, COST_FIRST),
            cost_whole: motion.costs.guess("parts whole", 1.0, COST_FIRST),
        };
        let tunables = frames::Tunables {
            ink: INK,
            refresh: REFRESH,
            view_reach: VIEW_REACH,
            urgency_time: URGENCY_TIME,
            lead_most: LEAD_MOST,
            loops_stale: LOOPS_STALE,
        };
        // How many of the cells it stands on off a piece is last seen: with a fade it's gone by then, and with none a
        // level of cells so small isn't wanted under the drone
        let cells = look.fade.map_or(look.fine, |fade| fade[1]);
        for due in frames::due(&tick, &tunables, &levels) {
            if began.elapsed().as_secs_f64() > ask.budget {
                break;
            }
            let (level, size) = (due.level, sizes.at(due.level));
            // Round where the drone will be, two leads on along its flight; an early level's round where it will be
            // when it's wanted
            let ahead = match due.at {
                Some(at) => sub(at, tick.q),
                None if facing > 0.0 => {
                    let k = facing * (due.led * size).min(speed * LEAD_MOST) / speed;
                    [0, 1, 2].map(|i| gone[i] + 2.0 * (velocity[i] * k))
                }
                None if wait > 0.0 => gone,
                None => [0.0; 3],
            };
            let round = [0, 1, 2].map(|k| tick.q[k] + ahead[k]);
            // (what's too small to see is told from where the camera will be once it's built, not from the leads on that
            // it's built round: told from there, it was due again as soon as it stood)
            let eye = due.at.map_or(camera_soon, |_| [0, 1, 2].map(|k| ground.camera()[k] + ahead[k]));
            let seen = Seen::from(eye, cells);
            let key: Key = (owner, LEVELS, level);
            // A build still waiting is handed in again round the new point once that's "margin" of the level's cells
            // from where it was asked for, not built round where the drone was when it was asked, which in a fast glide
            // was up to 2 s and hundreds of cells back
            let near = self
                .queued
                .get(&level)
                .is_some_and(|(text, at)| *text == stand.text && norm(sub(round, *at)) < look.margin * size);
            if pool().pending(key) && (near || pool().running(key)) {
                pool().rate(key, due.priority);
                continue;
            }
            let (work, today, turn) =
                (ground.level(&self.shape, level, ahead, due.radius, seen), stand.clone(), self.turn(level));
            let bends = self.shape.shape.bend.is_some();
            let build = move || work().map(|pieces| points_of(pieces, today, turn, bends));
            if apart && ground.levels_apart() && !self.failed.contains(&level) {
                let work = Box::new(move || build().map(|built| Box::new(built) as Box<dyn std::any::Any + Send>));
                if pool().submit(key, due.priority, work) == Asked::Submitted {
                    self.asked.insert(level, ask.now);
                    self.queued.insert(level, (stand.text.clone(), round));
                    self.on_workers = true;
                }
                continue;
            }
            self.failed.remove(&level);
            pool().cancel(key);
            match build() {
                Ok((points, standing)) => {
                    places.insert(level, ([0.0; 3], 1.0));
                    self.slots.insert(level, Some(standing));
                    drawn.written.retain(|(k, _)| *k != level);
                    drawn.written.push((level, points));
                }
                // (one that fails here too stays as it was, and goes to a worker again next time: ended with it, the
                // flight ended for a level cut with no tiles near the drone)
                Err(error) => eprintln!("Eternal Tide: frames level {level} couldn't be built: {error}"),
            }
        }
        // Handed over from the boundary down: each rising level once its instances are built, or it has no frames, or
        // it's RISING_LATE behind
        while !wanted.is_empty() && boundary > low && sizes.at(boundary - 1) < high {
            let next = boundary - 1;
            if rising.contains(&next) && !(sizes.at(next) * RISING_LATE < high || self.standing(next)) {
                break;
            }
            boundary = next;
        }
        self.boundary = (!wanted.is_empty()).then_some(boundary);
        for (&level, slot) in &mut self.slots {
            let (Some(built), Some(&(offset, scale))) = (slot, places.get(&level)) else { continue };
            if level < boundary && !sinking.contains(&level) || !instanced.contains(&level) {
                // Rising, not handed over yet: built, but the giant levels still draw it; or early, not wanted yet
                built.hide(level, &mut drawn);
                continue;
            }
            if built.placed != stand.text {
                built.placed.clone_from(&stand.text);
                drawn.places.push((level, offset, scale));
            }
            let camera = sub(ground.camera(), offset).map(|x| x / scale);
            match &sight {
                Some(view) if level != first && built.radius > look.build => {
                    built.aim(level, camera, window / scale, view, &mut drawn);
                }
                _ => built.fade(level, camera, look.fade, &mut drawn),
            }
        }
        let giant: Vec<i64> =
            if wanted.is_empty() { Vec::new() } else { (first..boundary).step_by(step.max(1) as usize).collect() };
        self.giants_tick(ground, look, &sizes, motion.descent, exact_from, window, &giant, owner, ask, &mut drawn)?;
        Ok(drawn)
    }

    /// The boundary between giant levels and instanced ones, and the levels to rise. A level becomes giant once its
    /// cells are 2 exact_from drone heights (high: one), and instanced again under exact_from, once its instances are
    /// built (rising: every such level at once, the finest first, handed over in turn from the boundary down; climbing,
    /// one at a time, each waiting its build on a worker, fell behind, and the giant levels it left kept ever more
    /// pieces in the window)
    fn hand_over(
        &self,
        wanted: &[i64],
        sizes: &Sizes<impl Ground>,
        high: f64,
        first: i64,
        has_frames: &impl Fn(i64) -> bool,
    ) -> (i64, Vec<i64>) {
        let (Some(&coarsest), Some(&finest)) = (wanted.first(), wanted.last()) else {
            return (self.boundary.unwrap_or(first), Vec::new());
        };
        let kept = self.boundary.filter(|&b| coarsest <= b && b <= finest + 1);
        let mut boundary =
            kept.unwrap_or_else(|| wanted.iter().copied().find(|&k| sizes.at(k) < high).unwrap_or(finest + 1));
        while boundary <= finest && sizes.at(boundary) >= 2.0 * high {
            boundary += 1;
        }
        let low = first.max(coarsest);
        let mut rising = Vec::new();
        let mut next = boundary - 1;
        while next >= low && sizes.at(next) < high {
            rising.push(next);
            next -= 1;
        }
        // (a level with no frames has nothing to build before it's handed over)
        rising.retain(|&k| has_frames(k));
        (boundary, rising)
    }

    /// The levels built before they're wanted, each with how long until it is (s). Diving, the next finer ones, by the
    /// dive's rate: a level is wanted once the one a step coarser has cells of h / fade[1] (or `fine`). Climbing, the
    /// next giant levels to rise: each until its cells are under exact_from drone heights, so that it's handed over
    /// then (with no instances built, a rising level stayed giant up to RISING_LATE past that, its window outgrown by
    /// the view, then went over unbuilt), all those due within EARLY_TIME: climbing 25 levels a second, the next two
    /// came within 0.08 s, less than a build's wait.
    #[allow(clippy::too_many_arguments)]
    fn early(
        &self,
        look: &Look,
        sizes: &Sizes<impl Ground>,
        rate: f64,
        h: f64,
        high: f64,
        exact_from: f64,
        boundary: i64,
        finest: i64,
        rising: &[i64],
        has_frames: &impl Fn(i64) -> bool,
    ) -> BTreeMap<i64, f64> {
        let mut early = BTreeMap::new();
        if rate > 0.0 {
            // (a level's cells are ratio times the next finer's, one more for a chart's stretch)
            let span = (rate * EARLY_TIME / sizes.ground.ratio().ln()).ceil() as i64 + 1;
            let rises: Vec<i64> = (look.first.max(boundary - span)..boundary)
                .rev()
                .filter(|k| !rising.contains(k) && has_frames(*k))
                .collect();
            sizes.measure(&rises);
            for k in rises {
                let cell = sizes.at(k);
                let until = if cell > 0.0 { (cell / high).ln() / rate } else { 0.0 };
                if until <= EARLY_TIME {
                    early.insert(k, until.max(0.0));
                }
            }
        }
        if rate < 0.0 {
            let ratio = look.fade.map_or(look.fine, |fade| fade[1]);
            let step = sizes.ground.step();
            let soon_h = h * (rate * EARLY_TIME).exp();
            // Every level from the finest wanted now to the finest wanted then, the soonest first: those wanted then
            // alone, in a dive faster than their range in EARLY_TIME, left out the next few, each built only once
            // wanted and a tick late (the Godot host's headset, 65 levels a second: its finest levels unbuilt through
            // the whole dive, 14 December 2026)
            let soon = sizes.between(look.first, soon_h / ratio, 2.0 * exact_from * soon_h);
            for k in finest + 1..soon.last().copied().unwrap_or(finest) + 1 {
                if early.len() >= EARLY_MOST {
                    break;
                }
                if has_frames(k) {
                    let cell = sizes.at(k - step);
                    let until = if cell > 0.0 { ((ratio * cell / h).ln() / rate).max(0.0) } else { EARLY_TIME };
                    early.insert(k, until);
                }
            }
        }
        early
    }

    /// exact_from, or more if the window (drone heights) is so wide next to it that a giant level's pieces in it
    /// wouldn't all be standing in full: instanced, those sink by how far they are, and in the window every piece
    /// stands, so where they're handed over every piece in the window has to be within fade[0] cells (with no fade,
    /// within the cells it was built out to, less how far the drone may have moved since)
    fn exact_ratio(&self, look: &Look, window: f64) -> f64 {
        let standing = look.fade.map_or(look.build - look.margin, |fade| fade[0]);
        let room = (standing - self.shape.reach[0].max(self.shape.reach[1]) - 0.5).max(0.5);
        look.exact_from.max(window / room)
    }

    /// The workers' levels finished since the last tick, written into their objects (one no longer instanced dropped)
    fn take_levels(&mut self, motion: &mut Motion, owner: u64, now: f64, drawn: &mut Drawn) {
        for done in pool().finished(owner, LEVELS) {
            let level = done.key.2;
            if let Some(asked) = self.asked.remove(&level) {
                motion.took(LEVELS, now - asked);
            }
            let found =
                done.result.and_then(|b| b.downcast::<(Points, Standing)>().map_err(|_| "not a level's pieces".into()));
            match found {
                Ok(found) => {
                    let (points, standing) = *found;
                    let whole = standing.radius.is_infinite();
                    let (kind, units) =
                        if whole { ("parts whole", 1.0) } else { ("parts", standing.radius * standing.radius) };
                    motion.costs.took(kind, Some(done.ran), units);
                    if let Some(slot) = self.slots.get_mut(&level) {
                        *slot = Some(standing);
                        drawn.written.push((level, points));
                    }
                }
                Err(error) => {
                    eprintln!("Eternal Tide: frames level {level}'s build failed on a worker: {error}");
                    self.failed.insert(level);
                }
            }
        }
    }

    /// A level as the tick's question has it: its cells, its early time, how far the first reaches, and its last build
    #[allow(clippy::too_many_arguments)]
    fn level_now(
        &self,
        ground: &impl Ground,
        look: &Look,
        level: i64,
        size: f64,
        early: &BTreeMap<i64, f64>,
        window: f64,
        places: &BTreeMap<i64, (V3, f64)>,
    ) -> Level {
        let first_radius =
            if level == look.first { ground.first_radius(level, look.build, window / size + look.margin) } else { 0.0 };
        let built = self.slots.get(&level).and_then(|s| s.as_ref()).zip(places.get(&level)).map(
            |(standing, &(offset, scale))| {
                let (center, up, cell) = standing.center;
                Built {
                    level,
                    n: standing.stand.levels,
                    radius: standing.radius,
                    spare: 0.0,
                    center,
                    up,
                    cell,
                    offset,
                    scale,
                    clear: standing.clear,
                }
            },
        );
        Level { level, size, early: early.get(&level).copied(), first_radius, rolled: None, built }
    }

    /// The giant levels' builds finished on the workers, taken in
    fn take_giants(&mut self, owner: u64, drawn: &mut Drawn) {
        for done in pool().finished(owner, GIANTS) {
            let found = done
                .result
                .and_then(|b| b.downcast::<(GiantBuild, Vec<Meshed>)>().map_err(|_| "not giant levels".into()));
            match found {
                Ok(found) => {
                    self.giant_failures = 0;
                    self.land(found.0, found.1, drawn);
                }
                Err(error) => {
                    self.giant_failures += 1;
                    eprintln!("Eternal Tide: the giant levels' build failed on a worker: {error}");
                }
            }
        }
    }

    /// A build of giant levels taken in, each replacing the one the level had
    fn land(&mut self, build: GiantBuild, levels: Vec<Meshed>, drawn: &mut Drawn) {
        let build = Arc::new(build);
        for (level, reach, size, laid) in levels {
            let was = self
                .giants
                .insert(level, Giant { build: build.clone(), reach, faces: laid.is_some(), size, placed: None });
            if laid.is_some() || was.is_some_and(|was| was.faces) {
                drawn.giants.retain(|(k, ..)| *k != level);
                drawn.giants.push((level, self.turn(level), laid));
            }
        }
    }

    /// The giant levels' pieces, each level's in a window of its own, built again when the view will reach past it
    /// CLIMB_LEAD s from now (climbing, the view grows; no further than its reach while the level stays giant, its
    /// cells at least exact_from drone heights), or with faces in it, when the drone has shrunk or moved so far that
    /// its faces near the camera are too far from its middle for their float32 corners; one gone as it rises; and each
    /// put where it is in today's map. Loops don't build them: they only scale them. One build at a time on the
    /// workers, of every level due.
    #[allow(clippy::too_many_arguments)]
    fn giants_tick(
        &mut self,
        ground: &impl Ground,
        look: &Look,
        sizes: &Sizes<impl Ground>,
        rate: f64,
        exact_from: f64,
        window: f64,
        levels: &[i64],
        owner: u64,
        ask: &Ask,
        drawn: &mut Drawn,
    ) -> Result<(), String> {
        let wanted = |k: i64| levels.first().zip(levels.last()).is_some_and(|(a, b)| (*a..=*b).contains(&k));
        self.giants.retain(|&level, giant| {
            let kept = wanted(level) && (level - look.first).rem_euclid(ground.step()) == 0;
            if !kept {
                drawn.giants.retain(|(k, ..)| *k != level);
                if giant.faces {
                    drawn.giants.push((level, 0, None));
                }
            }
            kept
        });
        let (camera, h, growth) = (ground.camera(), ground.height(), view_growth(rate));
        // Due: never built, outgrown soon, or its faces too far from its middle (every level of a build is that far
        // from it: measured once a build)
        let mut places: BTreeMap<usize, Option<(V3, f64)>> = BTreeMap::new();
        let mut due = Vec::new();
        for &level in levels {
            let Some(giant) = self.giants.get(&level) else {
                due.push(level);
                continue;
            };
            let build = &giant.build;
            let at = *places.entry(Arc::as_ptr(build) as usize).or_insert_with(|| ground.place(&build.stand));
            let Some((offset, scale)) = at else {
                due.push(level);
                continue;
            };
            let local = sub(camera, offset).map(|x| x / scale);
            let distance = norm(sub(local, build.center));
            // (the view while it stays giant: until its cells are exact_from drone heights)
            let grown = growth.min((giant.size * scale / (exact_from * h)).max(1.0));
            let covers = distance + grown * ask.sees / scale <= giant.reach;
            let close = build.view.max(SHELL_STEP * distance) <= OVERBUILT * window / scale;
            if !covers || (giant.faces && !close) {
                due.push(level);
            }
        }
        let key: Key = (owner, GIANTS, 0);
        let here = !self.giants_wait(ground, ask);
        if !due.is_empty() && (here || !pool().pending(key)) {
            sizes.measure(&due);
            let views = (growth * growth).clamp(VIEWS_LEAST, VIEWS_MOST);
            let window_of = |k: i64| window.max((LEVEL_CELLS * sizes.at(k)).min(views * window));
            let windows = due.iter().map(|&k| (k, window_of(k), sizes.at(k))).collect();
            let work = ground.giants(&self.shape, windows, window);
            let build = GiantBuild { stand: ground.stand().clone(), center: camera, view: window };
            let make =
                move || Ok::<_, String>((build, work()?.into_iter().map(meshed).collect::<Result<Vec<_>, _>>()?));
            if here {
                let (build, levels) = make()?;
                self.land(build, levels, drawn);
                self.giants_built = true;
            } else {
                let work = Box::new(move || make().map(|made| Box::new(made) as Box<dyn std::any::Any + Send>));
                pool().submit(key, GIANT_PRIORITY, work);
            }
        }
        let text = &ground.stand().text;
        for (&level, giant) in &mut self.giants {
            if !giant.faces || giant.placed.as_ref() == Some(text) {
                continue;
            }
            let build = &giant.build;
            let at = *places.entry(Arc::as_ptr(build) as usize).or_insert_with(|| ground.place(&build.stand));
            if let Some((offset, scale)) = at {
                giant.placed = Some(text.clone());
                let middle = [0, 1, 2].map(|k| offset[k] + scale * build.center[k]);
                drawn.giant_places.push((level, middle, scale));
            }
        }
        Ok(())
    }
}

/// A giant level built: its level, its window, its cells' size then, and its faces laid out as a mesh, each vertex's
/// look its piece's number (None: nothing in the window)
type Meshed = (i64, f64, f64, Option<Laid>);

fn meshed(level: mesh_giants::Level) -> Result<Meshed, String> {
    let laid = level.faces.map(|(corners, faces, pieces)| {
        let looks: Vec<u32> = pieces.iter().map(|&piece| piece as u32).collect();
        Laid::new(corners.iter().map(|&x| x as f32).collect(), &faces, &looks, false)
    });
    Ok((level.level, level.reach, level.size, laid.transpose()?))
}
