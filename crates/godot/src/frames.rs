//! A surface map's 3D frames in Godot (the add-on's parts.py on a flat-faced map): posts on a level's lattice points
//! and beams or arches on the edges between them, a level of them for each scale the drone sees, from the finest
//! (its cells Piece Size's share of the drone's height) to those whose cells are exact_from drone heights. Each level is
//! built round the lattice point below the drone out to Piece Size's reach of its cells (the coarsest kept whole when
//! it's small; capped by the device's reach, and every level alike less far when they'd draw more pieces than the
//! device's ceiling), on
//! the main thread within the add-on's budget a tick as Blender builds a flat map's, rated by the core's
//! frames::due(), and drawn as instances of its pieces' solids (its posts' and its beams' MultiMeshes, those in
//! the view: view.rs; each piece in the coarsest of its solid's levels of detail the host's limit allows from wherever
//! the drone comes before the level's built again) placed by one transform, exact from the anchor at any depth. With no
//! fade (every one of the exported maps) every piece stands, as in Blender.
//!
//! The giant levels (cells past exact_from drone heights) are each the faces of its pieces that reach a window round
//! the camera, worked out exactly and cut to it on a thread of their own (mesh_giants: a level's window built again
//! before the view outgrows it), drawn as one mesh placed by its build's transform; a level handed over to them stays
//! instanced until its window lands (sinking).
//!
//! A substitution rule's map (Penrose, Darb-i Imam) the same way, with the engine's calls for a rule: its frames stand
//! on the corners and edges of a level's tiles (sub_pieces::build, round the corner nearest the drone's foot), on every
//! level_step-th level only (Penrose's every other one, phi^2 apart: on every level they were dense), a level's cells
//! its tiles' edge there, as small or big as a smooth map's uneven corner makes them (Surface::rule_cell). Its levels'
//! tiles come from the map's kept levels, which the floor's workers cut and share, so every build is on the level
//! builder's thread (never on the frame's: a level's tiles may wait for a cut), and its giant levels' windows are
//! sub_giants::build on theirs. The pieces come out as a cells map's, and are instanced and placed the same way.
//!
//! A sphere map's (ErSphere: the cube or the icosahedron) the same way again, with the engine's calls for its layout
//! (the third lattice kind, [`Lattice::Sphere`]; the two layouts' calls differ only in their chart's, so
//! [`SphereWorld`] matches on the world once for each and the scheduling is the same): a level's cells measured at the
//! anchor in batches and kept by world text (cell_sizes, [`SphereKept`]), its pieces built round the lattice point
//! nearest the point below the camera (sphere_pieces::build, sphere_ico_pieces::build) on the level builder's thread,
//! its giant levels' windows (sphere_giants::build, sphere_ico_giants::build) on theirs, each thread with a world of
//! its own made from the text and its placers (the decimal places a coarse level's point is put at), and a build of
//! another world placed by its layout's transform: exact from the two anchors, so a loop or a recenter doesn't move a
//! piece. The pieces come out as a cells map's too.
//!
//! A worker's builds (a substitution map's, a smooth map's: the add-on's too) are led as the add-on's: round where the
//! drone will be when the build lands (its wait, measured asked to taken) and on along its flight as far as the camera
//! looks that way. With the host's View Reach on, each is then built out ahead, as far as its pieces are Piece Size
//! (the add-on's view reach, there always on: its aim() shows of them what the camera sees, here view.rs sends that
//! alone), under a ceiling of its own (Here::ahead_most, budget()): the frames round the drone are those without it,
//! and in a flight too fast for the builder to do both, they alone are built. Its far edge goes with the drone (ahead.rs).
//!
//! A level's build still waiting for the builder's thread is asked again round the newer point once the drone has gone a
//! share of its reach (map::FRESH) from where it was asked, in place in the queue (the add-on's replace).
//!
//! Not yet: a fade's sinking.

use crate::map::Map;
use crate::map::{field, number};
use crate::mesh_data::{MeshBuilder, MeshData};
use eternal_tide_engine::below::{Below, World, below_from};
use eternal_tide_engine::chart::{Chart, V3};
use eternal_tide_engine::frames as due;
use eternal_tide_engine::layout::Solids;
use eternal_tide_engine::levels::{self, Levels};
use eternal_tide_engine::mesh::{Key, Mesh, Whole};
use eternal_tide_engine::mesh_giants::{self, GiantShape};
use eternal_tide_engine::mesh_pieces::{self, Pieces};
use eternal_tide_engine::motion::Motion;
use eternal_tide_engine::settle;
use eternal_tide_engine::smooth::Stop;
use eternal_tide_engine::solids::{Measures, Piece, opening};
use eternal_tide_engine::sphere_ico::{self, IcoWorld};
use eternal_tide_engine::sphere_ico_pieces::{self, IcoLazyPlacer, Icosahedron};
use eternal_tide_engine::sphere_pieces::{self, Cube, LazyPlacer};
use eternal_tide_engine::sphere_plan::Below as CubeBelow;
use eternal_tide_engine::sphere_world::{self as cube_world, World as CubeWorld};
use eternal_tide_engine::{sphere_giants, sphere_ico_giants, sub_giants, sub_pieces};
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, ImporterMesh, MeshInstance3D, MultiMesh, MultiMeshInstance3D, Node3D, Shader, ShaderMaterial,
};
use godot::prelude::*;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::Instant;

mod ahead;
mod builder;
mod frames_map;
mod gates;
mod giants;
mod inside;
mod layout;
mod solids;
mod sphere_worlds;
pub(crate) mod view;
use builder::*;
pub use frames_map::{FramesMap, load};
use giants::*;
use layout::*;
pub use solids::Solid;
pub(crate) use solids::let_go_solids;
use solids::*;
pub use sphere_worlds::SphereKept;
use sphere_worlds::*;
use view::{Bound, Seen};

/// A level's instances in grid() x grid() chunks of each kind across the surface (write()): the more of them, the
/// fewer floats sent as the view turns or the drone dives, in more draw calls. One: only the pieces in the view are
/// drawn whatever it is (view.rs), and in the headset 3 x 3 took 160 and 238 more draw calls (25 December 2026,
/// TODO.md). Set before a map is loaded (a test's --frames-grid: the slots made then keep their count).
static GRID: AtomicUsize = AtomicUsize::new(1);

fn grid() -> usize {
    GRID.load(Ordering::Relaxed)
}

/// The chunks a side from now on (1 to 16): for the maps loaded after
pub fn set_grid(chunks: usize) {
    GRID.store(chunks.clamp(1, 16), Ordering::Relaxed);
}

/// A headset eye's pixels a radian (20 a degree), which the level of detail's error is told in
pub(crate) const PIXELS_A_RADIAN: f64 = 1146.0;

/// The host's Plainer Far Frames: the pixels of a headset's eye a coarser solid's surface may be off from the full
/// one's (Here::lod). A headset's GPU goes with the triangles sent (some 4 ms a million, 2026-12-04), and a plane map's
/// are mostly its pieces a little way off, 128 to 256 pixels across: at 14 the beam's 56 triangles of its 112 stand
/// from some 4.5 of its lengths away, under some 256 pixels across ("visibly more angular there").
pub const FAR_PIXELS: f64 = 14.0;

/// What a host tells its frames, ErSurfaceMap's and ErSphere's alike (each one's #[func]s a line into this; three
/// commits of 16 December each changed both hosts' copies): Piece Size (pixels of a headset's eye), the furthest a
/// level is built (cells, the device's; infinite: none), the device's ceiling (pieces; 0: none), and the pixels a
/// coarser solid may be off by (Plainer Far Frames' FAR_PIXELS, a test's --frames-lod; 0: every piece in full); and
/// with View Reach on the ceiling of what's built ahead too, in place of the other
#[derive(Clone, Copy, Debug)]
pub struct HostSettings {
    pub piece_px: f64,
    pub reach_most: f64,
    pub pieces_most: f64,
    pub ahead_most: f64,
    pub lod: f64,
}

impl Default for HostSettings {
    fn default() -> Self {
        HostSettings {
            piece_px: crate::PIECE_PX,
            reach_most: f64::INFINITY,
            pieces_most: 0.0,
            ahead_most: 0.0,
            lod: 0.0,
        }
    }
}

impl HostSettings {
    /// Piece Size, pixels (4 to 400; not a number: the default)
    pub fn set_piece_px(&mut self, pixels: f64) {
        self.piece_px = if pixels.is_finite() { pixels.clamp(4.0, 400.0) } else { crate::PIECE_PX };
    }

    /// The furthest a level is built, cells (0 or less: no limit)
    pub fn set_reach_most(&mut self, cells: f64) {
        self.reach_most = if cells > 0.0 { cells } else { f64::INFINITY };
    }

    /// The ceiling, thousands of pieces (0 or less: none)
    pub fn set_pieces_most(&mut self, thousands: f64) {
        self.pieces_most = if thousands > 0.0 { 1000.0 * thousands } else { 0.0 };
    }

    /// The ceiling with View Reach on, thousands of pieces (0 or less: none)
    pub fn set_ahead_most(&mut self, thousands: f64) {
        self.ahead_most = if thousands > 0.0 { 1000.0 * thousands } else { 0.0 };
    }

    /// Plainer Far Frames on or off
    pub fn set_far_arches(&mut self, on: bool) {
        self.lod = if on { FAR_PIXELS } else { 0.0 };
    }

    /// The pixels a coarser solid may be off by (a test's)
    pub fn set_lod(&mut self, pixels: f64) {
        self.lod = pixels.max(0.0);
    }

    /// A level's reach in its cells by Piece Size (Here::piece_cells)
    pub fn piece_cells(&self) -> f64 {
        PIXELS_A_RADIAN / self.piece_px
    }
}

/// The share of the drone's height a level's pieces' levels of detail are chosen for (the eye's least height over the
/// surface till the level is laid out again: frames' Slot.eye)
const EYE_SHARE: f64 = 0.5;

/// The angle (radians) a coarser solid's error may fill on the screen at so many pixels; 0: full detail everywhere
fn detail_angle(pixels: f64) -> f64 {
    if pixels > 0.0 { pixels / PIXELS_A_RADIAN } else { 0.0 }
}

/// An instance's floats in a MultiMesh's buffer: its 3 x 4 transform, then its custom data (its bend and its number:
/// instances())
const INSTANCE_FLOATS: usize = 16;
/// Diving, the levels wanted within this long are built before they are, this many at most
const EARLY_TIME: f64 = 0.4;
const EARLY_MOST: usize = 2;
/// The furthest ahead of a dive a level is built early (s), and how many builds' times a build asked now takes to
/// land (the builder is partway through one when it's asked)
const EARLY_HORIZON: f64 = 4.0;
const LANDING_BUILDS: f64 = 1.5;

/// Whether a level no longer among a dive's early ones keeps what's built of it, and its waiting build: it was
/// early within the early levels' furthest horizon (how long ago, s; None: never), and the drone hasn't turned to
/// climb since (its descent, heights a second: under 0 diving). So a dive that stops for a moment goes on with the
/// levels it had built ahead, and one that ends lets them go that long after.
fn held(early: Option<f64>, descent: f64) -> bool {
    descent <= 0.0 && early.is_some_and(|ago| ago <= EARLY_HORIZON)
}

/// The level builder's threads (LevelBuilder::new())
const BUILDERS: usize = 1;

fn builders() -> usize {
    static ASKED: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        crate::user_args()
            .iter()
            .find_map(|a| a.strip_prefix("--builders=").and_then(|n| n.parse().ok()))
            .filter(|&n: &usize| (1..=8).contains(&n))
            .unwrap_or(BUILDERS)
    })
}

/// Whether the builds are led by the flight: early in a dive, and round where the drone will be when they land. Not with
/// --no-lead among a test's arguments, whose picture then doesn't go by how fast the machine is
fn led() -> bool {
    static LED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *LED.get_or_init(|| !crate::user_args().iter().any(|a| a == "--no-lead"))
}

/// A level's build longer than this (s) is said in the log (the builder's thread: "SLOW BUILD")
const SLOW_BUILD: f64 = 0.3;
/// Levels whose cells are measured at a time going finer: a level's size is the same to the last bits only in the same
/// batch, so the batches are the add-on's
const LEVEL_BATCH: i64 = 8;
/// A sphere's level whose cells are more than this many powers of 2 of a unit has no size in floats (the add-on's
/// cell_sizes() raises): never measured, its cells taken as infinite
const FLOAT_LEVELS: i64 = 1000;
/// A sphere's giant level whose window is more than this many of its cells (by the add-on's measure in add_levels(),
/// from the finest level's cells) isn't asked of its layout's giants: next to a cube corner the chart pinches the
/// finest level's cells and a coarse level's window came to 1e13 of its cells, a lattice no walk finishes (the add-on's
/// MemoryError). Its window is taken in with no faces. (The icosahedron's corners pinch too, less: the same guard.)
const GIANT_CELLS_MOST: f64 = 64.0;

/// A level's last build: the pieces (in their own units from the point built round), the world it was built in (a
/// surface map's, and its levels: a sphere's is its text) and where that world's map is in today's (for today's text:
/// offset, scale)
struct Built {
    pieces: Pieces,
    world: Option<Arc<World>>,
    levels: i64,
    placed: Option<(String, V3, f64)>,
    /// What it was built from (drawn()): its world's text, and on a substitution map the drone's foot it was built
    /// round (map units of that world) and the corner nearest it (its face and ring offset from the face's root), on a
    /// sphere the camera it was asked for (map units of that world) and the lattice point nearest the point below it
    text: String,
    foot: Option<V3>,
    corner: Option<(i64, [i64; 4])>,
    camera: Option<V3>,
    key: Option<Vec<String>>,
    /// The cells a cells map's level's reach was counted in (frames::eased())
    eased: Option<f64>,
    /// Whether it was built out ahead (View Reach: ahead.rs), and so is drawn no further than its edge
    far: bool,
}

/// The map's frames as drawn: the level objects, the boundary between the giant levels and the instanced ones, and the
/// last tick's numbers (stats())
pub struct Frames {
    /// The node's class, which its warnings name
    host: &'static str,
    /// The pieces' shader seen from over the surface and from under it (under_shader()), and from over it without the
    /// faces turned away (inside.rs); the closed pieces' material (the giant levels' own always has both sides: the
    /// open pieces' too, and a level's with an eye inside a piece), and which shader each of the two has; whether the
    /// camera is under the surface, and whether the frames are cut at their ground then (not for a test that shows
    /// what the cut is for: set_cut())
    shaders: [Gd<Shader>; 3],
    material: Gd<ShaderMaterial>,
    painted: [usize; 2],
    under: bool,
    grounded: bool,
    /// Every face drawn from both sides whatever the eyes (a test's: set_both())
    both: bool,
    slots: Vec<Slot>,
    /// Each solid's levels of detail (details()), the full one first, and the level objects' bins for them
    meshes: Vec<Vec<Detail>>,
    /// Each solid's part under its ground (under_ground()), drawn in place of every level of detail from under the
    /// surface
    under_meshes: Vec<Option<Gd<ArrayMesh>>>,
    /// Each solid's bounds, for its pieces' balls (view.rs: the pieces outside the view aren't sent to be drawn)
    bounds: Vec<Bound>,
    /// And its faces, for whether an eye is inside a piece (inside.rs)
    faces: Vec<inside::Faces>,
    /// Whether the host says where the eyes are every frame (look()): a write then waits for it. The ticks since it
    /// last did, how fast the view turns, and what the looks have done.
    looking: bool,
    unlooked: u32,
    turning: view::Turning,
    pub view: ViewStats,
    bins: Bins,
    boundary: Option<i64>,
    giants: Giants,
    /// A smooth map's instanced levels, and a substitution map's, are built on a thread of their own (made the first
    /// time one's asked)
    builder: Option<LevelBuilder>,
    pub shown: usize,
    pub pieces: usize,
    /// The instanced levels wanted this tick with nothing built round the drone yet (pieces_text()'s "unbuilt")
    pub unbuilt: usize,
    /// How many levels finer the finest wanted level is than the finest with something built (pieces_text()'s
    /// "behind": 0, the frames are with the drone)
    pub behind: i64,
    /// A level's build's time lately (s, the builder's thread's own: smoothed), what a dive's early levels are led by
    pub ran_mean: f64,
    /// The time between ticks lately (s, smoothed): a worker's build lands at a tick
    tick_mean: f64,
    /// How long the frames have been behind the drone since the map began (s: the ticks with behind over 0), and
    /// the sum of behind over that time (levels times s): pieces_text()'s, for a flight's log
    pub behind_time: f64,
    pub behind_sum: f64,
    behind_at: Option<Instant>,
    /// A substitution map's builds that found no corner near the drone (asked again, as the add-on's are)
    pub again: u64,
    /// Built levels hidden for a tick because their place about the camera isn't a number in Godot's floats (one built
    /// so many levels away that today's map can't say where it is), summed over the ticks: drawn()'s "unplaced". None
    /// met in any flight so far (sphere_frames_flight.gd fails on one): exact places would be owed if one were.
    pub unplaced: u64,
    /// The device's ceiling at the first tick (Here's most and reach_most: pieces, cells), for the stats: the headset
    /// once began at the screen's, its xr not made yet at the first map's load (16 December 2026), and
    /// quest_battery.sh checks the start's
    pub start_ceiling: (f64, f64),
    /// The ticks' time (ms): all of them, the most a tick took, the most a build took and the last tick's
    pub ticks: u64,
    pub total_ms: f64,
    pub most_ms: f64,
    pub most_build_ms: f64,
    pub last_ms: f64,
    /// The last tick's writes of its instanced levels (ms)
    pub write_ms: f64,
    /// The budget's cut (budget_cut()): every instanced level built out to CUT_STEP^-cut of its reach (Piece Size's,
    /// the device's cap); the pieces the levels built would draw built out to their reach (the last tick's estimate);
    /// and how many times the cut has changed
    cut: i32,
    /// The same of what's built ahead (View Reach), by its own ceiling
    ahead_cut: i32,
    pub unbudgeted: f64,
    pub cuts: u64,
    /// The last tick's point below the camera and the way it looks (map units), for the stats (stands()), and when it was
    looks: Option<(V3, V3)>,
    ticked: Instant,
}

/// What the looks have done (Frames::look()): how many, their time (ms: all, the most, the last), the chunks sent
/// again and their floats, the levels whose pieces were chosen again, the times a host stopped giving the view; and
/// the last one's: the pieces written in the levels shown, those sent to be drawn, its margin (rad; NaN: no view,
/// everything drawn)
#[derive(Default, Clone, Copy)]
pub struct ViewStats {
    pub looks: u64,
    /// The levels drawn from both sides for an eye inside a piece (inside.rs), summed over the looks
    pub open: u64,
    pub total_ms: f64,
    pub most_ms: f64,
    pub last_ms: f64,
    pub sends: u64,
    pub floats: u64,
    pub chosen: u64,
    pub dropped: u64,
    pub written: usize,
    pub drawn: usize,
    pub margin: f64,
    /// A test's check (set_view_check()): every look gone over a piece at a time, and the pieces in the view that
    /// weren't drawn, summed (0, always)
    pub check: bool,
    pub missed: u64,
    /// The same check against each eye's own view as the host gave it (the first eye's, then the others'): the
    /// pieces its view reached, and those of them not drawn (0, always), summed
    pub eyes: [(u64, u64); 2],
}

impl Frames {
    /// The last tick's writes (ms): its instanced levels' and its giant levels' meshes
    pub fn writes_ms(&self) -> (f64, f64) {
        (self.write_ms, self.giants.write_ms)
    }

    /// The share of its reach every instanced level is built out to (the budget's: 1 under it)
    pub fn reach_share(&self) -> f64 {
        CUT_STEP.powi(-self.cut)
    }

    /// The instanced pieces drawn, as the stats say them: with the budget's cut, how far the levels reach and what
    /// they'd draw without it
    pub fn pieces_text(&self) -> String {
        let pieces = if self.cut == 0 {
            format!("{} pieces", self.pieces)
        } else {
            format!(
                "{} pieces (reach x{:.2}, {:.0} without the budget, {} changes)",
                self.pieces,
                self.reach_share(),
                self.unbudgeted,
                self.cuts
            )
        };
        // (the levels wanted now with nothing built round the drone yet: the frames behind it, a flight's log's count)
        let pieces = if self.unbuilt > 0 {
            format!("{pieces}, {} unbuilt {} behind", self.unbuilt, self.behind)
        } else {
            pieces
        };
        // (and since the map began: how long behind, and levels times seconds)
        if self.behind_time > 0.0 {
            format!("{pieces}, behind for {:.1} s ({:.1} level s)", self.behind_time, self.behind_sum)
        } else {
            pieces
        }
    }
}

/// The budget's steps (Here::most): a level's reach this many times the next one's, the eighth root of 2 (its pieces
/// some 19% more). A changed reach builds every instanced level again (frames::due builds a level whose radius isn't
/// the one it asks for), so the reach moves only by whole steps, never with every tick's count; and finer than the
/// fourth root, the pieces drawn come nearer the budget (on average some 92% of it for 85%).
const CUT_STEP: f64 = 1.090_507_732_665_257_7;
/// A cut grows back a step only with this much of a step to spare (some 9% of the pieces), so a count at the edge of
/// a step (a level built round another point, a level more or less in a dive) doesn't move it back and forth
const CUT_ROOM: f64 = 0.5;
/// The most steps cut: a sixteenth of the reach
const CUT_MOST: i32 = 32;
/// The most of the ceiling the whole levels' pieces take from the others'. A level kept whole doesn't shrink with the
/// budget, and on a mesh of 4,000 faces the first alone was the headset's ceiling (on one of 13,000 a screen's): nothing was
/// left, and every other level was cut to a sixteenth of its reach, hardly a frame near the drone till the first turned
/// giant, 12 loops down (the code review of 25 December 2026). So there more is drawn than the ceiling, by half of it at the
/// most: the far frames stay, as the user wants them, "always visible"
const WHOLE_MOST: f64 = 0.5;
/// Where the budget starts a map's levels (cells, under a ceiling): what Detail 70% gave them in the headset before
/// Piece Size (14 x 0.7), grown back from as the budget finds room
const START_REACH: f64 = 9.8;

/// The budget's cut (steps of CUT_STEP less reach) from cut, for most pieces drawn at most (0: no budget), when the
/// levels built out to their reach would draw fixed pieces whatever their reach (those kept whole, WHOLE_MOST of most at the
/// most) and growing pieces more that go with its square: the fewest steps that keep under most if it's over, and back
/// toward none only with CUT_ROOM of a step to spare
fn budget_cut(cut: i32, most: f64, fixed: f64, growing: f64) -> i32 {
    if !(most > 0.0 && growing > 0.0) {
        return 0;
    }
    // (the reach that would draw most, in steps; under none if it's over 1)
    let share = ((most - fixed.min(WHOLE_MOST * most)) / growing).sqrt();
    let steps = -share.ln() / CUT_STEP.ln();
    let over = steps.ceil().clamp(0.0, CUT_MOST as f64) as i32;
    let room = (steps + CUT_ROOM).ceil().clamp(0.0, CUT_MOST as f64) as i32;
    cut.clamp(over, room)
}

/// What the tick needs of the map this frame: what the frames stand on, the world now (its text, and its level: a
/// surface map's levels, a sphere's n), the camera (map units), the drone's height over the surface and the clip end
/// (map units)
pub struct Here<'a> {
    pub on: Lattice<'a>,
    pub text: &'a str,
    pub levels: i64,
    pub camera: V3,
    /// The way the camera looks (a unit vector, the map's axes): what a build's lead along the flight goes by
    pub forward: V3,
    pub h: f64,
    pub clip_end: f64,
    /// The host's Piece Size (A1 step 4: one rule for every level, the user's of 12 December 2026), as cells: a piece
    /// is drawn while it's that many pixels of a headset's eye or more, so each level is built out to this many of its
    /// own cells round the drone (where its pieces are that size) and is wanted while its cells are this share of the
    /// drone's height or more (straight below, that size): PIXELS_A_RADIAN over the pixels. (Before Piece Size, 16
    /// December 2026: the map's "build" times the host's Detail for the first, its "fine" for the second: 9.8 cells
    /// against 32 in the headset)
    pub piece_cells: f64,
    /// The furthest a level is built, cells (the device's, main.gd's; infinite: no limit): the headset's builds were
    /// over twice as long at Piece Size's reach under its ceiling (some 15 cells for 9.8), and the smooth Darb torus's
    /// frames fell 7.5 s behind in a fast dive for 3.5 (16 December 2026): till the builder is quicker it keeps the
    /// reach Detail 70% gave it, the finest level Piece Size's all the same
    pub reach_most: f64,
    /// The host's View Reach: whether a worker's levels, built round the drone as far as they are without it, are then
    /// built out ahead to where their pieces are Piece Size (piece_cells, past reach_most: the add-on's view reach)
    pub reach: bool,
    /// The most instanced pieces drawn (the host's, by the device: a ceiling, no longer a setting); 0: no limit
    pub most: f64,
    /// And with what's built ahead (View Reach): a ceiling of its own, so the frames round the drone are never given up
    /// for those far off
    pub ahead_most: f64,
    /// The pieces' level of detail: the pixels of a headset's eye a coarser solid's surface may be off from the full
    /// one's (the host's Plainer Far Frames: FAR_PIXELS; a test's --frames-lod); 0: every piece in full
    pub lod: f64,
    /// How many of a cells map's coarsest levels are kept whole, where they're small enough (the map's
    /// global_points): 1 is the coarsest alone, as the add-on keeps it
    pub whole: i64,
}

/// What a map's frames stand on: a surface map's mesh (its cells' lattice, or a substitution rule's tiles) or a
/// sphere's polyhedron, the cube or the icosahedron
pub enum Lattice<'a> {
    Surface(Surface<'a>),
    Sphere(Sphere<'a>),
}

/// A surface map's: its mesh and chart, the world now (k x k cells a level) and the point below the camera, a
/// substitution map's kept levels (the floor's: its workers', the tick's and the frames' builds' alike) and the tick's
/// clock they're told the time by
pub struct Surface<'a> {
    pub map: &'a Arc<Map>,
    pub mesh: &'a Mesh,
    pub world: &'a Arc<World>,
    pub k: i64,
    pub below: &'a Below,
    pub kept: &'a Arc<Levels>,
    pub clock: Instant,
}

/// A sphere map's (either layout: its world's text says which): its frames, the map units a unit, what the frame's
/// thread keeps of its worlds, and the point of the sphere straight below the camera (map units)
pub struct Sphere<'a> {
    pub frames: &'a Arc<FramesMap>,
    pub rho: f64,
    pub kept: &'a SphereKept,
    pub below: V3,
}

impl Here<'_> {
    /// The world as a surface map's kept levels are asked in
    fn levels_here<'b>(&'b self, surface: &'b Surface) -> levels::Here<'b> {
        levels::Here { text: self.text, world: surface.world, levels: self.levels }
    }

    /// Where a build's map is in today's ((offset, scale): its origin here, how much bigger its units are): a surface
    /// map's from the world it was built in (its levels), a sphere's from its world's text, exactly from the anchors
    fn place(&self, world: Option<&Arc<World>>, levels: i64, text: &str) -> Option<(V3, f64)> {
        match &self.on {
            Lattice::Surface(s) => s.map.place(s.world, self.levels, world?, levels).ok(),
            Lattice::Sphere(s) => s.kept.transform(self.text, s.rho, text),
        }
    }
}

impl Frames {
    /// The eyes as Godot has them: each one's transform in the world and its projection (Frames::look()'s: a
    /// projection that isn't a perspective is no eye, and everything is drawn)
    pub fn look_from(&mut self, eyes: &Array<Transform3D>, lenses: &Array<Projection>, slack: f64) {
        let list = given(eyes, lenses);
        let clip = lenses.iter_shared().map(|lens| inside::clip_corner(&lens)).fold(0.0, f64::max);
        self.look(&list, slack, clip);
        if self.view.check && !list.is_empty() {
            self.check_eyes(eyes, lenses);
        }
    }

    /// A test's check after a look: what's drawn against each eye's own view, by the eye's place and projection as
    /// the host gave them and none of the choosing's working (view.rs's eye_planes()), summed in view.eyes
    fn check_eyes(&mut self, eyes: &Array<Transform3D>, lenses: &Array<Projection>) {
        let axis = |v: Vector3| [v.x as f64, v.y as f64, v.z as f64];
        for (i, (eye, lens)) in eyes.iter_shared().zip(lenses.iter_shared()).enumerate() {
            let rows: [[f64; 4]; 4] = std::array::from_fn(|r| lens.cols.map(|c| [c.x, c.y, c.z, c.w][r] as f64));
            let basis = [axis(eye.basis.col_a()), axis(eye.basis.col_b()), axis(eye.basis.col_c())];
            let (mut held, mut missed) = (0, 0);
            for slot in &self.slots {
                if slot.level.is_none() || !slot.node.is_visible() {
                    continue;
                }
                let placed = slot.node.get_global_transform();
                let columns = [axis(placed.basis.col_a()), axis(placed.basis.col_b()), axis(placed.basis.col_c())];
                if let Some(planes) = view::eye_planes(axis(eye.origin), basis, rows, columns, axis(placed.origin)) {
                    let (h, m) = view::eye_missed(slot, &planes);
                    held += h as u64;
                    missed += m as u64;
                }
            }
            let sums = &mut self.view.eyes[i.min(1)];
            *sums = (sums.0 + held, sums.1 + missed);
        }
    }

    /// A test's: every look checked a piece at a time from here on (view_stats()'s last number)
    pub fn set_view_check(&mut self, on: bool) {
        self.view.check = on;
    }

    /// The looks' part of the stats, for a test or a log: [looks, their ms in all, the most, the last, chunks sent
    /// again, their floats, levels chosen again, times the view stopped coming, pieces written in the levels shown,
    /// pieces sent to be drawn, the last margin (degrees; NaN: everything drawn), the pieces in a view and not
    /// drawn, summed (NaN: not checked, set_view_check()), then the same check by each eye's own view (check_eyes()):
    /// the pieces the first eye's view reached and those of them not drawn, and the other eyes' (NaN: not checked);
    /// the levels drawn from both sides for an eye inside a piece, summed, and whether the others are drawn without
    /// the faces turned away (inside.rs)]
    pub fn view_stats(&self) -> PackedFloat64Array {
        let v = &self.view;
        PackedFloat64Array::from(
            &[
                v.looks as f64,
                v.total_ms,
                v.most_ms,
                v.last_ms,
                v.sends as f64,
                v.floats as f64,
                v.chosen as f64,
                v.dropped as f64,
                v.written as f64,
                v.drawn as f64,
                v.margin.to_degrees(),
                if v.check { v.missed as f64 } else { f64::NAN },
                if v.check { v.eyes[0].0 as f64 } else { f64::NAN },
                if v.check { v.eyes[0].1 as f64 } else { f64::NAN },
                if v.check { v.eyes[1].0 as f64 } else { f64::NAN },
                if v.check { v.eyes[1].1 as f64 } else { f64::NAN },
                v.open as f64,
                (self.painted[0] == 2) as u8 as f64,
            ][..],
        )
    }

    /// The stats line's part for the frames (the hosts' stats()): the levels shown, the pieces, the tick's mean and
    /// most, the builds' longest and mean, and the giant levels with their windows
    pub fn stats_text(&self) -> String {
        let mean = if self.ticks > 0 { self.total_ms / self.ticks as f64 } else { 0.0 };
        let (giants, pieces) = (self.giant_stats(), self.pieces_text());
        let (most, reach) = self.start_ceiling;
        format!(
            ", frames {} levels {pieces}, frames tick {mean:.2} ms (most {:.1}), build most {:.1} ms, mean {:.1} ms, giant levels {} \
             ({} windows, most {:.1} ms), ceiling at the start {:.1}k pieces, reach {reach:.1} cells",
            self.shown,
            self.most_ms,
            self.most_build_ms,
            1000.0 * self.ran_mean,
            giants.0,
            giants.1,
            giants.2,
            most / 1000.0
        )
    }

    /// The giant levels drawn (those with faces), their window builds taken in and the longest one (ms)
    pub fn giant_stats(&self) -> (usize, u64, f64) {
        (self.giants.nodes.len(), self.giants.built, self.giants.most_ms)
    }

    /// Each beam drawn now of the instanced levels: its level, its length, and (map units) its ground's points at
    /// its first end, its middle straight, its middle bent as the shader bends it, its second end: a test of how
    /// it follows the floor
    pub fn beam_grounds(&self) -> Vec<(i64, f64, [V3; 4])> {
        let mut out = Vec::new();
        for s in self.slots.iter().filter(|s| s.node.is_visible()) {
            let (Some(level), Some(built)) = (s.level, s.built.as_ref()) else { continue };
            let Some((_, offset, scale)) = built.placed.as_ref() else { continue };
            let p = &built.pieces;
            for n in (0..p.kinds.len()).filter(|&n| p.kinds[n] == 1) {
                let (f, size, at) = (p.frames[n], p.sizes[n], p.places[n]);
                let bend = p.bends.get(n).copied().unwrap_or(0.0);
                let point = |x: f64, z: f64| -> V3 {
                    [0, 1, 2].map(|r| {
                        let local = at[r] + size * (f[3 * r] * x + f[3 * r + 2] * z);
                        offset[r] + scale * (p.origin[r] + p.scale * local)
                    })
                };
                out.push((
                    level,
                    scale * p.scale * size,
                    [point(0.0, 0.0), point(0.5, 0.0), point(0.5, bend), point(1.0, 0.0)],
                ));
            }
        }
        out
    }

    /// How far from the point below the drone a level's pieces go on, along the way it looks and `turned` (rad) to its
    /// right: what a pilot sees of its edge (cells; None: a level kept whole). 0 past the edge.
    fn stands(&self, slot: &Slot, turned: f64) -> Option<f64> {
        let (ground, forward) = self.looks?;
        let built = slot.built.as_ref()?;
        let (_, offset, scale) = built.placed.as_ref()?;
        let p = &built.pieces;
        let (up, cell) = (p.center.1, scale * p.scale * p.center.2);
        let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let flat = |v: V3| -> V3 {
            let along = dot(v, up);
            [0, 1, 2].map(|i| v[i] - along * up[i])
        };
        let ahead = flat(forward);
        let length = dot(ahead, ahead).sqrt();
        if !p.radius.is_finite() || !(length > 1e-6) {
            return None;
        }
        let ahead = ahead.map(|x| x / length);
        let right = [
            ahead[1] * up[2] - ahead[2] * up[1],
            ahead[2] * up[0] - ahead[0] * up[2],
            ahead[0] * up[1] - ahead[1] * up[0],
        ];
        let way = [0, 1, 2].map(|i| turned.cos() * ahead[i] + turned.sin() * right[i]);
        let to =
            flat([0, 1, 2].map(|i| (offset[i] + scale * (p.origin[i] + p.scale * p.center.0[i]) - ground[i]) / cell));
        let (along, away) = (dot(to, way), dot(to, to));
        let inside = p.radius * p.radius - away + along * along;
        let whole = if inside > 0.0 { (along + inside.sqrt()).max(0.0) } else { 0.0 };
        Some(if slot.rim.is_some() { whole.min(slot.edge) } else { whole })
    }

    /// What's drawn now (ErSurfaceMap.frames_drawn()): each instanced level shown with its posts and beams (and each
    /// kind's at each of its levels of detail, the full one first), each giant level drawn with its faces, the boundary
    /// between them, the builds' numbers, and the budget's share of the reach with the pieces there'd be without it
    pub fn drawn(&self) -> serde_json::Value {
        let shown: Vec<serde_json::Value> = self
            .slots
            .iter()
            .filter(|s| s.node.is_visible())
            .filter_map(|s| {
                let (level, built) = (s.level?, s.built.as_ref()?);
                let p = &built.pieces;
                let posts = p.kinds.iter().filter(|&&k| k == 0).count();
                let radius = if p.radius.is_finite() { p.radius.into() } else { serde_json::Value::Null };
                // (floats as their 64 bits: the add-on's Python builds the same level again from them)
                let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<u64>>();
                let stands = [0.0f64, -45.0, 45.0].map(|turned| self.stands(s, turned.to_radians()));
                let mut details: [Vec<usize>; 2] = self.bins.details.map(|d| vec![0; d]);
                for (bin, count) in s.counts.iter().enumerate() {
                    let (kind, detail) = self.bins.of(bin);
                    details[kind][detail] += count;
                }
                Some(serde_json::json!({
                    "level": level, "posts": posts, "beams": p.kinds.len() - posts, "radius": radius, "details": details,
                    "laid_off": s.laid_off,
                    "stands": stands,
                    "world": built.text, "levels": built.levels, "foot": built.foot.map(|f| bits(&f)),
                    "corner": built.corner, "camera": built.camera.map(|c| bits(&c)), "key": built.key,
                    "origin": bits(&p.origin), "scale": p.scale.to_bits(),
                }))
            })
            .collect();
        let giants: Vec<serde_json::Value> = self
            .giants
            .nodes
            .iter()
            .filter(|(_, node)| node.is_visible())
            .map(|(&level, _)| {
                let faces =
                    self.giants.exact.get(&level).and_then(|giant| giant.made.faces.as_ref()).map_or(0, |f| f.1.len());
                serde_json::json!({"level": level, "faces": faces})
            })
            .collect();
        serde_json::json!({
            "shown": shown, "pieces": self.pieces, "reach_share": self.reach_share(), "unbudgeted": self.unbudgeted,
            "giants": giants, "boundary": self.boundary, "unplaced": self.unplaced + self.giants.unplaced,
            "windows": self.giants.built, "window_most_ms": self.giants.most_ms, "again": self.again,
            "build_most_ms": self.most_build_ms, "tick_most_ms": self.most_ms,
            "asked": self.builder.as_ref().map_or(0, |b| b.asked.len()), "window_asked": self.giants.pending,
        })
    }

    /// Whether no level's build is asked and not back, a giant levels' window neither
    pub fn settled(&self) -> bool {
        self.builder.as_ref().is_none_or(|builder| builder.asked.is_empty()) && !self.giants.pending
    }

    /// The level objects, made under parent (the map's node: Blender's axes), and the pieces' meshes; host the node's
    /// class, which the frames' warnings name
    pub fn new(map: &FramesMap, parent: &mut Gd<Node3D>, host: &'static str) -> Frames {
        let shaders = [SHADER.to_string(), under_shader(), inside::outside_shader()].map(|code| {
            let code = crate::numbered(&crate::looked(&code), PIECE_NUMBER);
            crate::kept_shader(&crate::material_code(&if map.lines { edged(&code) } else { code }))
        });
        // (the closed pieces' and the giant levels', both drawn from both sides till the first look)
        let [material, giants_material] = [0, 1].map(|_| {
            let mut material = ShaderMaterial::new_gd();
            material.set_shader(&shaders[0]);
            material
        });
        // (the one from under the surface compiled now too: first set as the camera first went under, dress(), it
        // held that tick 49 to 52 ms in the headset, the triangles monkey's first climb, 18 December 2026)
        crate::warmed(&shaders[1]);
        crate::warmed(&shaders[2]);
        let (meshes, under_meshes) = solid_meshes(&map.refs, map.bends(), map.lines);
        // (each solid's box: its full mesh's, the others' triangles being among its corners, and its part under the
        // ground's)
        let bounds = (meshes.iter().zip(&under_meshes))
            .map(|(details, under)| {
                let boxes =
                    details.first().map(|d| d.mesh.get_aabb()).into_iter().chain(under.as_ref().map(|m| m.get_aabb()));
                let whole = boxes.reduce(|a, b| a.merge(b)).unwrap_or_default();
                let (low, high) = (whole.position, whole.position + whole.size);
                Bound::new([low.x, low.y, low.z], [high.x, high.y, high.z])
            })
            .collect();
        // (a kind's levels of detail: the most of any level color's solid of it)
        let most = |kind: usize| meshes.iter().skip(kind).step_by(2).map(|d| d.len()).max().unwrap_or(0);
        let has = [map.posts, map.beams];
        let bins =
            Bins { details: [0, 1].map(|kind| if has[kind] { most(kind) } else { 0 }), grid: grid(), open: map.open };
        let slots = (0..map.count).map(|_| new_slot(parent, bins, [&material, &giants_material])).collect();
        let mut container = Node3D::new_alloc();
        parent.add_child(&container);
        container.set_name("giant levels");
        let (jobs, asked) = mpsc::channel::<GiantJob>();
        let (finished, done) = mpsc::channel::<GiantDone>();
        let building = std::thread::Builder::new()
            .name("giant levels".into())
            .spawn(move || giant_worker(asked, finished))
            .expect("a thread for the giant levels");
        // (it ends as jobs goes, after the build it's at)
        crate::threads::let_go(building);
        let giants = Giants {
            host,
            jobs,
            done,
            pending: false,
            failures: 0,
            exact: BTreeMap::new(),
            nodes: BTreeMap::new(),
            free: Vec::new(),
            container,
            material: giants_material,
            places: BTreeMap::new(),
            numbers: 0,
            built: 0,
            most_ms: 0.0,
            unplaced: 0,
            landed: BTreeMap::new(),
            known: 0..0,
            sweep: i64::MIN,
            write_ms: 0.0,
        };
        Frames {
            host,
            shaders,
            material,
            painted: [0; 2],
            under: false,
            grounded: true,
            both: false,
            slots,
            meshes,
            under_meshes,
            bounds,
            faces: map.refs.iter().map(inside::Faces::new).collect(),
            looking: false,
            unlooked: 0,
            turning: view::Turning::default(),
            view: ViewStats::default(),
            bins,
            boundary: None,
            giants,
            builder: None,
            shown: 0,
            pieces: 0,
            unbuilt: 0,
            behind: 0,
            ran_mean: 0.05,
            tick_mean: 1.0 / 72.0,
            behind_time: 0.0,
            behind_sum: 0.0,
            behind_at: None,
            again: 0,
            unplaced: 0,
            start_ceiling: (0.0, f64::INFINITY),
            ticks: 0,
            total_ms: 0.0,
            most_ms: 0.0,
            most_build_ms: 0.0,
            last_ms: 0.0,
            write_ms: 0.0,
            cut: 0,
            ahead_cut: 0,
            unbudgeted: 0.0,
            cuts: 0,
            looks: None,
            ticked: Instant::now(),
        }
    }

    /// The pieces' shaders (from over the surface, from under it and the closed ones' outsides), for the map to draw
    /// once with its first picture (first_draws.rs)
    pub fn shaders(&self) -> &[Gd<Shader>; 3] {
        &self.shaders
    }

    /// Whether the camera is under the surface the frames stand on (inside the body): they're drawn up to their own
    /// ground from there (under_shader())
    pub fn set_under(&mut self, under: bool) {
        if under != self.under {
            self.under = under;
            self.dress();
        }
    }

    /// Whether the frames are cut at their ground from under the surface (a test's: off, they're drawn whole from
    /// there too, as they were before)
    pub fn set_cut(&mut self, cut: bool) {
        if cut != self.grounded {
            self.grounded = cut;
            self.dress();
        }
    }

    /// Whether every face is drawn from both sides from the next look on (a test's --frames-both: as before the faces
    /// turned away were left out, inside.rs)
    pub fn set_both(&mut self, both: bool) {
        self.both = both;
    }

    /// The two materials' shaders as the camera's side of the surface has them, the closed pieces' without the faces
    /// turned away (inside.rs) while the host says where the eyes are (`seen`). A change of either costs a frame some
    /// ms: every node drawn with it is looked at anew.
    fn paint(&mut self, seen: bool) {
        let under = self.under && self.grounded;
        let shaders = [if seen && !self.under { 2 } else { under as usize }, under as usize];
        for (i, material) in [&mut self.material, &mut self.giants.material].into_iter().enumerate() {
            if self.painted[i] != shaders[i] {
                material.set_shader(&self.shaders[shaders[i]]);
            }
        }
        self.painted = shaders;
    }

    /// The written levels' meshes and the shaders as the camera's side of the surface has them
    fn dress(&mut self) {
        let on = self.under && self.grounded;
        self.paint(self.painted[0] == 2);
        for slot in &mut self.slots {
            for b in 0..slot.chunks.len() {
                if slot.counts[b] == 0 {
                    continue;
                }
                let (kind, detail) = self.bins.of(b);
                let over = self.meshes.get(slot.solids + kind).and_then(|d| d.get(detail));
                let under = self.under_meshes.get(slot.solids + kind).and_then(|m| m.as_ref());
                match (on, under, over) {
                    (true, Some(mesh), _) => {
                        layout::remesh(slot, b, mesh);
                        view::show(slot, b, true);
                    }
                    (true, None, _) => view::show(slot, b, false),
                    (false, _, Some(solid)) => {
                        layout::remesh(slot, b, &solid.mesh);
                        view::show(slot, b, true);
                    }
                    _ => {}
                }
            }
        }
    }

    /// The eyes the picture is drawn from this frame, for the pieces outside their view to be left out of what's drawn
    /// (view.rs): each eye's place in the world, its axes (right, up, back) and the tangents of its view's half angles
    /// across and up; `slack` is how far an eye may be from where it's said to be, `clip` how far from an eye its clip
    /// start's corners are (the world's units). Called once a frame after everything that moves the camera or the
    /// levels, by a host that goes on calling it: a write waits for it. No eyes: everything written is drawn (another
    /// camera draws the same world this frame, say), from both sides.
    pub fn look(&mut self, eyes: &[([f64; 3], [[f64; 3]; 3], [f64; 2])], slack: f64, clip: f64) {
        let start = Instant::now();
        self.looking = true;
        self.unlooked = 0;
        let lens = view::lens(eyes);
        let margin = self.turning.margin(lens.as_ref());
        let mut looked = view::Looked::default();
        let mut trims = view::TRIMS;
        let mut checking = 0.0;
        for slot in &mut self.slots {
            if slot.level.is_none() {
                continue;
            }
            // The view in the level's own units (its node's: a place and one scale, with its parent's turn if any)
            let local = (lens.as_ref().filter(|_| slot.node.is_visible()))
                .and_then(|lens| view::local(lens, slot.node.get_global_transform(), margin, slack))
                .map(|local| view::Local { rim: slot.rim, ..local });
            let everywhere = slot.rim.map(view::Local::everywhere);
            let by = match (&local, &lens) {
                (Some(local), _) => view::Look::View(local),
                (None, Some(_)) if !slot.node.is_visible() => view::Look::Hidden,
                _ => everywhere.as_ref().map_or(view::Look::Whole, view::Look::View),
            };
            view::look(slot, by, &mut trims, &mut looked);
            // (with every face drawn from both sides anyway, a test's, no level is given the other material for an eye
            // inside a piece: Godot draws by material, and of two faces in one place another was drawn last. Everything
            // drawn has no eyes to end it by: a level left so stayed so, frames_view.gd's odd pixels, 24 December 2026)
            if self.both && slot.open {
                slot.open_for = 0;
                inside::open(slot, self.bins, false, [&self.material, &self.giants.material]);
            }
            // An eye may see a piece's faces from behind, inside it or with it cut open by the clip start: its level
            // drawn from both sides then
            if let (Some(local), false) = (&local, self.under) {
                let size = slot.node.get_global_transform().basis.col_a().length() as f64;
                let reach = local.widen + (clip / size) as f32;
                let open =
                    !self.both && inside::reached(slot, self.bins, (&self.bounds, &self.faces), local.eye, reach);
                inside::open(slot, self.bins, open, [&self.material, &self.giants.material]);
                looked.open += slot.open as usize;
            }
            if let (true, Some(local)) = (self.view.check, &local) {
                let since = Instant::now();
                self.view.missed += view::missed(slot, local) as u64;
                checking += since.elapsed().as_secs_f64();
            }
            if slot.node.is_visible() {
                view::count(slot, &mut looked);
            }
        }
        self.paint(lens.is_some() && !self.both);
        // (a test's check isn't the game's)
        let took = 1000.0 * (start.elapsed().as_secs_f64() - checking);
        let stats = &mut self.view;
        stats.looks += 1;
        stats.open += looked.open as u64;
        stats.total_ms += took;
        stats.most_ms = stats.most_ms.max(took);
        stats.last_ms = took;
        stats.sends += looked.sends as u64;
        stats.floats += looked.floats as u64;
        stats.chosen += looked.chosen as u64;
        (stats.written, stats.drawn) = (looked.written, looked.drawn);
        stats.margin = if lens.is_some() { margin } else { f64::NAN };
    }

    /// The budget (the device's ceilings) for this tick's instanced `levels` (`first` the coarsest; `reaches` the cells
    /// each is built out to round the drone and, with View Reach, ahead; `full_radius` each one's full reach round the
    /// drone): the cut every level's reach takes, how many pieces they'd draw without it, and the ceiling the map
    /// started under (its first tick's). What's built ahead has a cut of its own, by a ceiling of its own (`ahead_most`,
    /// what stands round the drone counted in it), so View Reach takes nothing from the frames round the drone: under
    /// one ceiling for both, a headset's levels reached no further with it than without, and a level's first build, the
    /// one round the drone, 4 cells for 9 (25 December 2026). Out of tick() (the code review's split of 16 December
    /// 2026): its own state, nothing else's.
    fn budget(
        &mut self,
        here: &Here,
        levels: impl Iterator<Item = i64>,
        first: i64,
        reaches: [f64; 2],
        full_radius: &dyn Fn(i64) -> f64,
    ) {
        let [reach, ahead] = reaches;
        // What the levels would draw built out to their reach, from what each has built (its pieces, times the square
        // of the reach asked over the reach built: a level's pieces go with its area; a level kept whole, capped by the
        // map's own size, as it is), and every level built that much less far as keeps them under the ceiling: by
        // steps (budget_cut()), so a count that wavers doesn't build them all again and again. Under it every level is
        // built out to its reach, to the piece.
        // (the coarsest's apart from the rest's: it has no more of it ahead)
        let (mut fixed, mut growing, mut firsts) = (0.0, 0.0, 0.0);
        // (and a level wanted but not built yet as many pieces a cell squared as those built have, out to its full
        // reach: counted only once built, in a dive the budget was always behind the levels it asked for, and at
        // Piece Size's reach the headset drew 32,700 pieces for a ceiling of 11,800 on the smooth knot, 16 December
        // 2026)
        let (mut unbuilt, mut density, mut measured) = (0.0f64, 0.0f64, 0usize);
        for level in levels {
            let full = full_radius(level);
            let Some(built) = self.slots.iter().find(|s| s.level == Some(level)).and_then(|s| s.built.as_ref()) else {
                if full.is_finite() {
                    unbuilt += full * full;
                }
                continue;
            };
            let (pieces, radius) = (built.pieces.kinds.len() as f64, built.pieces.radius);
            if radius.is_finite() && full.is_finite() && radius > 0.0 {
                let whole = pieces * (full / radius).powi(2);
                *(if level == first { &mut firsts } else { &mut growing }) += whole;
                density += pieces / (radius * radius);
                measured += 1;
            } else if level == first {
                fixed += pieces;
            }
            // (a level past the first kept whole, Whole Frame Levels' before Piece Size, a test's set_frames_whole()
            // now, is outside the budget: counted in it, its 8,640 pieces of a torus left the levels round the drone a
            // third of their reach, 3 cells for 10, and flying along the surface the frames stood only close by:
            // "frames now load pretty slowly when moving horizontally after a deep dive", 7 December 2026)
        }
        if measured > 0 {
            growing += density / measured as f64 * unbuilt;
        }
        // (what those levels would draw built out ahead)
        let further = growing * (ahead / reach).powi(2);
        growing += firsts;
        self.unbudgeted = fixed + growing;
        // (from the first tick no further than START_REACH cells: what's built is what the budget learns from, and a
        // fresh map's first builds out at Piece Size's whole reach, ten times the pieces, were the headset's start;
        // the reach as capped, the device's: from Piece Size's own, the headset's first builds reached 2.9 cells and
        // were all built again as the first landed, the host's review of 16 December 2026)
        if self.ticks == 0 {
            self.start_ceiling = (here.most, here.reach_most);
        }
        if self.ticks == 0 && here.most > 0.0 {
            let start = |reach: f64| ((reach / START_REACH).ln() / CUT_STEP.ln()).ceil().clamp(0.0, CUT_MOST as f64);
            (self.cut, self.ahead_cut) = (start(reach) as i32, start(ahead) as i32);
        }
        // (and kept till a level's built to learn from: with none, the count is only the whole levels', and the cut
        // came off at once)
        let cut = if measured == 0 { self.cut } else { budget_cut(self.cut, here.most, fixed, growing) };
        self.cuts += u64::from(cut != self.cut);
        self.cut = cut;
        if measured > 0 {
            let near = fixed + firsts * self.reach_share().powi(2);
            self.ahead_cut = budget_cut(self.ahead_cut, here.ahead_most, near, further);
        }
    }

    /// A tick (parts.settle() for a flat map, its builds here): the levels the drone's height wants, the boundary
    /// between the giant levels and the instanced ones, the builds due within the budget, and every built level placed
    /// in today's map about the camera
    pub fn tick(&mut self, map: &FramesMap, here: &Here, motion: &mut Motion, tunables: &settle::Tunables) {
        let start = Instant::now();
        self.write_ms = 0.0;
        // A host that gave the view and has stopped (a frame went by without it): everything written is drawn again
        if self.looking {
            self.unlooked += 1;
            if self.unlooked > 1 {
                self.look(&[], 0.0, 0.0);
                self.looking = false;
                self.view.dropped += 1;
            }
        }
        // The giant levels' window builds finished on their thread, taken in first: a level they hand over to the
        // giant levels is hidden in this same tick (sinking)
        let landed = self.giants.land();
        let h = here.h;
        let window = map.window * here.clip_end;
        let exact_from = exact_ratio(map, window / h);
        // A substitution map's rule: its frames stand on its levels' tiles
        let rule = match &here.on {
            Lattice::Surface(s) => s.map.rule_floor.as_ref().map(|floor| floor.rule),
            Lattice::Sphere(_) => None,
        };
        // Each level's cells where the drone is: at the anchor where the face folds flat there. A rule's level's, its
        // tiles' edge on the face below, measured from the level whose tiles are about a map unit at the anchor, a
        // level the rule's loop factor finer than the next coarser, and as pinched as the surface is by a smooth map's
        // uneven corner, as its floor's are. A sphere's measured at the anchor (the chart changes them smoothly
        // and little between the anchor and the drone, which the anchor follows), from the level whose cells are about
        // a unit there (its layout's), measured alone as the add-on's are, 2 times the next finer's.
        let (from, ratio, size): (i64, f64, Box<dyn Fn(i64) -> f64 + '_>) = match (&here.on, rule) {
            (Lattice::Surface(s), Some(rule)) => {
                let (b, w) = (s.below, s.world);
                let edge = face_size(s.map, w.face);
                let level = ((w.rho * edge).ln() + here.levels as f64 * std::f64::consts::LN_2) / rule.log_loop;
                let (unit, pinched) = (face_size(s.map, b.face), s.map.pinched(w, here.levels, b));
                let (rho, levels) = (w.rho, here.levels);
                let size = move |level: i64| s.map.rule_cell(rule, &pinched, rho, unit, levels, level);
                ((level.floor() as i64).max(0), rule.loop_factor, Box::new(size))
            }
            (Lattice::Surface(s), None) => {
                let (b, w) = (s.below, s.world);
                let mut unit = level_cell(s.map, s.world, b.face, &b.base.0, &b.base.1);
                if !(unit > 0.0 && unit.is_finite()) {
                    unit = level_cell(s.map, s.world, w.face, &w.u, &w.v);
                }
                let (k, levels) = (s.k as f64, here.levels);
                (here.levels, k, Box::new(move |level: i64| unit * k.powf((levels - level) as f64)))
            }
            (Lattice::Sphere(s), _) => {
                let unit = Layout::of(here.text).unit_level(here.levels);
                s.kept.measure(here.text, s.rho, here.levels, &[unit]);
                let (kept, text, rho, n) = (s.kept, here.text, s.rho, here.levels);
                (unit, 2.0, Box::new(move |level: i64| kept.size(text, rho, n, level)))
            }
        };
        let size = &*size;
        let mut wanted = wanted_levels(map, size, from, ratio, h, 2.0 * exact_from * h, here.piece_cells);
        let (first, kept_low) = (map.first, exact_from * h);
        // The levels kept whole stand however far off the drone is. By its height alone a level is wanted only
        // while its cells are 1 / fade[1] of the height or more (wanted_levels()), so past a few of the coarsest
        // cells' lengths every frame was gone at once, a whole map's, and the bare floor left (the user's, 7 December
        // 2026: "they disappear when the drone gets a certain distance away. i want them to always be visible").
        // They are built once and all of them stand already: from afar they are what the map looks like. So with the
        // drone above every level they are the levels wanted, and where the coarsest is wanted, so are the rest of
        // them. (Whole: the coarsest by its lattice's own rule, a cells map's next here.whole - 1 if small enough.)
        let kept_whole = |level: i64| -> bool {
            match (&here.on, rule) {
                (Lattice::Surface(s), None) => {
                    level - first < here.whole.max(1)
                        && mesh_pieces::is_whole(
                            s.mesh,
                            &dashu::integer::IBig::from(s.k).pow(level.max(0) as usize),
                            map.global_points,
                        )
                }
                (Lattice::Surface(s), Some(rule)) => {
                    let cells = window / size(level) + map.margin;
                    level == first
                        && sub_pieces::first_radius(
                            rule,
                            here.levels,
                            s.mesh.len(),
                            level,
                            map.build,
                            cells,
                            map.first_reach,
                        )
                        .is_infinite()
                }
                (Lattice::Sphere(_), _) => {
                    level == first && Layout::of(here.text).first_radius(level, here.piece_cells).is_infinite()
                }
            }
        };
        let whole: Vec<i64> = (first..first + here.whole.max(1)).take_while(|&level| kept_whole(level)).collect();
        if let Some(&finest) = whole.last() {
            let above = wanted.is_empty() && h.is_finite() && size(first).is_finite() && size(first) < h;
            if above {
                wanted = whole;
            } else if wanted.first() == Some(&first) && wanted.last().is_some_and(|&last| last < finest) {
                wanted = (first..finest + 1).collect();
            }
        }
        // The boundary (parts.settle()): a level is giant once its cells are 2 exact_from drone heights, instanced again
        // under exact_from, handed over from the boundary down once built
        let mut boundary = self.boundary.unwrap_or(i64::MIN);
        if let (Some(&low), Some(&high)) = (wanted.first(), wanted.last()) {
            if self.boundary.is_none() || !(low <= boundary && boundary <= high + 1) {
                boundary = wanted.iter().copied().find(|&l| size(l) < kept_low).unwrap_or(high + 1);
            }
            while boundary <= high && size(boundary) >= 2.0 * kept_low {
                boundary += 1;
            }
        }
        let low = wanted.first().map_or(boundary, |&w| first.max(w));
        let mut rising = Vec::new();
        while !wanted.is_empty()
            && boundary - 1 - rising.len() as i64 >= low
            && size(boundary - 1 - rising.len() as i64) < kept_low
        {
            rising.push(boundary - 1 - rising.len() as i64);
        }
        // A level with no frames has nothing to build before it's handed over
        rising.retain(|&level| map.drawn(level));
        // Diving, a level past the boundary whose pieces the giant levels' window doesn't have yet stays instanced until
        // they're written (sinking), the way a rising level waits for its instances
        let sinking: Vec<i64> = self
            .slots
            .iter()
            .filter_map(|s| {
                s.level
                    .filter(|&l| s.built.is_some() && l >= first && l < boundary && !self.giants.exact.contains_key(&l))
            })
            .collect();
        let mut instanced = rising.clone();
        instanced.extend(&sinking);
        instanced.extend(wanted.iter().copied().filter(|&l| l >= boundary && map.drawn(l)));
        // Diving, the next finer levels built before they're wanted (parts.settle()'s early levels: the host built
        // none, so in a dive every level was asked for only once the drone was down at it, and stood a build's time
        // late, 0.3 to 2 s on an M1 on the smooth Darb torus and several times that in the headset: the user's "frames
        // are not keeping up with the drone", 10 December 2026). Those wanted at the height the dive reaches within the
        // horizon, EARLY_MOST of them, each with how long until it is, from the dive's rate: a level is wanted once the
        // one a step coarser has cells of the height over "fine". Built round where the drone will be then (due()),
        // hidden until wanted. The horizon is EARLY_TIME where a build lands well within it; where it doesn't (the
        // headset's builds, or a dive of several levels a second), twice the time a build asked now takes to land
        // (landing: from the builds' own times), and the levels built early are those wanted nearest that moment: the
        // ones the drone is at as they land. The next two by turn were passed before they stood.
        let mut early: BTreeMap<i64, f64> = BTreeMap::new();
        let rate = motion.descent;
        // (a build lands at the first tick after it's done: its time and a tick. A build in the headset's fast
        // dive is under a millisecond, its landing the next tick's 12 to 19 ms, and by the build's time alone the
        // levels built early were those wanted the next millisecond. By the asks' whole wait, Motion::wait(), a map
        // whose builds queue aimed its early levels by the queue's wait too: the smooth Darb torus's frames behind 4.7
        // to 6.6 s of 30 in the headset's fast dive, 14 December 2026)
        if let Some(dt) = self.behind_at.map(|at| at.elapsed().as_secs_f64()).filter(|&dt| dt > 0.0 && dt < 0.25) {
            self.tick_mean += 0.1 * (dt - self.tick_mean);
        }
        let landing = LANDING_BUILDS * self.ran_mean + self.tick_mean;
        let fine = map.fade.map_or(here.piece_cells, |f| f[1]);
        // (how long until a level is wanted, s; under 0: it has been that long)
        let until = |k: i64| -> f64 {
            let cell = size(k - map.step);
            let t = if cell > 0.0 && rate < 0.0 { (fine * cell / h).ln() / rate } else { 0.0 };
            if t.is_finite() { t } else { 0.0 }
        };
        // (a sphere's levels too: the add-on builds those in its tick, the game on the builder's thread like any other, and
        // left out here each came late, the frames behind through all of a dive of 16 heights a second. The code review of
        // 25 December 2026)
        let diving = rate < 0.0 && led();
        if let (true, Some(&finest)) = (diving, wanted.last()) {
            let horizon = (2.0 * landing).clamp(EARLY_TIME, EARLY_HORIZON);
            let soon_h = h * (rate * horizon).exp();
            // (every level from the finest wanted now to the finest wanted then: those wanted then alone, in a dive
            // faster than their range a horizon (the headset's 32 heights a second, 65 levels a second, 26 levels in
            // its 0.4 s, the range 21), left out the next five, and each of them was asked only once wanted and stood a
            // tick late: the finest one or two levels unbuilt through the whole dive, 11.4 s of 30 on the strapwork
            // torus, 14 December 2026)
            let soonest = wanted_levels(map, size, from, ratio, soon_h, 2.0 * exact_from * soon_h, here.piece_cells)
                .last()
                .copied()
                .unwrap_or(finest);
            let mut ahead: Vec<i64> = (finest + 1..=soonest).filter(|&k| map.drawn(k)).collect();
            ahead.sort_by(|&a, &b| (until(a) - landing).abs().total_cmp(&(until(b) - landing).abs()));
            for k in ahead.into_iter().take(EARLY_MOST) {
                early.insert(k, until(k).max(0.0));
            }
        }
        let since = self.behind_at.replace(Instant::now()).map_or(0.0, |at| at.elapsed().as_secs_f64().min(0.25));
        // Level objects let go of the levels no longer instanced or early; each instanced level its object, then the
        // early ones, soonest wanted first, should the objects run out.
        // A level that was early a moment ago stays, hidden, with what's built of it and its waiting build (held()):
        // a fast dive on a smooth map waits on the plain surface's builds, the drone stopped between two of them, and
        // a stopped drone has no early levels. Each such stop let go of the levels built ahead, and the drone's next
        // step down wanted them with nothing built: 10 to 14 of a fast dive's 21 to 29 lapses on the smooth Darb
        // torus, the frames behind 0.5 to 0.85 s of its last 26 (three cores, the headset's ceilings, 22 December
        // 2026).
        let held: BTreeSet<i64> = self
            .slots
            .iter()
            .filter(|s| held(s.early.map(|at| at.elapsed().as_secs_f64()), rate))
            .filter_map(|s| s.level)
            .collect();
        for slot in &mut self.slots {
            let gone =
                slot.level.is_some_and(|l| !instanced.contains(&l) && !early.contains_key(&l) && !held.contains(&l));
            if gone {
                clear(slot);
            }
        }
        let mut soonest: Vec<i64> = early.keys().copied().collect();
        soonest.sort_by(|a, b| early[a].total_cmp(&early[b]));
        // (more objects than the map's "count" when more levels are wanted at once: a slot is a node and a mesh a
        // bin, and what's drawn is held by the pieces' budget all the same. The map's count of 12 left the Penrose
        // plane's finest two or three wanted levels with none, never built: the frames nearest the drone, missing
        // in every dive, slow or fast, and the levels built early in a dive, which use the same objects, never
        // built on the smooth Darb torus, its frames behind 8 s of 28 in the headset's fast dive, 11 December 2026)
        let needed = instanced
            .iter()
            .chain(&soonest)
            .filter(|&&level| !self.slots.iter().any(|s| s.level == Some(level)))
            .count();
        let free = self.slots.iter().filter(|s| s.level.is_none()).count();
        if needed > free && self.slots.len() < SLOTS_MOST {
            let made = (needed - free).min(SLOTS_MOST - self.slots.len());
            let parent = self.slots.first().and_then(|s| s.node.get_parent()).and_then(|p| p.try_cast::<Node3D>().ok());
            if let Some(mut parent) = parent {
                for _ in 0..made {
                    self.slots.push(new_slot(&mut parent, self.bins, [&self.material, &self.giants.material]));
                }
            }
        }
        for &level in instanced.iter().chain(&soonest) {
            if self.slots.iter().any(|s| s.level == Some(level)) {
                continue;
            }
            // (no object free: the furthest ahead of the levels held gives its own up)
            let ahead = |s: &Slot| s.level.filter(|l| !instanced.contains(l) && !early.contains_key(l));
            let free = self.slots.iter().position(|s| s.level.is_none()).or_else(|| {
                let furthest = self.slots.iter().filter_map(ahead).max()?;
                self.slots.iter().position(|s| s.level == Some(furthest))
            });
            if let Some(slot) = free.map(|i| &mut self.slots[i]) {
                if slot.level.is_some() {
                    clear(slot);
                }
                slot.level = Some(level);
            }
        }
        // (when each was last early, for held(): not one wanted since, which the dive has reached)
        for slot in &mut self.slots {
            match slot.level {
                Some(level) if early.contains_key(&level) => slot.early = Some(Instant::now()),
                Some(level) if instanced.contains(&level) => slot.early = None,
                _ => {}
            }
        }
        // The level builder's builds finished since the last tick, taken in (a smooth map's, a substitution map's, a
        // sphere's): placed in today's map just below, as any build made in an earlier world
        if let Some(mut builder) = self.builder.take() {
            while let Ok(done) = builder.done.try_recv() {
                builder.asked.remove(&done.level);
                if let Some(since) = builder.since.remove(&done.level) {
                    motion.took("parts", since.elapsed().as_secs_f64());
                }
                self.most_build_ms = self.most_build_ms.max(1000.0 * done.ran);
                self.ran_mean += 0.3 * (done.ran - self.ran_mean);
                let Some(slot) = self.slots.iter_mut().find(|s| s.level == Some(done.level)) else { continue };
                match done.built {
                    // (a substitution map's level with no corner near the drone: built again, as the add-on's is)
                    Err(error) if error.starts_with(sub_pieces::NO_CORNERS) => self.again += 1,
                    Ok((made, laid)) => {
                        let (kind, units) = if done.radius.is_infinite() {
                            ("parts whole", 1.0)
                        } else {
                            ("parts", done.radius * done.radius)
                        };
                        motion.costs.took(kind, Some(done.ran), units);
                        let writing = Instant::now();
                        write(
                            slot,
                            &self.meshes,
                            self.bins,
                            laid,
                            map.phase(done.level) * 2,
                            done.limit,
                            done.eye,
                            if self.under && self.grounded { Some(&self.under_meshes[..]) } else { None },
                            self.looking,
                        );
                        self.write_ms += 1000.0 * writing.elapsed().as_secs_f64();
                        slot.built = Some(Built {
                            pieces: made.pieces,
                            world: done.world,
                            levels: done.levels,
                            placed: None,
                            text: done.text,
                            foot: done.foot,
                            corner: made.corner,
                            camera: done.camera,
                            key: made.key,
                            eased: made.eased,
                            far: done.far,
                        });
                        slot.failed = None;
                    }
                    Err(error) => {
                        godot_warn!("{}: frames level {} failed: {error}", self.host, done.level);
                        slot.failed = Some(done.text);
                    }
                }
            }
            self.builder = Some(builder);
        }
        // What each level's last build is, placed in today's map
        for slot in &mut self.slots {
            if let Some(built) = slot.built.as_mut()
                && built.placed.as_ref().is_none_or(|(text, ..)| text != here.text)
            {
                match here.place(built.world.as_ref(), built.levels, &built.text) {
                    Some((offset, scale)) => built.placed = Some((here.text.to_string(), offset, scale)),
                    None => {
                        slot.built = None;
                    }
                }
            }
        }
        // The drone's motion over the surface, by the point below it: a surface map's floor measures it each tick; a
        // sphere's frames do. (The add-on's sphere measures the camera, whose offset along the surface is the point
        // below's while the drone is low; over the globe, radii up, a level's centre half a cell off the point below put
        // the camera cells off it, and the level was built again every tick.)
        let ground = match &here.on {
            Lattice::Surface(s) => s.below.foot.map(|x| x * s.world.rho),
            Lattice::Sphere(s) => {
                let now = s.kept.clock.elapsed().as_secs_f64();
                let placed = |last: &eternal_tide_engine::motion::Last| {
                    s.kept.transform(here.text, s.rho, &last.world).unwrap_or(([f64::NAN; 3], f64::NAN))
                };
                motion.velocity(here.text, s.below, None, h, now, true, placed);
                s.below
            }
        };
        // (the frames behind the drone, for the stats: the wanted levels with nothing built round it, and how many levels
        // finer the finest wanted is than the finest built. One whose pieces all stand round where the drone was doesn't
        // count as built: turning back in from high over the smooth Darb torus the frames were gone for some 5 s of 22,
        // and 1.1 of them were counted, 1 January 2027. Its reach is told by its own cells where it's built and by the
        // drone's, whichever are bigger: faces of different sizes meet near a map's top)
        let stands = |level: i64| {
            let built = self.slots.iter().find(|s| s.level == Some(level)).and_then(|s| s.built.as_ref());
            built.is_some_and(|b| {
                let (Some((_, offset, scale)), p) = (&b.placed, &b.pieces) else { return false };
                let off = [0, 1, 2].map(|i| offset[i] + scale * (p.origin[i] + p.scale * p.center.0[i]) - ground[i]);
                let cell = size(level).max(scale * p.scale * p.center.2);
                (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt() <= p.radius * cell
            })
        };
        let shown: Vec<i64> = instanced.iter().copied().filter(|&l| l >= boundary).collect();
        self.unbuilt = shown.iter().filter(|&&l| !stands(l)).count();
        self.behind = match (shown.iter().max(), shown.iter().filter(|&&l| stands(l)).max()) {
            (Some(&finest), Some(&built)) => (finest - built).max(0),
            (Some(&finest), None) => finest - shown.iter().min().copied().unwrap_or(finest) + 1,
            _ => 0,
        };
        if self.behind > 0 {
            self.behind_time += since;
            self.behind_sum += since * self.behind as f64;
        }
        self.looks = Some((ground, here.forward));
        let velocity = motion
            .last
            .as_ref()
            .filter(|last| *last.world == *here.text && led())
            .map_or([0.0; 3], |last| last.relative.map(|v| v * h));
        let speed = (velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2]).sqrt();
        // Every level's build is asked of the level builder's thread. (Until 11 December 2026 a flat-faced cells
        // map's were built here in the tick, as the add-on builds them: a millisecond or two each on a Mac, but a
        // dive of 35 levels a second wants one most ticks, and in the headset the frames' tick was 5 ms and the
        // frames behind 25 s of 27 on the strapwork torus, 1.3 s on the smooth knot, whose builds were on the thread.)
        // So a build lands a wait after it's asked, and it's built round where the drone will be then (gone). Whether
        // they are the add-on's worker builds too (a surface map's: a sphere's levels the add-on builds in its tick):
        // further along its flight as far as the view looks that way (facing: drifting backward or sideways, or looking
        // straight down, the drone sees round itself)
        let worker = matches!(here.on, Lattice::Surface(_));
        let wait = if led() { motion.wait("parts") } else { 0.0 };
        let gone = velocity.map(|v| v * motion.travel(wait));
        let facing = if worker && speed > 0.0 {
            ((here.forward[0] * velocity[0] + here.forward[1] * velocity[1] + here.forward[2] * velocity[2]) / speed)
                .max(0.0)
        } else {
            0.0
        };
        // (the drone's height when a build asked now lands, a dive's: its pieces' levels of detail chosen for that,
        // not for now, a fast dive's height halving many times over a build's wait and run: the host's review of 16
        // December 2026; a climb's as now)
        let eye_h = if led() { h * (motion.descent.min(0.0) * (wait + self.ran_mean)).exp() } else { h };
        // How far each level reaches round the drone (cells: Piece Size's, the device's cap), the coarsest its own
        // (lattice.first_radius(): the cells the view needs of it, or whole if it's kept whole; a sphere's whole if it's
        // kept whole, else out to "build")
        let build = here.piece_cells.min(here.reach_most);
        let full_radius = |level: i64| -> f64 {
            if level != first {
                // (one of the first here.whole levels, small enough to be kept whole as the coarsest is: all of it)
                if let (Lattice::Surface(s), None) = (&here.on, rule)
                    && level - first < here.whole
                    && mesh_pieces::is_whole(
                        s.mesh,
                        &dashu::integer::IBig::from(s.k).pow(level.max(0) as usize),
                        map.global_points,
                    )
                {
                    return f64::INFINITY;
                }
                return build;
            }
            let cells = window / size(level) + map.margin;
            match (&here.on, rule) {
                (Lattice::Surface(s), Some(rule)) => {
                    sub_pieces::first_radius(rule, here.levels, s.mesh.len(), level, map.build, cells, map.first_reach)
                }
                (Lattice::Surface(s), None) => first_radius(map, s, level, cells),
                (Lattice::Sphere(_), _) => Layout::of(here.text).first_radius(level, build),
            }
        };
        // The view's reach: a worker's level (but the coarsest, and those kept whole) is then built out ahead, as far as
        // its pieces are Piece Size; what of it the camera doesn't see isn't sent to be drawn (view.rs; the add-on's
        // aim() shows a piece or hides it). Not on a map with a fade, whose levels come and go by their own distances.
        let viewed = here.reach && worker && map.fade.is_none();
        let ahead = if viewed { here.piece_cells.max(build) } else { build };
        // The budget (the device's ceilings): every level built that much less far as keeps what they'd draw under it
        // (budget())
        self.budget(
            here,
            instanced.iter().copied().filter(|level| !sinking.contains(level)),
            first,
            [build, ahead],
            &full_radius,
        );
        let share = self.reach_share();
        let build = build * share;
        let ahead = if viewed { build.max(ahead * CUT_STEP.powi(-self.ahead_cut)) } else { build };
        // (as many levels, from the coarsest on, as the builder has the time for: ahead.rs)
        let cost = |cells: f64| motion.costs.guess("parts", cells * cells, map.cost_first);
        let room = ahead::Room {
            ahead,
            build,
            margin: map.margin,
            takes_ahead: cost(ahead),
            takes: cost(build),
            coming: if rate < 0.0 { -rate / (ratio.ln() * map.step as f64) } else { 0.0 },
        };
        let mut finite: Vec<(i64, f64, bool)> = Vec::new();
        if viewed {
            let far =
                |level| self.slots.iter().any(|s| s.level == Some(level) && s.built.as_ref().is_some_and(|b| b.far));
            let others =
                instanced.iter().filter(|&&l| l != first && !sinking.contains(&l) && full_radius(l).is_finite());
            finite.extend(others.map(|&level| (level, speed / size(level), far(level))));
            finite.sort_by_key(|&(level, ..)| level);
        }
        let rolls = room.levels(&finite);
        let passed = std::mem::replace(&mut self.ticked, start).elapsed().as_secs_f64().min(0.1);
        for slot in &mut self.slots {
            ahead::rim(slot, slot.level.and_then(|level| rolls.get(&level)), build, ground, speed, passed);
        }
        let tick = due::Tick {
            h,
            q: here.camera,
            soon: [0, 1, 2].map(|i| ground[i] + gone[i]),
            camera_soon: [0, 1, 2].map(|i| here.camera[i] + gone[i]),
            velocity,
            speed,
            facing,
            descent: motion.descent,
            n: here.levels,
            margin: map.margin,
            build,
            ahead,
            first,
            in_view: false,
            wait,
            cost_cells: motion.costs.guess("parts", 1.0, map.cost_first),
            cost_whole: motion.costs.guess("parts whole", 1.0, map.cost_first),
        };
        // The pieces' level of detail: a level laid out for another (the host's Plainer Far Frames switched, or a
        // build asked before) laid out again, as it would be built now
        let limit = detail_angle(here.lod);
        // ... and a level kept whole, never built again, laid out again about the drone once it's flown half of what
        // the lay-out allows it from the point the last was about (one level a tick: thousands of pieces, a few ms)
        let mut again = false;
        for slot in &mut self.slots {
            let (Some(level), Some(built)) = (slot.level, slot.built.as_ref()) else { continue };
            let roams = roam(map.margin, worker, rolls.get(&level));
            // (the eye's height now in the level's cells: laid out again lower than it was laid out for, or past four
            // times that, one level a tick; only where the eye's height chose anything, a cell or more up: under that a
            // piece's own reach takes it all, and a coarse level would be laid out again each halving of a dive)
            let eye_now = h / size(level);
            let eye_off = limit > 0.0
                && slot.eye.is_finite()
                && ((slot.eye > 1.0 && eye_now < slot.eye) || (EYE_SHARE * eye_now > 1.0 && eye_now > 4.0 * slot.eye));
            let mut about = None;
            if built.pieces.radius.is_infinite()
                && limit > 0.0
                && !again
                && let Some((_, offset, scale)) = built.placed.as_ref()
            {
                let p = &built.pieces;
                let foot = [0, 1, 2].map(|i| ((ground[i] - offset[i]) / scale - p.origin[i]) / p.scale);
                let laid = slot.laid.unwrap_or(p.center.0);
                let moved = (0..3).map(|i| (foot[i] - laid[i]).powi(2)).sum::<f64>().sqrt();
                slot.laid_off = moved / p.center.2.max(1e-300);
                if moved > 0.5 * roams * p.center.2 {
                    about = Some(foot);
                }
            }
            if slot.limit != limit || about.is_some() || (eye_off && !again) {
                let writing = Instant::now();
                let solids = (&self.meshes[..], &self.bounds[..]);
                let choice = choice(solids, self.bins, map, level, limit, roams, EYE_SHARE * eye_now);
                let about = about.or(slot.laid.filter(|_| built.pieces.radius.is_infinite()));
                let laid = lay(&built.pieces, &choice, about);
                write(
                    slot,
                    &self.meshes,
                    self.bins,
                    laid,
                    map.phase(level) * 2,
                    limit,
                    choice.eye,
                    if self.under && self.grounded { Some(&self.under_meshes[..]) } else { None },
                    self.looking,
                );
                slot.laid = about;
                slot.laid_off = 0.0;
                again = true;
                self.write_ms += 1000.0 * writing.elapsed().as_secs_f64();
            }
        }
        let due_tunables = due::Tunables {
            ink: map.ink,
            refresh: tunables.refresh,
            view_reach: tunables.view_reach,
            urgency_time: tunables.urgency_time,
            lead_most: map.lead_most,
            loops_stale: map.loops_stale,
        };
        let levels: Vec<due::Level> = instanced
            .iter()
            .chain(&soonest)
            .filter(|level| !sinking.contains(level))
            .filter_map(|&level| {
                let slot = self.slots.iter().find(|s| s.level == Some(level))?;
                let built = slot.built.as_ref().and_then(|b| {
                    let (_, offset, scale) = b.placed.as_ref()?;
                    let p = &b.pieces;
                    let center = [0, 1, 2].map(|i| p.origin[i] + p.scale * p.center.0[i]);
                    // (one built out ahead stands for one built round the drone where it needn't be: not built again only
                    // to be smaller, nor while it has that round the drone)
                    let near = p.radius.is_finite() && viewed && !rolls.contains_key(&level);
                    let radius = if near { p.radius.min(build) } else { p.radius };
                    let spare = if near { p.radius - radius } else { 0.0 };
                    Some(due::Built {
                        level: p.level,
                        n: b.levels,
                        radius,
                        spare,
                        center,
                        up: p.center.1,
                        cell: p.scale * p.center.2,
                        offset: *offset,
                        scale: *scale,
                        clear: p.clear,
                    })
                });
                // (the first level's reach, the budget's share of it: none of whole)
                let full = full_radius(level);
                let first_radius = if level == first || full.is_infinite() { full * share } else { 0.0 };
                Some(due::Level {
                    level,
                    size: size(level),
                    // (the first tick it's wanted in: the drone goes tens of the level's cells a tick in a fast dive)
                    early: early.get(&level).map(|&s| (s / self.tick_mean).ceil() * self.tick_mean),
                    first_radius,
                    rolled: rolls.get(&level).map(|ahead| ahead.rolled),
                    built,
                })
            })
            .collect();
        // The builds due, the most worth first (the engine's rule, the add-on's). In a dive, the levels with nothing
        // built come before the rest, the one wanted nearest the moment a build asked now lands first: by the
        // engine's rule a level's worth is its share of the view now, so the coarsest wanted one came first, and in a
        // dive faster than the builds the builder went on building levels the drone had passed, each landing as it
        // turned giant, never the ones the drone was coming to.
        let mut asks = due::due(&tick, &due_tunables, &levels);
        if diving {
            let rank = |level: i64| -> (bool, f64) {
                let built = self.slots.iter().any(|s| s.level == Some(level) && s.built.is_some());
                (built, if built { 0.0 } else { (until(level) - landing).abs() })
            };
            asks.sort_by(|a, b| {
                let (ra, rb) = (rank(a.level), rank(b.level));
                ra.0.cmp(&rb.0).then(ra.1.total_cmp(&rb.1))
            });
        }
        // The builder's waiting jobs in that order (it takes the first), those of levels no longer wanted let go
        if let Some(builder) = self.builder.as_mut() {
            let order: Vec<i64> = asks.iter().map(|a| a.level).collect();
            builder.arrange(&order, &|level| {
                instanced.contains(&level) || early.contains_key(&level) || held.contains(&level)
            });
        }
        for asked in asks {
            if start.elapsed().as_secs_f64() > map.budget {
                break;
            }
            let Some(slot) = self.slots.iter_mut().find(|s| s.level == Some(asked.level)) else { continue };
            if slot.failed.as_deref() == Some(here.text) {
                continue;
            }
            // (one ask a level at a time of the level builder's thread; one still waiting, not yet taken, asked again round
            // the newer point once the drone has gone FRESH of its reach from where it was asked, or the world's
            // another: after a fast stretch a queued level was built round where the drone had been, and shown late)
            let mut replace = false;
            if let Some(b) = self.builder.as_ref()
                && b.asked.contains_key(&asked.level)
            {
                let reach = asked.radius * size(asked.level);
                let gone = b.asked_at.get(&asked.level).is_none_or(|(text, at)| {
                    let d = (0..3).map(|i| (here.camera[i] - at[i]).powi(2)).sum::<f64>().sqrt();
                    text != here.text || !(d <= crate::map::FRESH * reach)
                });
                if !(gone && b.waiting(asked.level)) {
                    continue;
                }
                replace = true;
            }
            // (one built out ahead waits its turn here, not in the builder's line, till that's no longer than a frame:
            // a map's levels asked for all at once were a line of 20, and the levels a dive came to next were built for
            // where the drone would be by the end of it)
            let line = |b: &LevelBuilder| b.asked.values().map(|&cells| cost(cells)).sum::<f64>();
            let roll = rolls.get(&asked.level).filter(|_| asked.radius.is_finite() && asked.radius > build);
            let far = roll.is_some();
            if far && !replace && self.builder.as_ref().is_some_and(|b| line(b) > self.tick_mean) {
                continue;
            }
            // (what its pieces' levels of detail are chosen by, wherever it's built)
            let choice = choice(
                (&self.meshes, &self.bounds),
                self.bins,
                map,
                asked.level,
                limit,
                roam(map.margin, worker, rolls.get(&asked.level)),
                EYE_SHARE * eye_h / size(asked.level),
            );
            // A worker's build is round where the drone will be when it lands, two leads on along its flight
            // (LEAD_MOST at most): the point below there, found once a build asked
            // (an early level's, a sphere's too, round where the drone will be when it's wanted, due()'s own point: a
            // build or so from now, it was a thousand of the level's cells off that in a fast dive, and every level was
            // built again once wanted)
            let ahead = if let Some(at) = asked.at {
                [0, 1, 2].map(|i| at[i] - here.camera[i])
            } else if let Some(roll) = roll {
                let k = if speed > 0.0 { roll.rolled.lead * size(asked.level) / speed } else { 0.0 };
                [0, 1, 2].map(|i| gone[i] + velocity[i] * k)
            } else if wait > 0.0 || facing > 0.0 {
                let k = if facing > 0.0 {
                    facing * (asked.led * size(asked.level)).min(speed * map.lead_most) / speed
                } else {
                    0.0
                };
                [0, 1, 2].map(|i| gone[i] + 2.0 * velocity[i] * k)
            } else {
                [0.0; 3]
            };
            // The point below there is found on the builder's thread, with the build (Lead): found here, in the frame,
            // it was a walk over the chart from the last foot to a point as far off as the flight is fast, on faces
            // the chart hadn't been asked about yet, each node it lacked given and the walk made again: 100 to 460 ms
            // of a tick on an M1 as a fast climb reached a smooth Darb torus's top, 189 and 501 ms in the headset, the
            // frame rate 27 to 54 for four seconds each time (the user's flight of 10 December 2026, followed again
            // from its log). A substitution map's kept levels are told of the need round the foot moved that way
            // meanwhile (want(): a cut's width)
            let lead: Option<Lead> = match &here.on {
                Lattice::Surface(s) if ahead.iter().any(|&x| x != 0.0) => Some(Lead {
                    p: [0, 1, 2].map(|i| here.camera[i] + ahead[i]),
                    start: (s.below.face, s.below.base.0.clone(), s.below.base.1.clone()),
                }),
                _ => None,
            };
            // A substitution map's level is built round the drone's foot (its cells the tiles' edge at the anchor's
            // face, which the tiles' window is measured by, or at the drone's own), a cells map's round its lattice point below, a sphere's
            // round the lattice point nearest the point below the camera (found on the builder's thread)
            let on = match (&here.on, rule) {
                (Lattice::Surface(s), Some(rule)) => On::Surface {
                    map: s.map.clone(),
                    world: s.world.clone(),
                    round: Round::Foot {
                        foot: [0, 1, 2].map(|i| s.below.foot[i] * s.world.rho + ahead[i]),
                        cell: sub_pieces::window_cell(
                            s.map.rule_cell(
                                rule,
                                &s.map.pinched(s.world, here.levels, s.below),
                                s.world.rho,
                                face_size(s.map, s.world.face),
                                here.levels,
                                asked.level,
                            ),
                            size(asked.level),
                        ),
                        below: s.below.clone(),
                        kept: s.kept.clone(),
                        clock: s.clock,
                    },
                    lead,
                },
                (Lattice::Surface(s), None) => {
                    let Some(point) = mesh_pieces::lattice_point(s.mesh, s.below, here.levels, s.k, asked.level) else {
                        continue;
                    };
                    On::Surface { map: s.map.clone(), world: s.world.clone(), round: Round::Point(point), lead }
                }
                (Lattice::Sphere(s), _) => On::Sphere {
                    frames: s.frames.clone(),
                    rho: s.rho,
                    q: [0, 1, 2].map(|i| here.camera[i] + ahead[i]),
                    h,
                },
            };
            {
                // Asked of the level builder's thread (one ask a level at a time)
                let last = (self.slots.iter().find(|s| s.level == Some(asked.level)))
                    .and_then(|s| s.built.as_ref())
                    .and_then(|b| b.eased);
                let wanted = match &here.on {
                    Lattice::Surface(s) => {
                        size(asked.level) / (s.world.rho * (s.k as f64).powf((here.levels - asked.level) as f64))
                    }
                    Lattice::Sphere(_) => f64::NAN,
                };
                let builder = self.builder.get_or_insert_with(LevelBuilder::new);
                if replace {
                    if let (
                        Lattice::Surface(s),
                        On::Surface { round: Round::Foot { foot, cell, kept, clock, .. }, .. },
                    ) = (&here.on, &on)
                    {
                        let now = clock.elapsed().as_secs_f64();
                        sub_pieces::want(kept, &here.levels_here(s), asked.level, *foot, asked.radius, *cell, now);
                    }
                    let job = LevelJob {
                        on,
                        levels: here.levels,
                        text: here.text.to_string(),
                        level: asked.level,
                        radius: asked.radius,
                        far,
                        last,
                        wanted,
                        choice,
                    };
                    if builder.replace(job) {
                        builder.asked_at.insert(asked.level, (here.text.to_string(), here.camera));
                    }
                    continue;
                }
                if builder.asked.insert(asked.level, asked.radius).is_none() {
                    // (a substitution map's need of the level's tiles told the kept levels before the build is queued:
                    // a cut of the level is as wide as the builds lately asking want)
                    if let (
                        Lattice::Surface(s),
                        On::Surface { round: Round::Foot { foot, cell, kept, clock, .. }, .. },
                    ) = (&here.on, &on)
                    {
                        let now = clock.elapsed().as_secs_f64();
                        sub_pieces::want(kept, &here.levels_here(s), asked.level, *foot, asked.radius, *cell, now);
                    }
                    let job = LevelJob {
                        on,
                        levels: here.levels,
                        text: here.text.to_string(),
                        level: asked.level,
                        radius: asked.radius,
                        far,
                        last,
                        wanted,
                        choice,
                    };
                    builder.send(job);
                    builder.since.insert(asked.level, Instant::now());
                    builder.asked_at.insert(asked.level, (here.text.to_string(), here.camera));
                }
            }
        }
        // Handed over from the boundary down: each rising level once it's built (or RISING_LATE behind)
        let built_level =
            |slots: &[Slot], level: i64| slots.iter().any(|s| s.level == Some(level) && s.built.is_some());
        while !wanted.is_empty()
            && boundary > low
            && size(boundary - 1) < kept_low
            && (!rising.contains(&(boundary - 1))
                || size(boundary - 1) * map.rising_late < kept_low
                || built_level(&self.slots, boundary - 1))
        {
            boundary -= 1;
        }
        self.boundary = (!wanted.is_empty()).then_some(boundary);
        // Every built instanced level placed about the camera; a rising one not handed over yet stays hidden, as does
        // one whose point isn't a number here (a sphere's past a float's range)
        let (mut shown, mut pieces) = (0, 0);
        for slot in &mut self.slots {
            let visible = match (slot.level, slot.built.as_ref()) {
                (Some(level), Some(built))
                    if (level >= boundary || sinking.contains(&level)) && instanced.contains(&level) =>
                {
                    let (_, offset, scale) = built.placed.as_ref().expect("placed above");
                    let p = &built.pieces;
                    let at = [0, 1, 2].map(|i| (offset[i] + scale * p.origin[i] - here.camera[i]) as f32);
                    let size = (scale * p.scale) as f32;
                    // (as Godot's floats: a level built many levels up, in a dive faster than its builds, is past their
                    // range here)
                    let finite = crate::placeable(&[at[0], at[1], at[2], size]) && size > 0.0;
                    if finite {
                        slot.node.set_position(Vector3::new(at[0], at[1], at[2]));
                        slot.node.set_scale(Vector3::splat(size));
                        shown += 1;
                        pieces += p.kinds.len();
                    } else {
                        self.unplaced += 1;
                    }
                    finite
                }
                _ => false,
            };
            if slot.node.is_visible() != visible {
                slot.node.set_visible(visible);
            }
        }
        (self.shown, self.pieces) = (shown, pieces);
        let giant = if wanted.is_empty() { 0..0 } else { first..boundary };
        self.giants.tick(map, here, giant, size, window, exact_from, motion.descent, landed);
        let took = 1000.0 * start.elapsed().as_secs_f64();
        self.ticks += 1;
        self.total_ms += took;
        self.most_ms = self.most_ms.max(took);
        self.last_ms = took;
    }
}

/// How far a cells map's coarsest level is built, in its cells: whole if it's small, else out to what reaches the
/// window (wanted cells), a power of 2 of them, at most FIRST_REACH
fn first_radius(map: &FramesMap, surface: &Surface, level: i64, wanted: f64) -> f64 {
    let m = dashu::integer::IBig::from(surface.k).pow(level.max(0) as usize);
    if mesh_pieces::is_whole(surface.mesh, &m, map.global_points) {
        return f64::INFINITY;
    }
    if wanted <= map.build || wanted.is_nan() {
        return map.build;
    }
    2f64.powf(wanted.min(2f64.powi(30)).log2().ceil()).min(map.first_reach.max(map.build))
}

/// exact_from, or more if the window (drone heights) is so wide next to it that a giant level's pieces in it
/// wouldn't all be standing
fn exact_ratio(map: &FramesMap, window: f64) -> f64 {
    let standing = map.fade.map_or(map.build - map.margin, |f| f[0]);
    let room = (standing - map.reach - 0.5).max(0.5);
    map.exact_from.max(window / room)
}

/// The levels with cells from 1 / fade[1] (or 1 / fine) of the drone's height to high, one more either way (the next
/// with frames: FramesMap::drawn()), no coarser than the first; size(level) its cells where the drone is, levels the
/// one they're measured from (the world's; a rule's map's level of tiles about a map unit), ratio how many times a
/// level's cells are the next finer's
fn wanted_levels(
    map: &FramesMap,
    size: &dyn Fn(i64) -> f64,
    levels: i64,
    ratio: f64,
    h: f64,
    high: f64,
    fine: f64,
) -> Vec<i64> {
    let low = h / map.fade.map_or(fine, |f| f[1]);
    let unit = size(levels);
    let steps = if ratio == 2.0 { (high / unit).log2() } else { (high / unit).ln() / ratio.ln() };
    if !steps.is_finite() || !low.is_finite() {
        return Vec::new();
    }
    let start = map.first.max(levels - steps.floor() as i64);
    // Measured from start, finer until a level's cells are under low (and the world's own level; a level that can't
    // be measured, a sphere's whose batch couldn't be placed, ends it too)
    let mut measured: Vec<i64> = Vec::new();
    let mut level = start;
    while measured.len() < 100_000 {
        measured.push(level);
        if !(size(level) >= low) {
            break;
        }
        level += 1;
    }
    if levels >= map.first && !measured.contains(&levels) {
        measured.push(levels);
        measured.sort();
    }
    let coarse = measured.iter().copied().find(|&l| size(l) <= high);
    let fine = measured.iter().copied().rev().find(|&l| size(l) >= low);
    match (coarse, fine) {
        (Some(c), Some(f)) => (map.first.max(c - map.step)..f + 1 + map.step).collect(),
        _ => Vec::new(),
    }
}

/// A level-n cell's size at face f's point (I, J) of the world's level, in map units (mesh_pieces::level_cell()): on a
/// smooth map from the chart's frame there (Smooth::frame(): right at an extraordinary corner, where the drone is as
/// often as not and the surface's own derivatives pinch, the leaf's beside it; taken from the derivatives there, a
/// smooth Suzanne's cells came out a tenth of their size and no level of frames was wanted at all)
pub fn level_cell(map: &Map, world: &World, f: usize, i: &dashu::integer::IBig, j: &dashu::integer::IBig) -> f64 {
    match map.chart() {
        Chart::Flat(flat) => mesh_pieces::level_cell(flat, world, f, i, j),
        Chart::Smooth(smooth) => {
            let Ok((a, b, _twist)) = map.asked(|| smooth.frame(f, i, j, &world.n)) else {
                return f64::NAN;
            };
            let norm = |d: [f64; 3]| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            world.rho * (norm(a) * norm(b)).sqrt()
        }
    }
}

/// Face f's size as the map's chart has it (Chart::edge_size()): a smooth chart's from its limit surface's corners,
/// not the mesh's (a smooth Suzanne's faces are some 2e-4 smaller, and a rule's levels' cells, windows and first
/// radius are sized by it); the mesh's own where the chart can't say
fn face_size(map: &Arc<Map>, f: usize) -> f64 {
    map.asked(|| map.chart().edge_size(f)).unwrap_or_else(|_| map.chart.edge_size(f))
}

/// A host's eyes as the looks take them (Frames::look(), floor_view.rs): each one's place, axes and the tangents of
/// its view's half angles; none if any isn't a perspective, or the lists don't match (everything is drawn then)
pub(crate) type Eye = ([f64; 3], [[f64; 3]; 3], [f64; 2]);
pub(crate) fn given(eyes: &Array<Transform3D>, lenses: &Array<Projection>) -> Vec<Eye> {
    let list: Option<Vec<_>> = (eyes.iter_shared().zip(lenses.iter_shared()))
        .map(|(eye, lens)| {
            let [x, y, z, w] = lens.cols;
            // (a perspective: its last row 0 0 -1 0)
            let perspective = (z.w + 1.0).abs() < 1e-4 && w.w.abs() < 1e-4 && x.x != 0.0 && y.y != 0.0;
            let basis = eye.basis;
            let axis = |v: Vector3| [v.x as f64, v.y as f64, v.z as f64];
            perspective.then(|| {
                (
                    axis(eye.origin),
                    [axis(basis.col_a()), axis(basis.col_b()), axis(basis.col_c())],
                    // (the wider side's, of a lens off its middle)
                    [((1.0 + z.x.abs()) / x.x.abs()) as f64, ((1.0 + z.y.abs()) / y.y.abs()) as f64],
                )
            })
        })
        .collect();
    list.filter(|_| eyes.len() == lenses.len()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stopped_dive_holds_the_levels_built_ahead() {
        // (the smooth Darb torus's fast dive, stopped up to 0.8 s between two of the plain surface's builds)
        assert!(held(Some(0.0), -10.5));
        assert!(held(Some(0.8), 0.0));
        assert!(held(Some(EARLY_HORIZON), 0.0));
        // Not once the dive has been over that long, nor a level that never was early, nor in a climb
        assert!(!held(Some(EARLY_HORIZON + 0.1), 0.0));
        assert!(!held(None, -10.5));
        assert!(!held(Some(0.0), 0.3));
    }

    /// What's drawn of the levels that shrink, after a cut from none
    fn drawn(most: f64, fixed: f64, growing: f64) -> f64 {
        growing * CUT_STEP.powi(-2 * budget_cut(0, most, fixed, growing))
    }

    /// The ceiling holds with a coarsest level that leaves the others room, and one that wouldn't leaves them half of it
    #[test]
    fn the_whole_levels_leave_the_others_room() {
        let most = 11_800.0;
        for growing in [100.0f64, 9_000.0, 20_000.0, 60_000.0, 300_000.0] {
            for fixed in [0.0, 2_706.0, 5_900.0] {
                let left = growing.min(most - fixed);
                let drawn = drawn(most, fixed, growing);
                assert!(drawn <= left * 1.0001 && drawn >= left * 0.8, "{drawn} of {growing} beside {fixed}");
            }
            // (tori of 4,032 and of 14,080 quads: a sixteenth of the reach, a 256th of these, till 25 December 2026)
            for fixed in [12_096.0, 42_240.0] {
                let drawn = drawn(most, fixed, growing);
                assert!(drawn >= growing.min(most / 2.0) * 0.8, "{drawn} of {growing} beside {fixed}");
            }
        }
        assert_eq!(budget_cut(5, 0.0, 12_096.0, 9_000.0), 0, "no ceiling");
    }
}
