//! A surface map's floor flown in Godot (gdext): the engine's floor (cell_floor::CellFloor: the point below, the tick,
//! the giant levels, the builds; on a substitution rule's map, sub_tick::SubFloor round it, its levels' tiles kept by
//! levels::Levels for the tick and the builds alike) with Godot drawing it. The node, ErSurfaceMap, loads a map the
//! add-on exported (tools/export_map.py), keeps the camera's place in map units as f64 and draws everything about it (the camera stays
//! at the origin: a float32 scene however deep the drone flies), builds levels on worker threads of its own, and each
//! frame carries out the floor's decisions: a level written as a mesh, its fade a shader parameter (its colors are the
//! floor's mixed with its own by how much it shows: one uniform, not its colors rewritten), let go, placed, drawn
//! finest first (each level marking the pixels it covers in the stencil, a coarser one drawn only where none finer is:
//! util.rs's stenciled()), the floor tinted by the giant level the drone is in. A script flies the
//! camera (fly(), height()).

mod built_levels;
mod copies;
mod drone;
mod earth;
mod edges;
mod first_draws;
mod floor_view;
mod fractal;
mod frames;
mod low_pass;
mod mandelbrot;
mod map;
mod march;
mod march_low;
mod march_share;
mod marks;
mod mesh_data;
mod meshes;
mod pace;
mod patches;
mod plain;
mod process;
pub(crate) use patches::{PATCH_FLAT, PatchLevel};
use plain::{SURFACE_OFF, nearer_part};
mod planet;
mod rays;
mod readouts;
mod reloaded;
mod rooms;
mod rungs_ahead;
mod scene;
mod solid;
mod sphere;
mod sub_patches;
mod syphon;
mod threads;
mod util;
mod view_share;
mod vr;
mod warmer;
mod window;
mod workers;
mod xr_region;
use built_levels::*;

use crate::drone::GodotDrone;
use dashu::integer::IBig;
use drone::{DRONE_HEIGHT, Drone, godot_axes, map_axes, overrides};
use eternal_return_core::features::{Surroundings, Target};
use eternal_return_engine::below::{Below, World, below, below_anywhere, cell_place, nearest_point_exact};
use eternal_return_engine::cell_floor::{self, BuildAsk, Finished, Ticked};
use eternal_return_engine::chart::{Chart, V3};
use eternal_return_engine::levels::{Here, Levels};
use eternal_return_engine::motion::Motion;
use eternal_return_engine::settle::{self, Action};
use eternal_return_engine::sub_tick::{SubFloor, SubMap};
use eternal_return_engine::tick;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{ArrayMesh, INode3D, MeshInstance3D, Node3D, Shader, ShaderMaterial, XrServer};
use godot::init::InitStage;
use godot::prelude::*;
use map::Map;
use mesh_data::Upload;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;
pub(crate) use util::*;
use warmer::{WARM_AHEAD, WarmJob, Warmer};
use workers::{Asked, Job, Workers};

/// The Rust code this library is built from (build.rs), to be read in the file: tools/game_copy.sh looks it up there before
/// it puts the library into a game for others.
#[unsafe(no_mangle)]
pub static BUILT_FROM: &str = concat!("eternal_tide_code=", env!("ETERNAL_TIDE_CODE"), ";");

struct EternalReturn;

#[gdextension]
unsafe impl ExtensionLibrary for EternalReturn {
    /// At Godot's first stage, before its controller driver starts: SDL told not to read controllers through Apple's
    /// Game Controller framework (MFi), which since macOS 27 hides a radio in USB joystick mode (an EdgeTX
    /// RadioMaster): the add-on's controls.py sets the same hint. Unless the environment says otherwise.
    fn min_level() -> InitLevel {
        InitLevel::Core
    }

    fn on_stage_deinit(stage: InitStage) {
        if stage == InitStage::Scene {
            let_go_shaders();
            frames::let_go_solids();
            threads::wait_for_all();
        }
        // A test flight's last word (tools/godot_test.sh): a Mac's `open` doesn't say how the app it opened ended
        if stage == InitStage::Core && std::env::args().any(|a| a.starts_with("--out=")) {
            println!("ErTest: closed");
        }
    }

    fn on_stage_init(stage: InitStage) {
        if stage == InitStage::Core && std::env::var_os("SDL_JOYSTICK_MFI").is_none() {
            // SAFETY: Godot's main thread at its first stage: no thread reads the environment yet
            unsafe { std::env::set_var("SDL_JOYSTICK_MFI", "0") };
        }
        // A test flight's application never made the front one (window.rs's keep_in_back(): before Godot activates
        // itself as it starts)
        if stage == InitStage::Core && window::is_test() {
            window::keep_in_back();
        }
        // A test flight's window out of the way as early as an extension can (window.rs; main.gd hides it again once
        // the application has finished coming to the front)
        if stage == InitStage::Scene && window::is_test() {
            window::hide_app();
        }
        // --panic-backtrace: a panic's backtrace printed before godot-rust's own report of it, which in a release
        // build gives the panic's message and the line in the standard library alone (a "capacity overflow" in a
        // replay of the user's flight said nothing of where)
        // (the process's own arguments: Godot's scripts can't be loaded this early, and user_args() loading one hung
        // every launch at its start)
        if stage == InitStage::Scene && std::env::args().any(|a| a == "--panic-backtrace") {
            let godots = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                godot_print!(
                    "PANIC BACKTRACE (thread {:?}):\n{}",
                    std::thread::current().name(),
                    std::backtrace::Backtrace::force_capture()
                );
                godots(info);
            }));
        }
    }
}

/// Worker threads for the builds
const WORKERS: usize = 4;

/// The finished builds' meshes waiting to be uploaded are uploaded a surface a tick (mesh_data::CHUNK corners), or
/// all within so many ticks if that's more: a dive finishes a smooth map's levels a million corners a second and more,
/// some 20,000 a tick, so a surface a tick keeps up but for bursts (a loop's levels finishing together), which this
/// drains in a quarter of a second without uploading more than a couple of surfaces in a tick. (More a tick while
/// there was time, under 1.5 ms of uploads, made the worst ticks worse on this Mac: a third surface in a tick was
/// where the renderer stalled, 20 to 28 ms. That was its staging outgrown, mesh_data::STAGING, since grown ahead; 4
/// ticks tried since cost a fifth of the frame rate in a fast dive for no fewer jumps: built_levels.rs.)
const UPLOAD_TICKS: usize = 16;

/// The map's own surface is drawn this share of its distance behind the levels (which are at the surface's own
/// depth, ordered by the stencil: util.rs's stenciled()). Its cells are flat
/// to a five hundredth of their distance (the engine's FLAT), but seen along the surface a cell that far off the
/// chart's own stands many times that in front of the design in a hollow: at 0.004 a smooth monkey showed 46% of
/// its design at one depth for 56%, a Penrose sphere 20 points less; at 0.012 the sphere 10 less; at 0.02 both as
/// with the old pushes (tests/surface_under_design.gd, 7 December 2026). What's sunk under the floor shows through
/// it by this much (it was 0.006 a level: 0.06 ten levels down).
pub(crate) const PLAIN_BEHIND: f64 = 0.02;
/// How many ticks a nearer part of the body isn't searched for again, once the search of every face found none
const NEARER_WAIT: u32 = 30;
/// A map whose flight starts nearer its surface than this share of a cell of its world's own level starts on it (tick())
const ON_SURFACE: f64 = 1e-6;
/// How long (s) a frame goes on giving a smooth chart what a following map's first floor lacks, before the rest is left
/// to the next (tick()): 40 to 70 numbers near a map's top, each starting the cut it was wanted in over, 40 to 60 ms in
/// one frame of the cloud's; and the share of a frame's length it may take where frames are longer
const FIRST_CUTS: f64 = 0.004;
const FIRST_CUTS_SHARE: f64 = 0.25;
/// The frames' Piece Size by default (pixels of a headset's eye): the finest level they were drawn down to till A1 step
/// 4 (the map's "fine", 32: cells of a 32nd of the drone's height), kept as the user chose (16 December 2026)
pub(crate) const PIECE_PX: f64 = 36.0;
/// The drone's height is kept between LOW and LOW k^2 map units by loops (a dive under it, a climb over), so the
/// numbers stay near 1 however deep it flies
const LOW: f64 = 4.0;
/// A tick dives at most this many levels at once (a height of nothing, or not a number, would be endless)
const MOST_DIVES: i64 = 64;
/// The farthest below its own world a follower is taken to one at once, in levels (follow_state()): minutes of the
/// fastest dives, where a pilot's next state is a level or so on. There from nothing, a flat map as deep as this takes
/// under a minute's work and 3 GB, and a smooth one, whose places are walks of all the levels, two minutes and 1.5 GB
/// (the cloud, 25 December 2026); without an end, one packet from anyone on the pilot's network hung the spectator, or
/// took all of its memory
const MOST_LEVELS: i64 = 1 << 14;
const MOST_LEVELS_SMOOTH: i64 = 1 << 11;

/// How many levels a dive takes the world down for a height (map units) under LOW: as many as bring it back over LOW,
/// one if it's within k of it. A fast dive shrinks the drone more than k times a tick (auto scale up to twice a step),
/// and a world a level a tick behind fell further behind each tick, its heights shrinking toward nothing.
fn dives(height: f64, k: i64) -> i64 {
    let short = (LOW / height).ln() / (k as f64).ln();
    if short.is_finite() { (short.ceil() as i64).clamp(1, MOST_DIVES) } else { MOST_DIVES }
}

/// A level's material: its colors (its table's, by the bars' codes its corners hold: patches.rs's coded()) shown by
/// `shown` over the floor's, lit from both sides; the headset's fog in it (the Godot project's fog.gdshaderinc).
///
/// Its push is the map's own surface's (PLAIN_BEHIND, plain.rs's place(); a level's stays 0): drawn as if scaled about
/// the eye by 1 + its push, the same place on the screen, farther in depth. Done here, on the depth alone (Godot's is
/// reversed, near / distance: a point 1 + push times as far has it divided by that), so it's about EACH eye. Scaled in the
/// scene about the camera's one point, as it was, the levels kept their places only from that point: a headset's two
/// eyes sit either side of it, each saw the levels shifted its own way, and they stood at different depths (the user,
/// on the monkey).
///
/// Its floor_color is the map's own, linear, as every color of the map's here is (the levels' tables):
/// set as a Vector4 (linear_uniform()).
const SHADER: &str = "shader_type spatial;
render_mode cull_disabled;
#include \"res://fog.gdshaderinc\"
uniform float shown = 1.0;
uniform vec4 floor_color;
uniform vec3 table[24];
uniform float push = 0.0;
void vertex() {
    POSITION = PROJECTION_MATRIX * MODELVIEW_MATRIX * vec4(VERTEX, 1.0);
    POSITION.z /= 1.0 + push;
}
void fragment() {
    ErMaterialFog fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
    ALBEDO = mix(floor_color.rgb, table[clamp(int(COLOR.r * 255.0 + 0.5), 0, 23)], shown) * fog.tint;
    if (dot(NORMAL, VIEW) < 0.0) { NORMAL = -NORMAL; }
    FOG = fog.fog;
}
";

/// The map's own surface for its depth alone, where SHADER puts it: its first drawing (surface_node()), a plain color
/// no pixel keeps
const PLAIN_DEPTH: &str = "shader_type spatial;
render_mode unshaded, cull_disabled;
uniform float shown = 1.0;
uniform vec4 floor_color;
uniform float push = 0.0;
void vertex() {
    POSITION = PROJECTION_MATRIX * MODELVIEW_MATRIX * vec4(VERTEX, 1.0);
    POSITION.z /= 1.0 + push;
}
void fragment() {
    ALBEDO = floor_color.rgb;
}
";

/// Whether levels are drawn as patches where they can be: not with --built-floor among the run's arguments (a
/// test's, for a flight flown both ways)
fn patches_on() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    !*OFF.get_or_init(|| user_args().iter().any(|a| a == "--built-floor"))
}

/// Whether a level is drawn with no build this tick, or under a bar that holds the view (the stats line's count of
/// the rest)
fn self_drawn(
    patches: &[PatchLevel],
    near: &[(i64, usize)],
    unbuilt: &std::collections::BTreeSet<i64>,
    d: i64,
) -> bool {
    patches.iter().any(|level| level.d == d) || near.iter().any(|level| level.0 == d) || unbuilt.contains(&d)
}

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct ErSurfaceMap {
    /// The exported map (res:// or a file path)
    #[export]
    map_path: GString,
    map: Option<Arc<Map>>,
    /// A smooth map's chart being given its trees on a thread of its own (Map::give_floats()), and since when: nothing
    /// asks the chart, and the map isn't ticked, till it's done (charted())
    charting: Option<(std::thread::JoinHandle<Result<(), String>>, Instant)>,
    /// The world the drone is in now (its text and levels): loops and recenters make another
    world: Option<Arc<World>>,
    text: String,
    levels: i64,
    loops: i64,
    recenters: i64,
    /// Places the host marks, with a radius each (map units; mark_places()): carried from world to world as the drone is
    marks: Vec<marks::Mark>,
    /// The floor: a cells map's is the CellFloor inside (floor.floor), ticked as a cells floor; a substitution map's
    /// is ticked whole, with the map's kept levels (shared with the workers' builds)
    floor: SubFloor,
    kept: Arc<Levels>,
    motion: Motion,
    /// The host's clip start (drone meters; None: the scene's: set_clip_start())
    host_clip_start: Option<f64>,
    /// The host's Floor Detail (main.gd's, a share of 1): each level of the floor drawn out to that share of its cells
    /// (the frames' since Piece Size, 16 December 2026, by pixels: piece_px)
    detail: f64,
    view_reach: bool,
    /// What the host tells its frames: Piece Size, the device's reach cap and ceiling, Plainer Far Frames' pixels
    frames_host: frames::HostSettings,
    /// The drone as the core flies it (its place is the camera's)
    drone: Drone,
    workers: Option<Workers>,
    /// Whether the drone has been sized yet (at the first point below: DRONE_HEIGHT of its meters over the surface)
    started: bool,
    /// Whether the map follows a pilot's flight (follow(): the spectator view): its worlds and the drone's pose are the
    /// pilot's, nothing flies the drone here, and the world neither loops nor recenters on its own
    following: bool,
    /// The mesh's origin (a torus's center: what zoom and orbit turn about) in map units, for the world of that text
    center: Option<(String, V3)>,
    /// The flight's settings as clicks' scaling configs leave them, and whether the map is selected (auto scale and
    /// the rest measure to it; a click on empty sky, or letting go with Auto Deselect, lets go of it)
    live: map::Live,
    selected: bool,
    /// Let go by Auto Deselect, the scene's default config applied (a flight state's "released": a follower's too)
    released: bool,
    below: Option<Below>,
    /// Where the first point below in a world just entered is walked to from, if not from its anchor (Below::corner_in())
    corner: Option<(usize, IBig, IBig)>,
    /// Whether the camera was under the surface at the last point below found (the frames are drawn by it: set_under())
    under: bool,
    height: f64,
    /// Finished builds' meshes (uploaded: None if empty) and their triangles, until they're written, and what they were
    /// built from
    ready: BTreeMap<i64, (Option<Gd<ArrayMesh>>, usize, BuiltFrom)>,
    /// Whether any of those is a level the last tick wanted drawn (the others are built ahead of a dive, and kept)
    to_write: bool,
    /// What each level written was built from (levels_drawn())
    built_from: BTreeMap<i64, BuiltFrom>,
    /// The built levels' pieces, those outside the view left out (floor_view.rs)
    floor_view: floor_view::FloorView,
    /// The levels drawn with no builds (patches.rs), and which they were last tick
    patches: patches::Patches,
    /// A substitution map's (sub_patches.rs)
    sub_patches: sub_patches::SubPatches,
    /// Its shaders drawn once with the first picture, so no later frame waits for their pipelines (first_draws.rs)
    first_draws: first_draws::FirstDraws,
    patched: std::collections::BTreeSet<i64>,
    /// Finished builds in the order they finished, their meshes being uploaded, till they're handed to the floor
    uploads: std::collections::VecDeque<Pending>,
    nodes: BTreeMap<i64, Gd<MeshInstance3D>>,
    /// The map's own surfaces, the whole one and the near one (plain.rs)
    plain: plain::PlainSurfaces,
    /// The map's 3D frames (frames.rs), if it has them
    frames: Option<frames::Frames>,
    /// The giant level the plain surfaces take their color from this frame, and whether its strip or which paint
    /// (the stats line)
    tint_shown: Option<(i64, (bool, i64))>,
    /// How many of the frames' coarsest levels are kept whole (set_frames_whole())
    frames_whole: i64,
    /// How many ticks until a nearer part of the body is searched for again (tick())
    nearer_wait: u32,
    /// The chart asked ahead of the drone, off the frame (Warmer), and where the camera was the tick before and
    /// when (the drone's flight over the tick: where it will be)
    warmer: Option<Warmer>,
    warm_from: Option<(V3, f64)>,
    /// Whether every face was asked about (warm_whole())
    warmed: bool,
    shader: Option<Gd<Shader>>,
    clock: Instant,
    /// The last tick's levels placed, and where it stopped short ("" if it didn't): trace()
    placed: usize,
    /// Whether every floor level the last tick wanted was drawn, or hidden whole under a finer one's bar (caught_up())
    floor_in: bool,
    /// Those that were last tick (and whether with no build), and how many times one still wanted wasn't the tick
    /// after, all flight: the stats' count (tests/floor_in_dives.gd)
    levels_in: Vec<(i64, bool)>,
    levels_gone: usize,
    /// What the floor's last tick wanted drawn, for the stats line
    wanted_note: String,
    stopped: &'static str,
    spent: f64,
    /// The tick's parts' time (s): the point below, the floor's decisions, its finish, the surface, the world, the
    /// writes, the frames
    parts: [f64; 8],
    ticks: u64,
    /// The last tick's cost, part by part (tick_cost()): a dive's worst frames are single ticks, which the means hide
    cost: TickCost,
    /// The drone's last frame (fly_frame()) (s): its points below are asked on the frame's thread too
    fly_spent: f64,
    /// How fast a dive may pass levels for the frames to keep up (set_ease_dives())
    pace: pace::Pace,
    /// When the last tick began
    ticked: Option<Instant>,
    /// Where the view was as the last tick left it, and as the tick before did (the drone's shown place and size, in
    /// the units of the world now: carried through loops and recenters as the drawn surface is, enter_world()):
    /// view_before()
    view_last: Option<(V3, f64)>,
    view_before: Option<(V3, f64)>,
    base: Base<Node3D>,
}

impl Drop for ErSurfaceMap {
    /// What the map holds outside Godot let go on a thread of its own, the workers' builds under way waited for there:
    /// a big smooth chart's memory takes long to free (the smooth Darb torus's 0.16 s of a frame, in the hold of the
    /// map loaded after it). Its nodes and meshes are Godot's, let go here with the rest. Godot's end waits for that
    /// thread, and for the chart's (threads.rs).
    fn drop(&mut self) {
        let held = (self.workers.take(), std::mem::take(&mut self.kept), self.map.take());
        if let Some((giving, _)) = self.charting.take() {
            threads::let_go(giving);
        }
        if let Ok(freeing) = std::thread::Builder::new().name("er map let go".into()).spawn(move || drop(held)) {
            threads::let_go(freeing);
        }
    }
}

#[godot_api]
impl INode3D for ErSurfaceMap {
    fn init(base: Base<Node3D>) -> Self {
        ErSurfaceMap {
            map_path: GString::new(),
            map: None,
            charting: None,
            world: None,
            text: String::new(),
            levels: 0,
            loops: 0,
            recenters: 0,
            marks: Vec::new(),
            floor: SubFloor::default(),
            kept: Arc::new(Levels::default()),
            motion: Motion::default(),
            host_clip_start: None,
            detail: 1.0,
            view_reach: false,
            frames_host: frames::HostSettings::default(),
            drone: Drone::default(),
            workers: None,
            started: false,
            following: false,
            center: None,
            live: map::Live::none(),
            selected: true,
            released: false,
            below: None,
            corner: None,
            under: false,
            height: 1.0,
            ready: BTreeMap::new(),
            to_write: false,
            floor_view: Default::default(),
            built_from: BTreeMap::new(),
            patches: Default::default(),
            sub_patches: Default::default(),
            first_draws: Default::default(),
            patched: Default::default(),
            uploads: Default::default(),
            nodes: BTreeMap::new(),
            plain: plain::PlainSurfaces::default(),
            frames: None,
            tint_shown: None,
            frames_whole: 1,
            nearer_wait: 0,
            warmer: None,
            warm_from: None,
            warmed: false,
            shader: None,
            clock: Instant::now(),
            placed: 0,
            floor_in: false,
            levels_in: Vec::new(),
            levels_gone: 0,
            wanted_note: String::new(),
            stopped: "",
            spent: 0.0,
            parts: [0.0; 8],
            ticks: 0,
            cost: TickCost::default(),
            fly_spent: 0.0,
            pace: pace::Pace::new(None),
            ticked: None,
            view_last: None,
            view_before: None,
            base,
        }
    }

    fn ready(&mut self) {
        map::ID_LEVELS.store(user_args().iter().any(|a| a == "--id-levels"), std::sync::atomic::Ordering::Relaxed);
        floor_view::read();
        let path = self.map_path.to_string();
        let map = match reloaded::taken_ahead(&path).unwrap_or_else(|| Map::load(&path)) {
            Ok(mut map) => {
                // (as the panel has them now: the file may have been read a while ago)
                if let Some(frames) = &mut map.frames {
                    frames.lines = edges::own();
                }
                Arc::new(map)
            }
            Err(error) => {
                drone::refused(&mut self.base_mut(), "ErSurfaceMap", &error);
                return;
            }
        };
        let kind = map.rule_floor.as_ref().map_or("cells".to_string(), |floor| format!("rule {}", floor.rule.name));
        godot_print!(
            "ErSurfaceMap: {} ({kind}, {} faces, world {}, k {})",
            map.name,
            map.corners.len(),
            map.text,
            map.k
        );
        self.live = map.live();
        if let Err(problem) = &self.live.flight {
            godot_warn!("ErSurfaceMap: no drone to fly ({problem}): free flight only");
        }
        // The map's axes are Blender's (z up): turned to Godot's (y up)
        self.base_mut().set_rotation_degrees(Vector3::new(-90.0, 0.0, 0.0));
        self.shader = Some(kept_shader(&stenciled(&material_code(&looked_floor(SHADER)))));
        self.patches = patches::Patches::new(stenciled(&material_code(&looked_floor(patches::SHADER))));
        self.sub_patches = sub_patches::SubPatches::new(stenciled(&material_code(&looked_floor(sub_patches::SHADER))));
        self.sub_patches.ahead_off = user_args().iter().any(|a| a == "--rungs-ahead=0");
        // The shaders its map draws with, compiled now and drawn once with the first picture: the built levels', and the
        // floor's own where it has any
        let mut shaders: Vec<Gd<Shader>> = self.shader.iter().cloned().collect();
        if patches_on() && map.rule_floor.is_some() {
            shaders.extend(self.sub_patches.shaders());
        } else if patches_on() && !map.outlined.is_empty() {
            shaders.extend(self.patches.shaders());
        }
        self.drone = Drone::new(self.live.flight.as_ref().ok(), map.camera.unwrap_or([0.0, -3.0, 2.0]), 1.0);
        self.drone.set_host_clip_start(self.host_clip_start);
        self.plain.whole.node = Some(self.surface_node(&map));
        self.plain.near.node = Some(self.surface_node(&map));
        // (the ones they're drawn with once the lens clip is pushed out)
        shaders.extend(plain::shaders(true));
        // (named for a test's segments: tests/xr_gpu.gd's "plain surfaces hidden")
        if let (Some(whole), Some(near)) = (self.plain.whole.node.as_mut(), self.plain.near.node.as_mut()) {
            whole.set_name("PlainWhole");
            near.set_name("PlainNear");
        }
        let mut first_draws = first_draws::FirstDraws::default();
        if let Some(frames) = map.frames.as_ref() {
            let made = frames::Frames::new(frames, &mut self.base_mut(), "ErSurfaceMap");
            for shader in made.shaders() {
                first_draws.add(&mut self.base_mut(), shader, frames.lines);
            }
            self.frames = Some(made);
        }
        for shader in &shaders {
            first_draws.add(&mut self.base_mut(), shader, false);
        }
        self.first_draws = first_draws;
        self.kept = Arc::new(Levels::default());
        workers::slow_from(&user_args());
        workers::held_from(&user_args());
        self.workers = Some(Workers::new(map.clone(), self.kept.clone(), self.clock, WORKERS));
        let Some((levels, world)) = World::from_text(&map.text, map.rho, map.k, &map.mesh) else { return };
        (self.world, self.text, self.levels) = (Some(Arc::new(world)), map.text.clone(), levels);
        if map.smooth.is_some() {
            let map = map.clone();
            let giving = std::thread::Builder::new().name("er chart".into()).spawn(move || map.give_floats());
            self.charting = Some((giving.expect("a thread for the chart's trees"), Instant::now()));
        }
        self.map = Some(map);
    }

    fn process(&mut self, _delta: f64) {
        let began = Instant::now();
        self.cost = TickCost { lap: Some(began), ..TickCost::default() };
        self.tick();
        self.warm_whole();
        let ended = Instant::now();
        self.cost.lap_to(PARTS.len(), ended, ended);
        let took = (ended - began).as_secs_f64();
        self.cost.total = took;
        self.cost.asked = map::asked_tally();
        self.spent += took;
        self.ticks += 1;
        let shown = self.base().is_visible_in_tree();
        self.first_draws.tick(shown);
        let last = self.ticked.replace(began);
        if let (Some(last), Some(found), Some(map)) = (last, self.below.as_ref(), self.map.as_ref()) {
            let k = map.k as f64;
            let depth = self.levels as f64 - (found.height.abs() * map.rho / LOW).ln() / k.ln();
            self.pace.saw(1e3 * took, (began - last).as_secs_f64(), depth);
        }
        mesh_data::frame_end();
    }
}

// (and the flight #[func]s every map class has alike: drone::flight_funcs!)
crate::drone::flight_funcs!(ErSurfaceMap, ErSurfaceMap::center_of);

#[godot_api]
impl ErSurfaceMap {
    /// Free flight: the camera moved by delta (Godot's axes, map units), then a frame of dt with the controls at rest
    /// (auto scale still at work)
    #[func]
    fn fly(&mut self, delta: Vector3, dt: f64) {
        if self.following {
            return;
        }
        let delta = map_axes(delta);
        let share = self.pace_share(delta, dt);
        self.drone.moved(delta.map(|x| x * share));
        let began = Instant::now();
        FLY_CALLS.with(|c| c.set(0));
        self.fly_frame(&[], &BTreeMap::new(), dt);
        FLY_LAST.with(|l| l.set(FLY_CALLS.with(|c| c.get())));
        self.fly_spent = began.elapsed().as_secs_f64();
    }

    /// The drone flown for dt by the controller's raw axes and the keyboard's overrides (a control's name to its
    /// effect, -1 to 1, one-way ones 0 to 1: the scene's inverts don't apply to them): drone::Drone::frame(), auto
    /// scale measuring to the surface below
    #[func]
    fn fly_controls(&mut self, axes: PackedFloat64Array, keys: VarDictionary, dt: f64) {
        let began = Instant::now();
        FLY_CALLS.with(|c| c.set(0));
        self.fly_frame(axes.as_slice(), &overrides(&keys), dt);
        FLY_LAST.with(|l| l.set(FLY_CALLS.with(|c| c.get())));
        self.fly_spent = began.elapsed().as_secs_f64();
    }

    /// The map at path read off the frame, for the next node made of it; "": none, the one read let go (reload.gd's:
    /// reloaded.rs's read_ahead())
    #[func]
    fn read_ahead(path: GString) {
        reloaded::read_ahead(&path.to_string());
    }

    /// Whether it's still being read
    #[func]
    fn reading_ahead() -> bool {
        reloaded::reading_ahead()
    }

    /// Whether the map is still being made ready off the frame (a smooth map's chart: charted()): it's held, hidden,
    /// neither flown nor followed till it is (main.gd's load_hold, whose LOAD_HOLD_MOST counts from then)
    #[func]
    fn loading(&self) -> bool {
        self.charting.as_ref().is_some_and(|(giving, _)| !giving.is_finished())
    }

    /// Whether the picture is whole: the map's own surface in, and no build of the floor's, that surface's or the frames'
    /// waiting, under way or still to be drawn (as every map's settled(): main.gd takes a map's picture once it is, and a
    /// movie each of its own, tests/replay_movie.gd). A drone flying on always asks for more.
    #[func]
    fn settled(&self) -> bool {
        !self.loading()
            && self.first_surface_in()
            && !self.to_write
            && self.uploads.is_empty()
            && self.workers.as_ref().is_none_or(|workers| workers.settled())
            && self.patches.settled()
            && self.sub_patches.settled()
            && self.plain.settled()
            && self.frames.as_ref().is_none_or(|frames| frames.settled())
    }

    /// Whether the map's own surface has come in once (its first build drawn, empty or not; or no map to build it):
    /// main.gd holds a new map, hidden, till it has (its load_hold)
    #[func]
    fn first_surface_in(&self) -> bool {
        self.map.is_none() || self.plain.whole.swaps > 0
    }

    /// Whether every level the last tick wanted is in the picture, the floor's and the frames', and the map's own surface,
    /// one that lets the drone fly on (a map loaded again takes the old one's place then: reload.gd). Builds may still be
    /// under way: in flight there always are, of levels drawn already and of the one ahead, which is kept at rest too
    /// till it's to be seen (waited for, a reload at rest on a smooth map took its whole MOST).
    #[func]
    fn caught_up(&self) -> bool {
        self.first_surface_in()
            && self.surface_lets_on()
            && self.floor_in
            && self.frames.as_ref().is_none_or(|f| f.unbuilt == 0 && f.behind == 0)
    }

    /// Whether the surface as drawn was built near enough to where the drone is now that the drone isn't stopped at it
    /// (MapAround::crossing() takes it for as far off the chart's own as SURFACE_OFF of the distance to where it was
    /// built: one from some seven levels up held the drone over the smooth Darb torus up to 0.4 s, till the next was in)
    fn surface_lets_on(&self) -> bool {
        self.plain.rays.as_ref().is_none_or(|shown| {
            let at = self.drone.pose.position;
            let far = (0..3).map(|a| (at[a] - shown.base[a]).powi(2)).sum::<f64>().sqrt();
            2.0 * SURFACE_OFF * far < self.height
        })
    }

    /// Whether what stands round the drone where it is now is built, as of the last tick: the map's own surface, the
    /// floor's levels and the frames' (after a jump the place before's are drawn till then: lesson.gd)
    #[func]
    fn surroundings_built(&self) -> bool {
        self.plain.up_to_date()
            && self.uploads.is_empty()
            && self.workers.as_ref().is_none_or(|w| w.load() == (0, 0))
            && self.frames.as_ref().is_none_or(|f| f.unbuilt == 0 && f.behind == 0)
    }

    /// The flight as drawn now, for a follower (the spectator view): one line of JSON (drone::flight_state()), its
    /// world the world's text (exact: World::from_text() reads it back) and its selection the map's name while it's
    /// selected
    #[func]
    fn flight_state(&self) -> GString {
        let Some(map) = self.map.as_ref() else { return GString::new() };
        let selected = (self.selected.then_some(map.name.as_str()), self.released);
        let world = self.text.as_str().into();
        GString::from(drone::flight_state("surface", &map.name, &self.drone, world, selected).as_str())
    }

    /// The click pressed (the add-on's click()): the map selected if the view points at its surface (points_at()), its
    /// scaling config applied again; at empty sky, nothing selected. A follower's selection is its pilot's
    /// (follow()): nothing.
    #[func]
    fn select_center(&mut self) {
        let Some(map) = self.map.clone() else { return };
        if self.following || !self.charted(false) || self.live.flight.is_err() {
            return;
        }
        let hit = self.meets(self.drone.view());
        (self.selected, self.released) = (hit, false);
        if hit && let Some(config) = map.config.as_ref() {
            self.live.apply_config(config);
        }
    }

    /// The click let go (the add-on's click(), released): with Auto Deselect, the map let go and the scene's default
    /// config applied (release()); a follower's, nothing
    #[func]
    fn click_released(&mut self) {
        let Some(map) = self.map.clone() else { return };
        if self.live.flight.as_ref().is_ok_and(|f| f.auto_deselect) && !self.following {
            self.release(&map);
        }
    }

    /// The scene's sky (empty: the host's own): color (linear), and with a sun its direction (Godot's axes), color,
    /// whole and starts (the cosines where its disc is whole and starts), brightness, and glow strengths and widths
    #[func]
    fn sky(&self) -> VarDictionary {
        self.map.as_ref().and_then(|m| m.sky.as_ref()).map(sky_dictionary).unwrap_or_default()
    }

    /// Settings the map was exported without, at defaults (JSON, group -> property -> value: the settings schema's);
    /// the map's own are kept (map::Live::fill())
    #[func]
    fn fill_settings(&mut self, defaults: GString) {
        if let Ok(defaults) = serde_json::from_str(&defaults.to_string()) {
            self.live.fill(&defaults);
        }
    }

    /// One setting changed (the settings panel's): group's property prop to value (JSON); "" if it's taken, else why not
    #[func]
    fn set_setting(&mut self, group: GString, prop: GString, value: GString) -> GString {
        let result = serde_json::from_str(&value.to_string())
            .map_err(|e| e.to_string())
            .and_then(|v| self.live.set(&group.to_string(), &prop.to_string(), v));
        GString::from(result.err().unwrap_or_default().as_str())
    }

    /// What the HUD's horizon is level with (Godot's axes; zero while hidden): the map's surface below (Horizon's Mesh)
    /// or its center, else the drone's gravity with the map let go
    #[func]
    fn horizon_down(&mut self) -> Vector3 {
        self.horizon_down_from(Vector3::ZERO)
    }

    /// The horizon's down from the camera moved by eyes (world units, Godot's axes: the headset's eyes off the drone's
    /// camera): toward the map's center as the eyes see it (it turns as the head moves about it), or with Horizon's
    /// Mesh square to the surface below the eyes (the head moving over it moves the foot, not the horizon)
    #[func]
    fn horizon_down_from(&mut self, eyes: Vector3) -> Vector3 {
        let (Some(map), Some(world)) = (self.map.clone(), self.world.clone()) else { return Vector3::ZERO };
        let Some(foot) = self.below.as_ref().map(|b| b.foot) else { return Vector3::ZERO };
        let rho = map.rho;
        let point = [rho * foot[0], rho * foot[1], rho * foot[2]];
        let center = self.mesh_origin(&map.chart(), &world);
        let origin = if center.iter().all(|x| x.abs() <= f32::MAX as f64) { center } else { point };
        // The point below the eyes: the camera's foot moved along the surface by the eyes' offset across it (the
        // surface flat that near), so leaning over it moves the foot with the head and the horizon stays square to it
        let e = drone::map_axes(eyes);
        let c = self.drone.shown().position;
        let up = [c[0] - point[0], c[1] - point[1], c[2] - point[2]];
        let height = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
        let point = if height > 0.0 {
            let n = [up[0] / height, up[1] / height, up[2] / height];
            let along = n[0] * e[0] + n[1] * e[1] + n[2] * e[2];
            [point[0] + e[0] - n[0] * along, point[1] + e[1] - n[1] * along, point[2] + e[2] - n[2] * along]
        } else {
            point
        };
        let target = self.selected.then_some((origin, Some(point)));
        let Ok(flight) = self.live.flight.as_ref() else { return Vector3::ZERO };
        self.drone.horizon_down(flight, &flight.features, target, e).map_or(Vector3::ZERO, godot_axes)
    }

    /// How far the fog's distances reach now (world units): the scene's fog distance at the drone's scale and its
    /// lens clip (Drone::fog_distance()), so it grows and shrinks with the drone and with where the view ends, as
    /// Blender's does; 0 without fog
    #[func]
    fn fog_distance(&self) -> f64 {
        let fog = self.map.as_ref().and_then(|m| m.sky.as_ref()).and_then(|s| s.fog.as_ref());
        fog.map_or(0.0, |f| self.drone.fog_distance(f.distance))
    }

    /// The HUD's readouts (Altitude, Speed, Scale, Scale Speed: those the scene shows), a line each
    #[func]
    fn readouts(&self) -> GString {
        let text = self.live.flight.as_ref().ok().map(|f| self.drone.readouts(f));
        GString::from(text.unwrap_or_default().as_str())
    }

    /// The camera's height over the surface (map units)
    #[func]
    fn height(&self) -> f64 {
        self.height
    }

    /// The host's Floor Detail (a share of 1, main.gd's: the panel's): each level of the floor is drawn out to that
    /// share of the cells the map gives it round the drone, so every level thins out alike, at every scale, and what's
    /// drawn falls as the share's square (the frames' too till Piece Size, 16 December 2026: set_piece_px()).
    #[func]
    fn set_detail(&mut self, share: f64) {
        self.detail = if share.is_finite() { share.clamp(0.05, 1.0) } else { 1.0 };
    }

    /// The host's View Reach (main.gd's: the panel's): each level of the frames built out ahead of the drone too, as far
    /// as its pieces are Piece Size, under a ceiling of its own (set_pieces_ahead())
    #[func]
    fn set_view_reach(&mut self, on: bool) {
        self.view_reach = on;
    }

    /// The frames' Piece Size: a piece drawn while it's this many pixels of a headset's eye or more, each level out to
    /// where its pieces are that size (frames.rs's Here::piece_cells)
    #[func]
    fn set_piece_px(&mut self, pixels: f64) {
        self.frames_host.set_piece_px(pixels);
    }

    /// The eyes this frame's picture is drawn from (each one's transform in the world and its projection), for the
    /// frames' pieces outside their view to be left out of what's drawn (frames/view.rs); `slack`, how far an eye may be
    /// from where it's said to be (the world's units). Called last in a frame's processing, every frame once begun.
    /// No eyes: everything is drawn (another camera draws this world too).
    #[func]
    fn frames_look(&mut self, eyes: Array<Transform3D>, lenses: Array<Projection>, slack: f64) {
        if let Some(frames) = self.frames.as_mut() {
            frames.look_from(&eyes, &lenses, slack);
        }
        // (and the floor's built levels' pieces: floor_view.rs)
        let ready = &self.ready;
        let given = frames::given(&eyes, &lenses);
        self.floor_view.look(&self.nodes, |d| ready.contains_key(&d), &given, (&eyes, &lenses), slack);
    }

    /// Whether the frames' faces turned away are drawn too (a test's --frames-both: frames/inside.rs)
    #[func]
    fn set_frames_both(&mut self, both: bool) {
        if let Some(frames) = self.frames.as_mut() {
            frames.set_both(both);
        }
    }

    /// A test's: every look checked a piece at a time (frames_view_stats()'s last numbers: the pieces in a view and
    /// not drawn, 0 always, then the same for each eye's own view), and the floor's pieces' too (floor_view_stats())
    #[func]
    fn set_frames_view_check(&mut self, on: bool) {
        if let Some(frames) = self.frames.as_mut() {
            frames.set_view_check(on);
        }
        self.floor_view.check = on;
    }

    /// What the floor's looks have done (floor_view.rs's FloorView::stats())
    #[func]
    fn floor_view_stats(&self) -> PackedFloat64Array {
        self.floor_view.stats()
    }

    /// A test's, with --floor-both: the built levels drawn with their polygons in the order they were built in, as
    /// they were before they were laid in pieces, or in pieces again
    #[func]
    fn set_floor_plain(&mut self, plain: bool) {
        self.floor_view.set_plain(plain, &mut self.nodes);
    }

    /// A test's: the floor's pieces left out in the first look they're outside the view, however many (a picture of
    /// any view then has that view's own pieces alone)
    #[func]
    fn set_floor_view_at_once(&mut self, on: bool) {
        self.floor_view.at_once = on;
    }

    /// What the looks have done (frames.rs's Frames::view_stats()); empty with no frames
    #[func]
    fn frames_view_stats(&self) -> PackedFloat64Array {
        self.frames.as_ref().map(|f| f.view_stats()).unwrap_or_default()
    }

    /// The furthest a level of the frames is built, in its cells (frames.rs's Here::reach_most: the device's); 0: none
    #[func]
    fn set_frames_reach_most(&mut self, cells: f64) {
        self.frames_host.set_reach_most(cells);
    }

    /// The frames' ceiling, in thousands (main.gd's: the device's, a test's --pieces-most): their instanced pieces drawn
    /// at most (frames::Here::most): over it every level of them is built less far, alike. 0: no limit.
    #[func]
    fn set_pieces_most(&mut self, thousands: f64) {
        self.frames_host.set_pieces_most(thousands);
    }

    /// The same with View Reach on, in thousands (main.gd's PIECES_AHEAD_..., a test's --pieces-ahead): what's built
    /// ahead counted too
    #[func]
    fn set_pieces_ahead(&mut self, thousands: f64) {
        self.frames_host.set_ahead_most(thousands);
    }

    /// The host's Plainer Far Frames (main.gd's: the panel's): the frames' pieces a little way off drawn with their
    /// solids' coarser levels of detail, as far as they stay within frames::FAR_PIXELS of a headset's eye of the full
    /// ones (frames::Here::lod); off, every piece in full
    #[func]
    fn set_far_arches(&mut self, on: bool) {
        self.frames_host.set_far_arches(on);
    }

    /// The host's Ease Fast Dives (main.gd's: the panel's): a dive slowed, smoothly, to the levels a second the frames
    /// can take (pace.rs); off, as fast as it's flown. A run's --pace=<ms> in its place (the tick's budget, a test's; 0:
    /// off)
    #[func]
    fn set_ease_dives(&mut self, on: bool) {
        self.pace.budget = user_args()
            .iter()
            .find_map(|a| a.strip_prefix("--pace=")?.parse().ok())
            .or(on.then_some(pace::BUDGET))
            .filter(|&ms: &f64| ms > 0.0);
    }

    /// Up from the camera's point below: toward the camera (Godot's axes); zero before the first tick
    #[func]
    fn up(&self) -> Vector3 {
        let (Some(found), Some(map)) = (self.below.as_ref(), self.map.as_ref()) else { return Vector3::ZERO };
        let rho = map.rho;
        let c = self.drone.shown().position;
        let d = [c[0] - rho * found.foot[0], c[1] - rho * found.foot[1], c[2] - rho * found.foot[2]];
        let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if length <= 0.0 || length.is_nan() {
            return Vector3::ZERO;
        }
        godot_axes([d[0] / length, d[1] / length, d[2] / length])
    }
}

thread_local! {
    /// The surface maps' shaders by their code (kept_shader())
    static SHADERS: std::cell::RefCell<BTreeMap<String, Gd<Shader>>> = const { std::cell::RefCell::new(BTreeMap::new()) };
}

/// The shader of this code, made once a run and kept from map to map: made anew at each map's load, Godot compiled every
/// one again in it, the same few codes on every surface map. Let go as Godot shuts down (let_go_shaders()).
pub(crate) fn kept_shader(code: &str) -> Gd<Shader> {
    SHADERS.with_borrow_mut(|kept| {
        kept.entry(code.to_string())
            .or_insert_with(|| {
                let mut shader = Shader::new_gd();
                shader.set_code(code);
                shader
            })
            .clone()
    })
}

fn let_go_shaders() {
    SHADERS.with_borrow_mut(|kept| kept.clear());
}

/// A shader compiled now: set on a material, which is when Godot compiles it. One first set in the tick its level was
/// first drawn held that frame: the supertiles' two, 65 to 77 ms of the headset's tick at the start of a flight's first
/// dive (the Darb sphere, 18 December 2026; 17 ms on the Mac).
pub(crate) fn warmed(shader: &Gd<Shader>) {
    ShaderMaterial::new_gd().set_shader(shader);
}

/// A tick's cost (s), part by part (ErSurfaceMap::tick_cost())
#[derive(Clone, Copy, Default)]
struct TickCost {
    total: f64,
    parts: [f64; 8],
    /// Of the ground part, a substitution floor's rungs cut and near cuts made this tick (s); its placing is
    /// SubPatches' own
    sub_cuts: [f64; 2],
    /// Levels written and their triangles, and the time they took (their nodes set); the corners uploaded and the
    /// time that took
    written: usize,
    triangles: usize,
    set: f64,
    uploaded: usize,
    upload: f64,
    /// The upload's parts: the bytes copied into Godot's arrays, the renderer taking them; and the corners left
    copy: f64,
    take: f64,
    waiting: usize,
    asked: map::AskedTally,
    /// The stretches of the tick no part timed, in the order they came: the part each came before (its index in
    /// PARTS; past them: the tick's end) and how long it took (s); how many, and when the last part ended. (A tick of
    /// 50 to 59 ms with no part over 2.2: the triangles monkey's first climb in the headset, 18 December 2026.)
    untimed: [(u8, f64); 12],
    laps: usize,
    lap: Option<Instant>,
}

/// The tick's parts by their index in TickCost's parts, as tick_cost() names them
pub(crate) const PARTS: [&str; 8] = ["below", "decide", "finish", "surface", "world", "writes", "frames", "ground"];

impl TickCost {
    /// A timed part of this index from began to now: the stretch before it, since the last part ended, is one nobody
    /// timed
    fn lap_to(&mut self, index: usize, began: Instant, now: Instant) {
        if let (Some(last), Some(slot)) = (self.lap, self.untimed.get_mut(self.laps)) {
            *slot = (index as u8, began.saturating_duration_since(last).as_secs_f64());
            self.laps += 1;
        }
        self.lap = Some(now);
    }
}

impl ErSurfaceMap {
    /// A part of the tick (its index in parts) since began, added to the means and to this tick's cost
    fn part(&mut self, index: usize, began: Instant) {
        let now = Instant::now();
        let took = (now - began).as_secs_f64();
        self.parts[index] += took;
        self.cost.parts[index] += took;
        self.cost.lap_to(index, began, now);
    }

    /// The map's own surface's node, under every level: the floor's color (or the tint); its mesh is built about the
    /// camera as it flies (surface_about())
    fn surface_node(&mut self, map: &Map) -> Gd<MeshInstance3D> {
        let mut node = MeshInstance3D::new_alloc();
        let mut material = self.material(0.0, map.colors.floor);
        // (its depth pass, below: the last of the solid things)
        material.set_render_priority(127);
        // (drawn twice, the levels writing no depth (util.rs's stenciled()): first with the solid things, for its depth
        // alone (PLAIN_DEPTH), so what's behind a hill stays hidden and the frames meet the floor; then after the
        // levels, where none of them is, lit and in the fog. Drawn once, lit and in the fog under every bar: 0.6 ms
        // of the headset's GPU a frame at the user's Penrose monkey's slow moment, 12.3 ms against 11.7, 17 December
        // 2026; the pictures the same)
        let [depth, after] = plain::shaders(false);
        let mut colored = self.material(0.0, map.colors.floor);
        colored.set_shader(&after);
        // (after every floor level: theirs are 1 to 126, place()'s ranking. The two passes' depths the same to the bit,
        // both shaders' vertex() alike: where they weren't, the depth pass's flat color would show as specks)
        colored.set_render_priority(127);
        material.set_shader(&depth);
        material.set_next_pass(&colored);
        node.set_material_override(&material);
        self.base_mut().add_child(&node);
        node
    }

    /// Whether the map's chart can be asked: a smooth one's trees are given (at once: a flat map's, or none loaded).
    /// Still being given, false, or with wait, once they are. A chart whose trees can't be given is no map: it's let
    /// go, as a file that can't be loaded is.
    fn charted(&mut self, wait: bool) -> bool {
        if self.charting.as_ref().is_some_and(|(giving, _)| !wait && !giving.is_finished()) {
            return false;
        }
        if let Some((giving, began)) = self.charting.take() {
            match giving.join().unwrap_or_else(|_| Err("the smooth chart's trees: their thread panicked".into())) {
                Ok(()) => {
                    godot_print!("ErSurfaceMap: the smooth chart ready in {:.2} s", began.elapsed().as_secs_f64())
                }
                Err(error) => {
                    drone::refused(&mut self.base_mut(), "ErSurfaceMap", &error);
                    self.map = None;
                }
            }
        }
        true
    }

    /// Every face of a smooth map asked about once, from the drone's outward (Warmer), once the map's first tick has
    /// all it asked for: that tick asks the chart's supplier up to 50 times near a map's top (its floor's first cuts,
    /// all in it), and asked with the warmer at the supplier too it waited 30 ms in the cloud and 0.1 and 0.5 s on the
    /// Mac, where the lock is seldom handed over: a map loaded again under a drone in flight held the picture for it
    /// (24 December 2026)
    fn warm_whole(&mut self) {
        if self.warmed {
            return;
        }
        let (Some(map), Some(world), Some(below)) = (self.map.as_ref(), self.world.as_ref(), self.below.as_ref())
        else {
            return;
        };
        self.warmed = true;
        if map.smooth.is_some() {
            self.warmer.get_or_insert_with(Warmer::new).ask(WarmJob::Whole {
                map: map.clone(),
                world: world.clone(),
                from: below.face,
                host: format!("ErSurfaceMap {}", map.name),
            });
        }
    }

    fn tick(&mut self) {
        if !self.charted(false) {
            self.stopped = "the chart on its way";
            return;
        }
        let Some(map) = self.map.clone() else { return };
        self.stopped = "start";
        let now = self.clock.elapsed().as_secs_f64();
        let chart = map.chart();
        let part = std::time::Instant::now();
        self.view_before = self.view_last;
        self.keep_world(&map, &chart);
        self.part(4, part);
        // (the tick's placings checked as Godot will draw them, at the scale the loop or recenter left the drone at)
        set_drawn_scale(self.drone.view_scale());
        let shown = self.drone.shown();
        self.view_last = Some((shown.position, shown.scale));
        let camera = shown.position;
        let Some(world) = self.world.clone() else { return };
        let text = self.text.clone();
        let corner = self.corner.take();
        let start = self.below.as_ref().map(|b| (b.face, b.base.0.clone(), b.base.1.clone())).or(corner);
        let part = std::time::Instant::now();
        let found = match map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, start.clone())) {
            Ok(found) => found,
            Err(error) => {
                godot_warn!("ErSurfaceMap: the point below: {error:?}");
                return;
            }
        };
        // The point below where the drone will be over the next second, asked on a thread of its own (Warmer): what
        // the chart is asked there for the first time is worked out off the frame
        if map.smooth.is_some() {
            if let Some((was, then)) = self.warm_from
                && now > then
            {
                let speed = (0..3).map(|i| (camera[i] - was[i]).powi(2)).sum::<f64>().sqrt() / (now - then);
                // (a drone all but still asks nothing new)
                if speed * WARM_AHEAD[WARM_AHEAD.len() - 1] > 0.25 * found.height.abs() * map.rho {
                    let points = WARM_AHEAD
                        .map(|t| [0, 1, 2].map(|i| camera[i] + (camera[i] - was[i]) / (now - then) * t))
                        .to_vec();
                    let start = (found.face, found.base.0.clone(), found.base.1.clone());
                    self.warmer.get_or_insert_with(Warmer::new).ask(WarmJob::Ahead {
                        map: map.clone(),
                        world: world.clone(),
                        points,
                        start,
                    });
                }
            }
            self.warm_from = Some((camera, now));
        }
        // The nearest part of the body, if it's another than the one the walk stays on (a knot's next strand, a
        // monkey's ear): the surface as it's drawn says when one is nearer, and a search of every face then finds it.
        // Looked for again only after a while where the search finds nothing nearer (the drawn one a little off)
        let mut found = found;
        self.nearer_wait = self.nearer_wait.saturating_sub(1);
        if self.nearer_wait == 0
            && let Some(drawn) = self.plain.rays.as_ref().filter(|shown| shown.scale > 0.0)
            && nearer_part(&drawn.rays, drawn.base, drawn.scale, camera, found.height.abs() * map.rho).is_some()
        {
            match map.asked(|| below_anywhere(&map.mesh, &chart, &map.search, &world, camera)) {
                Ok(other) if other.height.abs() < found.height.abs() => found = other,
                _ => self.nearer_wait = NEARER_WAIT,
            }
        }
        // Whether the camera is under the surface (inside the body): the side of it the point below is seen from, its
        // height's sign along the chart's normal there. A smooth chart with pieces no split makes regular gives the
        // point below no normal (the triangle monkey: its height is the distance alone, and the map was never
        // under: from inside its frames stood whole behind the floor): there by the chart's normal asked for at
        // that one point, as the frames stand by it.
        let normal = match found.normal {
            Some(normal) => Some(normal),
            None => {
                let u = (eternal_return_engine::numbers::quotient(&found.base.0, &world.n)
                    + found.d[0] * eternal_return_engine::numbers::quotient(&IBig::ONE, &world.n))
                .clamp(0.0, 1.0);
                let v = (eternal_return_engine::numbers::quotient(&found.base.1, &world.n)
                    + found.d[1] * eternal_return_engine::numbers::quotient(&IBig::ONE, &world.n))
                .clamp(0.0, 1.0);
                map.asked(|| chart.normal(found.face, u, v)).ok()
            }
        };
        self.under = match (found.normal, normal) {
            (Some(_), _) => found.height < 0.0,
            (None, Some(normal)) => {
                (0..3).map(|a| (camera[a] / map.rho - found.foot[a]) * normal[a]).sum::<f64>() < 0.0
            }
            (None, None) => self.under,
        };
        self.part(0, part);
        // A start on the surface itself (a map exported with the drone where Add Drone put it, a plane added at the same
        // place): sized by its height the drone had no size, its place wasn't a number, it couldn't be flown, and the
        // floor went on building ever finer levels (found by the whole repo's review, 24 December 2026). It starts a
        // cell of the world's own level over the surface instead, at the next tick.
        if !self.started && !self.following {
            let cell = frames::level_cell(&map, &world, found.face, &found.base.0, &found.base.1);
            if cell.is_finite()
                && found.height.abs() * map.rho < ON_SURFACE * cell
                && let Some(normal) = normal
            {
                self.drone.moved(normal.map(|x| cell * x));
                self.stopped = "a start on the surface";
                return;
            }
        }
        self.height = (found.height.abs() * map.rho).max(1e-300);
        // (the nearest the view draws anything: the drone's height over the surface, or the camera's clip start if
        // that's further, lens clip pushed out: the floor's detail goes by it, its parts no finer than there needs.
        // Pushed out on the smooth knot (12 December), the patches' bars were cut 256 ways for a drone 8 units up while
        // nothing nearer than 460,000 was drawn: 57 million triangles a frame)
        let nearest = self.height.max(self.drone.features.clip_start);
        if !self.started {
            // The drone sized at the first point below: DRONE_HEIGHT of its meters over the surface
            self.drone =
                Drone::new(self.live.flight.as_ref().ok(), self.drone.pose.position, self.height / DRONE_HEIGHT);
            self.drone.set_host_clip_start(self.host_clip_start);
            self.started = true;
        }
        let part = std::time::Instant::now();
        let finished = self.take_builds();
        self.part(5, part);
        let s = &map.settings;
        let settings = tick::Settings {
            focal: s.focal,
            bar: 2.0 * s.half_width,
            outline: s.outline,
            radius: s.radius * self.detail,
            min_bar_px: s.min_bar_px,
            sight: s.window * self.drone.features.clip_end,
            fade: s.fade.clone(),
            fade_grain: map.fade_grain,
            fade_steps: map.fade_steps,
            // (nothing nearer than the clip start is drawn: the finest level wanted is fine enough there, not under
            // the drone)
            near: self.drone.features.clip_start,
        };
        let at = cell_floor::Map {
            text: &text,
            world: &world,
            levels: self.levels,
            k: map.k,
            mesh: &map.mesh,
            chart: &chart,
            corner_edges: &map.corner_edges,
            motif: &map.motif,
            face: found.face,
            sides: map.mesh.sides(found.face),
            sigma: map.sigma[found.face],
            base: (&found.base.0, &found.base.1),
            d: found.d,
            height: found.height,
            foot: found.foot,
        };
        // A substitution map's view of the world now: what its kept levels read of the map, the world and the point
        // below, and the outlined motif's bars a kind (a giant level's bar under the drone)
        let rule_map = map.levels_map(&chart);
        let sub = map.rule_floor.as_ref().zip(rule_map.as_ref()).map(|(floor, of)| SubMap {
            map: of,
            rule: floor.rule,
            here: Here { text: &text, world: &world, levels: self.levels },
            below: &found,
            bars: &floor.inside,
            box_corner: map.constants.box_corner,
        });
        let kept = self.kept.clone();
        // (a cells map's level is built to hold as the drone dives on, workers::held(). A substitution map's as they
        // were: not measured yet)
        let held = if sub.is_some() { 1.0 } else { workers::held() };
        // (asked again if a smooth chart's trees lacked something: the builds finished kept for it)
        let part = std::time::Instant::now();
        let decided = match map.asked(|| match sub.as_ref() {
            Some(sub) => self.floor.tick(
                &mut self.motion,
                sub,
                &kept,
                camera,
                settings.clone(),
                &map.tunables,
                now,
                now,
                false,
                true,
                finished.clone(),
            ),
            None => self.floor.floor.tick(
                &mut self.motion,
                &at,
                camera,
                settings.clone(),
                &map.tunables,
                now,
                now,
                false,
                true,
                finished.clone(),
            ),
        }) {
            Ok(Ticked::Flight(decided)) => decided,
            Ok(Ticked::Start) => {
                self.stopped = "a start";
                return;
            }
            Err(error) => {
                godot_warn!("ErSurfaceMap: the tick: {error:?}");
                return;
            }
        };
        self.part(1, part);
        // The levels drawn with no builds this tick (patches.rs): a cells map's, each where what's drawn of it stays
        // inside the drone's face and on the surface (the engine's ground.rs). A level whose cells are small next to
        // the sight is a patch of cells round its lattice point under the drone, as far as its build would reach;
        // one whose cells are bigger is its bars near the drone cut to a box round the foot, and the levels coarser
        // than one whose bar holds that box aren't drawn at all. A level with little room to spare (to a side of its
        // face, or of its bend) is built as well, so the build is there by the time it can't be drawn this way.
        let mut patch_levels: Vec<PatchLevel> = Vec::new();
        let mut near_levels: Vec<(i64, usize)> = Vec::new();
        let mut left_why = String::new();
        let mut unbuilt = std::collections::BTreeSet::new();
        let mut faces_near = 1;
        let part = std::time::Instant::now();
        // (a level whose build was drawn last tick)
        let nodes = &self.nodes;
        let built = |d: i64| nodes.get(&d).is_some_and(|node| node.is_visible());
        // (and one that has a build, drawn or not, that isn't to be made again)
        let asked = |d: i64| decided.actions.iter().any(|a| matches!(a, Action::Ask { d: of, .. } if *of == d));
        let records = &self.floor.floor.records;
        let serves = |d: i64| records.is_drawn(d) && !asked(d);
        if map.rule_floor.is_none() && !map.outlined.is_empty() && patches_on() {
            let sight = s.window * self.drone.features.clip_end;
            let full = (s.radius * self.detail).ceil().max(2.0);
            let ahead: Vec<i64> = decided
                .actions
                .iter()
                .filter_map(|action| match action {
                    Action::Ask { d, shown, .. } if *shown <= 0.0 => Some(*d),
                    _ => None,
                })
                .collect();
            let decided_here = self.patches.decide(
                &map,
                &chart,
                &world,
                self.levels,
                &found,
                sight,
                full,
                self.height,
                nearest,
                &decided.wanted,
                &ahead,
                &built,
            );
            (patch_levels, near_levels, left_why, unbuilt, faces_near) = (
                decided_here.patch_levels,
                decided_here.near_levels,
                decided_here.left_why,
                decided_here.unbuilt,
                decided_here.faces_near,
            );
        }
        // A substitution map's levels drawn with no builds (sub_patches.rs): as supertiles where the sight is a few of
        // their tiles or more, cut near the foot where it's fewer
        let mut sub_drawn = sub_patches::Drawn::default();
        let foot_place = [0, 1, 2].map(|a| map.rho * found.foot[a]);
        if let (Some(sub), Some(of), true) = (sub.as_ref(), rule_map.as_ref(), patches_on()) {
            let sight = s.window * self.drone.features.clip_end;
            let full = (s.radius * self.detail).ceil().max(2.0);
            let today = patches::Today {
                world: &world,
                levels: self.levels,
                place: &|other, levels| map.place(&world, self.levels, other, levels).ok(),
            };
            let mut subs = std::mem::take(&mut self.sub_patches);
            let height = self.height;
            // (how far a level's outlines reach from the drone, if the drone is that near: a build's)
            let measured = self.floor.measured().cloned();
            let outlines = |d: i64| measured.as_ref().map(|m| m.outline_within(d)).filter(|&within| height < within);
            let cut_before = [subs.rung_cuts.1, subs.near_cuts.1];
            // (a map that follows another's flight, hidden till it's whole (a reload): its first cuts over as many
            // frames as they take, a while of each (FIRST_CUTS). Nothing's lost with a tick left off here: with no
            // build asked for yet, all it had decided was to ask for some, which the next one decides again)
            let first = self.following
                && !self.warmed
                && decided.actions.iter().all(|action| matches!(action, Action::Ask { .. }));
            let frame = self.ticked.map_or(0.0, |last| last.elapsed().as_secs_f64());
            let most = if first { FIRST_CUTS.max(FIRST_CUTS_SHARE * frame) } else { f64::INFINITY };
            match map.asked_within(most, || {
                subs.tick(
                    &map,
                    of,
                    &sub.here,
                    &found,
                    &kept,
                    &today,
                    &decided.wanted,
                    foot_place,
                    sight,
                    height,
                    nearest,
                    full,
                    &outlines,
                    &built,
                    &serves,
                )
            }) {
                Ok(None) => {
                    self.sub_patches = subs;
                    self.stopped = "its floor's first cuts";
                    return;
                }
                Ok(Some(drawn)) => {
                    let landing = self.floor.measured().and_then(|m| m.landing);
                    subs.cut_ahead(&map, &sub.here, &found, &today, foot_place, landing, self.motion.descent);
                    self.cost.sub_cuts = [subs.rung_cuts.1 - cut_before[0], subs.near_cuts.1 - cut_before[1]];
                    unbuilt.extend(drawn.unbuilt.iter().copied());
                    if left_why.is_empty() {
                        left_why = drawn.why.clone();
                    }
                    sub_drawn = drawn;
                }
                Err(error) => {
                    // (the floor left as the last frame drew it, as the finish's error below leaves it: gone on with
                    // nothing placed, every supertile and near cut was freed for a frame and cut again the next. The
                    // code review of 17 December 2026)
                    godot_warn!("ErSurfaceMap: the substitution floor's levels: {error:?}");
                    self.sub_patches = subs;
                    return;
                }
            }
            self.sub_patches = subs;
        }
        self.part(7, part);
        let acting = std::time::Instant::now();
        // (a level drawn as a patch, with room to spare, is not built; nor one finer than any wanted yet, asked ahead
        // of a dive, while the finest wanted is such a patch: finer, it has the room too. It was built at every loop of
        // a dive, 400,000 corners the smooth triangles monkey's, never drawn, and uploaded ahead of the coarse levels'
        // builds, which landed 2 to 5 loops late behind it: the jumps early in its slow dive, 18 December 2026)
        let finest = decided.wanted.iter().map(|w| w.0).max();
        let patched = finest.is_some_and(|finest| unbuilt.contains(&finest));
        let needless = |d: i64| unbuilt.contains(&d) || patched && finest.is_some_and(|finest| d > finest);
        // (and what has a build already waits its turn while a level has none)
        let waits = {
            let asked: Vec<(i64, f64)> = decided
                .actions
                .iter()
                .filter_map(|action| match action {
                    Action::Ask { d, priority, .. } if !needless(*d) => Some((*d, *priority)),
                    _ => None,
                })
                .collect();
            let under_way: Vec<i64> = self.floor.floor.jobs.iter().map(|(d, _)| *d).collect();
            let floor = &self.floor.floor;
            let most = floor.renewals_at_a_time(&self.motion, WORKERS);
            settle::renewals_held_back(&asked, &under_way, |d| floor.records.is_built(d), most)
        };
        for action in &decided.actions {
            match action {
                Action::Write { d, shown } => {
                    if let Some((mesh, triangles, from)) = self.ready.remove(d) {
                        self.write_level(&map, *d, mesh, triangles, *shown);
                        self.built_from.insert(*d, from);
                    }
                }
                Action::Drop { d } => {
                    self.ready.remove(d);
                }
                Action::Recolor { d, shown } => self.set_shown(*d, *shown),
                Action::Ask { d, priority, urgent, coarse, center, reach, .. } => {
                    if needless(*d) || waits.contains(d) {
                        continue;
                    }
                    let (Some(ask), Some(workers)) =
                        (self.floor.floor.build_ask_held(action, held), self.workers.as_ref())
                    else {
                        continue;
                    };
                    // (a build whose mesh is being uploaded is still under way to the floor)
                    let uploading = self.uploads.iter().any(|p| p.d == *d && p.result.is_ok());
                    // A substitution map's build still waiting is only rated again, not handed in again, while its
                    // middle is within FRESH of its reach of the new one, in the same world, and it's coarse if this one
                    // is (the add-on's build_level()): handed in again it went to the back of its level's work, and in
                    // a glide asked anew every tick it would wait for ever
                    let fresh = sub.is_some()
                        && self.floor.floor.jobs.iter().any(|(e, job)| {
                            let apart = (0..3).map(|a| (job.center[a] - center[a]).powi(2)).sum::<f64>().sqrt();
                            e == d && job.world == text && (job.coarse || !*coarse) && apart < map.fresh * reach
                        });
                    let asked = if uploading {
                        Asked::Running
                    } else if let Some(rated) = fresh.then(|| workers.rate(*d, *priority)).flatten() {
                        rated
                    } else {
                        let (world, text, levels) = (world.clone(), text.clone(), self.levels);
                        let below = sub.is_some().then(|| found.clone());
                        workers.ask(Job { d: *d, priority: *priority, ask, world, text, levels, camera, below })
                    };
                    match asked {
                        Asked::Submitted => self.floor.floor.submitted(
                            *d,
                            cell_floor::Job {
                                asked: now,
                                priority: *priority,
                                center: *center,
                                world: text.clone(),
                                coarse: *coarse,
                                urgent: *urgent,
                            },
                        ),
                        Asked::Running | Asked::Rated => self.floor.floor.rerated(*d, *priority, *urgent),
                    }
                }
                Action::Free { d } => {
                    if let Some(mut node) = self.nodes.remove(d) {
                        node.queue_free();
                    }
                    self.built_from.remove(d);
                }
                Action::Cancel { d } => {
                    if let Some(workers) = self.workers.as_ref() {
                        workers.cancel(*d);
                    }
                }
            }
        }
        self.to_write = decided.wanted.iter().any(|w| self.ready.contains_key(&w.0));
        self.part(5, acting);
        // What the floor wants drawn, for the stats line: its fine levels (the plain ones, fading in), its coarse ones
        // (whole bars, out to where one holds the view) and whether one does (9 December 2026: the knot's floor
        // pattern missing in a screenshot: which levels were wanted then)
        {
            let range = |coarse: bool| {
                let mut ds = decided.wanted.iter().filter(|w| w.2 == coarse).map(|w| w.0);
                let first = ds.next();
                first
                    .map(|a| ds.fold((a, a), |(lo, hi), d| (lo.min(d), hi.max(d))))
                    .map_or(String::from("-"), |(lo, hi)| format!("{lo}..{hi}"))
            };
            // (and how it's drawn: the levels with no builds, as patches or cut near the drone, and those left to the
            // builds, why the first of them is: too near a side of its face, or the surface too bent across it)
            let sub_level = |d: i64| sub_drawn.supers.contains(&d) || sub_drawn.near.iter().any(|level| level.0 == d);
            let left = decided
                .wanted
                .iter()
                .filter(|w| !self_drawn(&patch_levels, &near_levels, &unbuilt, w.0) && !sub_level(w.0))
                .count();
            self.wanted_note = format!(
                "wants fine {} coarse {}{}, {} as patches (split {}) {} cut near on {} faces ({} triangles; {} cuts so far of {} polygons, {:.2} ms each{}) {} built{}",
                range(false),
                range(true),
                if decided.covered { " covered" } else { "" },
                patch_levels
                    .iter()
                    .map(|level| level.d)
                    .chain(sub_drawn.supers.iter().copied())
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                patch_levels.iter().map(|level| format!("{}/{}", level.split, level.far)).max().unwrap_or_default(),
                near_levels
                    .iter()
                    .map(|level| level.0)
                    .chain(sub_drawn.near.iter().map(|level| level.0))
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                faces_near,
                self.patches.triangles + self.sub_patches.triangles,
                self.patches.cut.0,
                self.patches.cut.2,
                1000.0 * self.patches.cut.1 / self.patches.cut.0.max(1) as f64,
                if map.rule_floor.is_some() {
                    let (rungs, near) = (self.sub_patches.rung_cuts, self.sub_patches.near_cuts);
                    format!(
                        "; rungs {} cut, {:.2} ms each, {} from placed children, {} more cut ahead; near {} cut, {:.2} ms each (new {}, outgrown {}, fine {}, stray {}; {} put off); placing {:.2} ms, {} nodes of {} supertiles shown, {}k floats sent",
                        rungs.0,
                        1000.0 * rungs.1 / rungs.0.max(1) as f64,
                        self.sub_patches.rung_reused,
                        self.sub_patches.rung_ahead,
                        near.0,
                        1000.0 * near.1 / near.0.max(1) as f64,
                        self.sub_patches.recut[0],
                        self.sub_patches.recut[1],
                        self.sub_patches.recut[2],
                        self.sub_patches.recut[3],
                        self.sub_patches.recut_put_off,
                        1000.0 * self.sub_patches.placing,
                        self.sub_patches.shown.0,
                        self.sub_patches.shown.1,
                        self.sub_patches.sent / 1000
                    )
                } else {
                    format!(", {} put off", self.patches.put_off)
                },
                left,
                left_why
            );
            // (the run's arguments read once: each tick they were a GDScript call, 4% of the headset's main thread)
            static SUB_DEBUG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *SUB_DEBUG.get_or_init(|| user_args().iter().any(|a| a == "--sub-debug")) {
                self.wanted_note.push_str(&self.sub_patches.debug());
                self.wanted_note.push_str(&format!(" [records {}]", self.floor.floor.records.debug()));
            }
        }
        let part = std::time::Instant::now();
        let done = match map.asked(|| match sub.as_ref() {
            Some(sub) => self.floor.finish(sub, &kept, &decided.wanted, decided.covered),
            None => self.floor.floor.finish(&at, &decided.wanted, decided.covered),
        }) {
            Ok(done) => done,
            Err(error) => {
                godot_warn!("ErSurfaceMap: the finish: {error:?}");
                return;
            }
        };
        self.part(2, part);
        // Each level placed about the camera, finer on top: drawn finest first, a coarser one only where none finer is
        // (the stencil: util.rs's stenciled()), every level at its true depth and the map's own surface PLAIN_BEHIND
        // back, below them all. From under the surface (the camera inside the body) the same: the floor is where it is from both
        // sides, and of the 3D frames, which stand on its far side, one sees from inside what reaches through it,
        // their sunk feet. That's the frames' own doing (Frames::set_under(): each piece drawn up to its own ground
        // and no further), not the floor's depth: the surface as it's drawn is off the chart's own by a share of its
        // distance, more than a far frame's foot is deep, and every way of hiding the frames behind it moved with
        // the distance (6 and 7 December 2026: drawn a step or two back it cut them off a tenth of their distance
        // high, "the floor moves as i get closer to it"; at its true depth their feet were "growing out of the
        // floor"; far back they stood whole, which isn't what's there).
        //
        // Ranked by the levels' numbers, the engine's own order (the add-on's): finest first. A level's number is its
        // size whatever world it was built in: one kept from before a loop is the same level, and its place's scale
        // only says how much smaller today's units are. (From 9 to 11 December 2026 they were ranked by that scale
        // over k to the number, taken for the cells' size: a level built some loops back, as the fine ones a dive
        // builds ahead are, was ranked that many levels coarser than it is and drawn behind coarser levels, whose
        // bars then covered its design: the user's "strapwork pattern missing or flickering on the floor". Flown
        // both ways with the frames hidden, 3 heights a second: 106 pops, the most 8.9% of the picture, 12 of them
        // at a loop, by the scale; 52, 2.6% and 1 by the number, those left a level landing.)
        //
        // The levels drawn as patches take their places in the one order, and their builds, if they have any, aren't
        // drawn.
        let sub_levels: Vec<i64> =
            sub_drawn.supers.iter().copied().chain(sub_drawn.near.iter().map(|level| level.0)).collect();
        self.patched = patch_levels
            .iter()
            .map(|level| level.d)
            .chain(near_levels.iter().map(|level| level.0))
            .chain(sub_levels.iter().copied())
            .chain(unbuilt.iter().copied())
            .collect();
        // (one of these is drawn this tick, or under a bar that holds the view: nothing of it is still to come)
        let records = &self.floor.floor.records;
        self.floor_in = decided.wanted.iter().all(|(d, ..)| self.patched.contains(d) || records.is_drawn(*d));
        // (and one that was last tick, is wanted still and isn't now is a flash of what's under it. One drawn with no
        // build has its build in its place but where that's to be made again. An empty one that isn't says that nothing
        // of the level is in sight: a near cut holds bars from many loops back, when the sight was far wider)
        let lost = |&(d, unbuilt): &(i64, bool)| {
            decided.wanted.iter().any(|level| level.0 == d)
                && !self.patched.contains(&d)
                && !(done.pushed.contains(&d) || records.is_drawn(d) && !(unbuilt && asked(d)))
        };
        self.levels_gone += self.levels_in.iter().filter(|&level| lost(level)).count();
        self.levels_in.clear();
        self.levels_in.extend(
            decided
                .wanted
                .iter()
                .map(|level| (level.0, self.patched.contains(&level.0)))
                .filter(|&(d, unbuilt)| unbuilt || records.is_drawn(d)),
        );
        let mut order: Vec<i64> = done
            .pushed
            .iter()
            .copied()
            .filter(|d| !self.patched.contains(d))
            .chain(patch_levels.iter().map(|level| level.d))
            .chain(near_levels.iter().map(|level| level.0))
            .chain(sub_levels.iter().copied())
            .collect();
        order.sort_unstable_by(|a, b| b.cmp(a));
        order.dedup();
        // (each one's draw order, 1 up from the finest, the built levels with the rest: what puts a finer level over a
        // coarser one, each drawn where none before it was. A substitution map's ranked only its supertiles once, its
        // built levels drawn first at 0: the code review of 16 December 2026. Past 126 levels drawn at once, which no
        // map comes near, the coarsest would share the last place.)
        let priority: BTreeMap<i64, i32> =
            order.iter().enumerate().map(|(k, d)| (*d, (1 + k as i32).min(126))).collect();
        let shown: Vec<i64> = done.places.iter().map(|(d, _, _)| *d).filter(|d| !self.patched.contains(d)).collect();
        for (d, node) in self.nodes.iter_mut() {
            if !shown.contains(d) {
                node.set_visible(false);
            }
        }
        self.placed =
            shown.len() + patch_levels.len() + near_levels.len() + sub_drawn.supers.len() + sub_drawn.near.len();
        {
            // Each patch from its own units (a cell a unit) to the map's, about the camera: its lattice point, a
            // cell's two sides, and the face's normal there
            let placed: Vec<patches::Placed> = patch_levels
                .iter()
                .map(|level| {
                    let column = |a: V3| Vector3::new(a[0] as f32, a[1] as f32, a[2] as f32);
                    let (u, v) = (level.lattice.eu, level.lattice.ev);
                    let (eu, ev) = (column(u), column(v));
                    // (the normal in f64: a far level's cell sides some 1e19 long, their cross product in floats
                    // was past a float's range and came out not a number, the patch hidden and Godot's error every
                    // frame; the user's strapwork torus followed again, 14 December 2026)
                    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                    let length = |a: V3| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
                    let w = n.map(|x| x * length(u) / length(n));
                    let normal = column(w);
                    // The surface's second order in the patch's own units: each of the lattice's curve terms through
                    // the inverse of the columns (eu, ev, the normal as long as eu), all over |eu| first so their
                    // products stay within a float's range however big the level
                    let s = length(u).max(1e-300);
                    let (a, b, c) = (u.map(|x| x / s), v.map(|x| x / s), w.map(|x| x / s));
                    let cross = |p: V3, q: V3| {
                        [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]]
                    };
                    let dot = |p: V3, q: V3| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
                    let (bc, ca, ab) = (cross(b, c), cross(c, a), cross(a, b));
                    let det = dot(a, bc);
                    let own = |t: V3| {
                        let t = t.map(|x| x / s);
                        let x = [dot(bc, t), dot(ca, t), dot(ab, t)].map(|x| if det != 0.0 { x / det } else { 0.0 });
                        Vector3::new(x[0] as f32, x[1] as f32, x[2] as f32)
                    };
                    let curve = level.lattice.curve.map(own);
                    let curve = if curve.iter().all(|c| c.is_finite()) { curve } else { [Vector3::ZERO; 3] };
                    let high = level.lattice.high.map(|high| high.map(own));
                    let high = high.filter(|high| high.iter().all(|c| c.is_finite()));
                    let at = column([0, 1, 2].map(|a| level.lattice.origin[a] - camera[a]));
                    let transform = Transform3D::new(Basis::from_cols(eu, ev, normal), at);
                    patches::Placed {
                        d: level.d,
                        sides: level.sides,
                        radius: level.radius,
                        split: level.split,
                        far: level.far,
                        curve,
                        high,
                        curve_at: Vector2::new(level.lattice.curve_at[0] as f32, level.lattice.curve_at[1] as f32),
                        clip: level.clip,
                        outlined: level.outlined,
                        transform,
                        shown: level.shown,
                    }
                })
                .collect();
            let near: Vec<patches::PlacedNear> =
                near_levels.iter().map(|&(d, face)| patches::PlacedNear { d, face }).collect();
            let part = std::time::Instant::now();
            let mut patches = std::mem::take(&mut self.patches);
            patches.rank = priority.clone();
            // (the floors' meshes are made on the builds' workers: meshes.rs)
            let lane = self.workers.as_ref().map(|workers| workers.lane());
            patches.place(&mut self.base_mut(), &map, lane.as_ref(), &placed);
            // (a level's node is made when it's first cut, with the built levels' material)
            let (shader, floor) = (self.shader.clone().expect("made at ready"), map.colors.floor);
            let material = |d: i64| {
                let mut material = ShaderMaterial::new_gd();
                material.set_shader(&shader);
                material.set_shader_parameter("shown", &1.0f64.to_variant());
                material.set_shader_parameter("floor_color", &linear_uniform(floor));
                material.set_shader_parameter("table", &patches::color_table(&map, d));
                material
            };
            patches.place_near(&mut self.base_mut(), camera, &near, &material);
            self.patches = patches;
            // A substitution map's (sub_patches.rs)
            let mut subs = std::mem::take(&mut self.sub_patches);
            subs.rank = priority.clone();
            if map.rule_floor.is_some() {
                let shown = |d: i64| decided.wanted.iter().find(|w| w.0 == d).map_or(1.0, |w| w.1);
                let mut levels: Vec<i64> = sub_levels.clone();
                levels.sort_unstable();
                levels.dedup();
                // (outlined where the drone is within a level's outlines' reach, if it's that near, as a build's:
                // cell_floor.rs's build_ask(); each level's from the first's by the loop factor, a level's shrink being
                // worked out exactly each time)
                let height = self.height;
                let loop_factor = map.rule_floor.as_ref().map_or(1.0, |floor| floor.rule.loop_factor);
                let first = levels.first().copied().unwrap_or(0);
                let reference = self.floor.measured().map(|m| m.outline_within(first));
                let placed: Vec<sub_patches::Placed> = levels
                    .iter()
                    .map(|&d| {
                        let outline_within = reference
                            .map(|within| within * loop_factor.powi((first - d) as i32))
                            .filter(|&within| height < within);
                        sub_patches::Placed { d, shown: shown(d), outline_within }
                    })
                    .collect();
                let (here_levels, height) = (self.levels, self.height);
                let today = patches::Today {
                    world: &world,
                    levels: here_levels,
                    place: &|other, levels| map.place(&world, here_levels, other, levels).ok(),
                };
                subs.place(
                    &mut self.base_mut(),
                    &map,
                    lane.as_ref(),
                    &today,
                    camera,
                    foot_place,
                    height,
                    nearest,
                    &placed,
                    &material,
                );
            }
            self.sub_patches = subs;
            self.part(7, part);
        }
        for (d, center, scale) in &done.places {
            if self.patched.contains(d) {
                continue;
            }
            if let Some(node) = self.nodes.get_mut(d) {
                let at = [center[0] - camera[0], center[1] - camera[1], center[2] - camera[2]];
                let (at, scale) = (Vector3::new(at[0] as f32, at[1] as f32, at[2] as f32), *scale as f32);
                // (a level built many levels up, in a dive faster than its builds, placed past a float's range here:
                // not drawn, as Godot can't place it)
                if !placeable(&[at.x, at.y, at.z, scale]) {
                    node.set_visible(false);
                    continue;
                }
                node.set_position(at);
                node.set_scale(Vector3::splat(scale));
                node.set_visible(true);
                if let Some(material) = node.get_material_override() {
                    patches::ordered(&mut material.cast::<ShaderMaterial>(), priority.get(d).copied().unwrap_or(0));
                }
            }
        }
        // The map's own surface, under them all: the giant level's color the drone is in (its paint's, or its strip's:
        // the outline), else the floor's
        let tint = match done.tint {
            Some((source, (strip, paint))) => {
                let table = map.level_colors(source);
                table.get(3 * paint.max(0) as usize + strip as usize).copied().unwrap_or(map.colors.floor)
            }
            None => map.colors.floor,
        };
        self.tint_shown = done.tint;
        // The map's own surfaces, the whole one and the near one: their builds taken, uploaded and asked for again, then
        // placed under every level (plain.rs)
        let clip_end = self.drone.features.clip_end;
        let part = std::time::Instant::now();
        let around = plain::Around {
            map: &map,
            world: &world,
            text: &text,
            today: &self.text,
            levels: self.levels,
            camera,
            clip_end: self.drone.features.clip_end,
            height: self.height,
        };
        self.plain.tick(&around);
        self.part(3, part);
        self.plain.place(camera, self.height, self.drone.features.clip_start, PLAIN_BEHIND, tint);
        // The 3D frames, standing on the floor's surface (not pushed)
        if let (Some(frames_map), Some(frames)) = (map.frames.as_ref(), self.frames.as_mut()) {
            frames.set_under(self.under);
            let here = frames::Here {
                on: frames::Lattice::Surface(frames::Surface {
                    map: &map,
                    mesh: &map.mesh,
                    world: &world,
                    k: map.k,
                    below: &found,
                    kept: &kept,
                    clock: self.clock,
                }),
                text: &text,
                levels: self.levels,
                camera,
                forward: self.drone.view(),
                // (the nearest the view draws anything: the frames' detail goes by it as the floor's does)
                h: nearest,
                clip_end,
                piece_cells: self.frames_host.piece_cells(),
                reach_most: self.frames_host.reach_most,
                reach: self.view_reach,
                most: self.frames_host.pieces_most,
                ahead_most: self.frames_host.ahead_most,
                lod: self.frames_host.lod,
                whole: self.frames_whole,
            };
            let part = std::time::Instant::now();
            frames.tick(frames_map, &here, &mut self.motion, &map.tunables);
            self.part(6, part);
        }
        self.below = Some(found);
        self.stopped = "";
    }
}

impl ErSurfaceMap {
    /// Whether a ray from the camera along way (a unit vector, the map's axes) meets the surface within the clip end:
    /// tried against the map's own surface as it's drawn (its polygons, built about the camera: what's seen is what's
    /// clicked). It was sphere traced by the point below's height, which on a body with hollows isn't how far the
    /// surface is: on the monkey a third of the rays over the view were wrong (most met the sky), and on a smooth
    /// chart a step landed just past the surface and ran on inside (the user couldn't select the monkey, 6 December
    /// 2026; tests/click_what_you_see.gd). Before the first surface is built, traced that way still.
    /// The map let go as Auto Deselect lets go of it: the scene's default config applied
    fn release(&mut self, map: &Map) {
        (self.selected, self.released) = (false, true);
        if let Some(config) = map.configs.default.as_ref() {
            self.live.apply_config(config);
        }
    }

    fn meets(&self, way: V3) -> bool {
        let from = self.drone.shown().position;
        let reach = self.drone.features.clip_end;
        if let Some(shown) = self.plain.rays.as_ref().filter(|shown| shown.scale > 0.0) {
            let o = [0, 1, 2].map(|a| (from[a] - shown.base[a]) / shown.scale);
            return shown.rays.first(o, way, reach / shown.scale).is_some();
        }
        let (Some(map), Some(world)) = (self.map.clone(), self.world.clone()) else { return false };
        let chart = map.chart();
        let mut start = self.below.as_ref().map(|b| (b.face, b.base.0.clone(), b.base.1.clone()));
        let mut along = 0.0;
        for _ in 0..256 {
            let p = [from[0] + way[0] * along, from[1] + way[1] * along, from[2] + way[2] * along];
            let Ok(found) = map.asked(|| below(&map.mesh, &chart, &map.search, &world, p, start.clone())) else {
                break;
            };
            let height = found.height.abs() * map.rho;
            if height <= 1e-6 * (along + height) {
                return true;
            }
            along += height;
            if along > reach {
                break;
            }
            start = Some((found.face, found.base.0.clone(), found.base.1.clone()));
        }
        false
    }

    /// How much of free flight's move (map units) the pace lets it make in dt: as Features' approach_share() of a
    /// flown one. All of it with no pace held, through the surface if it's longer than the height (a frame of a second,
    /// a test's): held to the whole way there, it ended on the surface, the height only rounding, and the world looped
    /// some 50 levels deeper in that frame, without end on a flat map, where the height was 0 (25 December 2026).
    fn pace_share(&self, moved: V3, dt: f64) -> f64 {
        let (Some(found), Some(map)) = (self.below.as_ref(), self.map.as_ref()) else { return 1.0 };
        let rate = self.pace.rate(map.k as f64);
        if rate == f64::INFINITY {
            return 1.0;
        }
        let most = -(-rate * dt).exp_m1();
        let at = self.drone.pose.position;
        let way = [0, 1, 2].map(|i| map.rho * found.foot[i] - at[i]);
        let toward: f64 = (0..3).map(|i| moved[i] * way[i]).sum();
        let square: f64 = way.iter().map(|x| x * x).sum();
        if toward > most * square { most * square / toward } else { 1.0 }
    }

    /// A frame of dt: the drone flown by the raw axes and the keyboard's overrides (drone::Drone::frame()), auto scale
    /// measuring to the surface below (the point below the camera at each step)
    fn fly_frame(&mut self, axes: &[f64], keys: &BTreeMap<String, f64>, dt: f64) {
        let (Some(map), Some(world)) = (self.map.clone(), self.world.clone()) else { return };
        if !self.started || self.live.flight.is_err() || self.following {
            return;
        }
        // Select Nearest: the map is the one object there is, selected (its config applied) whenever it's let go
        if !self.selected && self.live.flight.as_ref().is_ok_and(|f| f.select_nearest) {
            (self.selected, self.released) = (true, false);
            if let Some(config) = map.config.as_ref() {
                self.live.apply_config(config);
            }
        }
        let start = self.below.as_ref().map(|b| (b.face, b.base.0.clone(), b.base.1.clone()));
        let chart = map.chart();
        let origin = self.mesh_origin(&chart, &world);
        // Past float32's range (a map over 2^128 units deep: the endless planes start 1,000 levels down), the point
        // below: the add-on's get_pivot_vector() falls back to it past a float's range, and Blender's float32 drone
        // can't be turned about a point further out (pivoting about one 10^301 away flung the drone out of range)
        let center = Some(origin).filter(|c| c.iter().all(|x| x.abs() <= f32::MAX as f64));
        let Ok(flight) = self.live.flight.as_ref() else { return };
        let drawn =
            self.plain.rays.as_ref().filter(|shown| shown.scale > 0.0).map(|s| (s.rays.clone(), s.base, s.scale));
        let mut around = MapAround { map: &map, chart, world: &world, start, center, selected: self.selected, drawn };
        self.drone.features.approach_most = self.pace.rate(map.k as f64);
        self.drone.frame(flight, &flight.features, axes, &|name: &str| keys.get(name).copied(), dt, &mut around);
    }
}

/// What the drone flies over on a surface map, for the core's features: the point below, from near where the last was
/// found (start), and the mesh's origin (None past a float's range)
struct MapAround<'a> {
    map: &'a Map,
    chart: Chart<'a>,
    world: &'a World,
    start: Option<(usize, IBig, IBig)>,
    center: Option<V3>,
    selected: bool,
    /// The map's own surface as it's drawn, for rays: its polygons, and where its base is and how many times bigger
    /// its units are in the world now
    drawn: Option<(Arc<rays::Rays>, V3, f64)>,
}

impl MapAround<'_> {
    fn below(&self, p: V3) -> Option<Below> {
        FLY_CALLS.with(|c| c.set(c.get() + 1));
        self.map.asked(|| below(&self.map.mesh, &self.chart, &self.map.search, self.world, p, self.start.clone())).ok()
    }
}
thread_local! {
    /// How many times the flight's step asked for the point below (MapAround::below()): counted through a step, and
    /// the last step's count kept (tick_cost()'s "fly_calls", beside "fly", the step's time)
    static FLY_CALLS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static FLY_LAST: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

impl Surroundings for MapAround<'_> {
    /// The point below p: the map's surface, which auto scale and gravity always measure to (surface_only); its
    /// origin the mesh's (a torus's center), which zoom and orbit turn about and tidal lock without its Mesh setting
    /// measures to, as in the add-on (the point below past a float's range)
    fn measure(&mut self, p: V3) -> Option<Target> {
        if !self.selected {
            return None;
        }
        let found = self.below(p)?;
        let rho = self.map.rho;
        let mut point = [rho * found.foot[0], rho * found.foot[1], rho * found.foot[2]];
        // (the nearest part of the body, where it's another than the one the point below is on: the drawn surface's
        // own nearest point, until the tick's search has moved the point below there)
        if let Some((rays, base, scale)) = &self.drawn
            && let Some(nearer) = nearer_part(rays, *base, *scale, p, found.height.abs() * rho)
        {
            point = nearer;
        }
        Some(Target {
            origin: self.center.unwrap_or(point),
            nearest: Some(point),
            surface_only: true,
            rotation: [1.0, 0.0, 0.0, 0.0],
            selection: 1,
        })
    }

    /// A step through the surface (the add-on's surface.crossing()): how far along it the surface as it's drawn is
    /// met, and how far past that the step ends. It was told by the point below's height at both ends, the first over
    /// the surface and the last under it: on a body with hollows the point below a step's end is another part's
    /// (skimming one face into another, a wall, a fold: the end is over the face it skimmed still), and a fast drone
    /// flew through what it had selected (the user, 6 December 2026: "i wonder if the drone doesnt have enough time to
    /// tell which plane is closest"). Told that way as well, and the nearer of the two taken.
    fn crossing(&mut self, a: V3, b: V3) -> Option<(f64, f64)> {
        let step = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        // Where the step meets the surface as it's drawn (how far along it)
        // (short of it by how far off the chart's own surface it may be there: its cells are flat to a share of their
        // distance from where it was built about, SURFACE_OFF of it with room to spare. Built from far, flown up to
        // fast, it stood inside the chart's by more than the drone's height, and a drone stopped at it was through;
        // the next one, built from nearer, lets the drone on)
        let met = self.drawn.as_ref().filter(|_| step > 0.0).and_then(|(rays, base, scale)| {
            let from = [0, 1, 2].map(|x| (a[x] - base[x]) / scale);
            let way = [0, 1, 2].map(|x| (b[x] - a[x]) / step);
            let reach = step / scale;
            // (a ray as long as the step and the band: the surface just past the step's end is within its band too)
            let most =
                reach + SURFACE_OFF * (from.iter().map(|x| x * x).sum::<f64>().sqrt() + reach) / (1.0 - SURFACE_OFF);
            rays.first(from, way, most).and_then(|met| {
                let at = [0, 1, 2].map(|x| from[x] + way[x] * met);
                let short = (met - SURFACE_OFF * at.iter().map(|x| x * x).sum::<f64>().sqrt()).max(0.0);
                (short <= reach).then_some(short * scale)
            })
        });
        // ... and by the point below, the chart's own surface where the step starts over it: the one drawn is off it
        // by its cells' share of their distance when it was built, which after a dive of many levels is more than the
        // drone's whole height (the last one drawn until the next is built), and a drone stopped at that one only
        // was through the chart's
        let below = (|| {
            let s = self.below(a)?.height * self.map.rho;
            if s <= 0.0 || s > step {
                return None;
            }
            let e = self.below(b)?.height * self.map.rho;
            (e <= 0.0).then_some((s, e))
        })();
        match (met, below) {
            (Some(met), Some((s, e))) if met > step * s / (s - e) => Some((s, e)),
            (Some(met), _) => Some((met, met - step)),
            (None, below) => below,
        }
    }
}

impl ErSurfaceMap {
    /// The mesh's origin in map units, for the world now (worked out once a world)
    fn mesh_origin(&mut self, chart: &Chart, world: &World) -> V3 {
        if let Some((text, origin)) = &self.center
            && *text == self.text
        {
            return *origin;
        }
        let origin = self
            .map
            .as_ref()
            .map_or(world.origin(chart), |map| map.asked(|| world.origin(chart)))
            .unwrap_or([f64::INFINITY; 3]);
        self.center = Some((self.text.clone(), origin));
        origin
    }

    /// A loop or a recenter if the drone has left the world's comfort (the add-on's surface.loop() and recenter()):
    /// lower than LOW, a dive (the anchor's own point on the next finer lattice: everything in map units k times
    /// bigger), as many levels as it takes to come back over LOW (dives()); higher than LOW k^2, a climb (onto the
    /// coarser lattice point under the drone first); further from the anchor than the map's recenter reach (so many
    /// units, or heights), a recenter (onto the lattice point under it), a dive that far out onto the finer lattice
    /// point under it at once. The camera is carried over as the new world places the old one (enter_world()). A
    /// follower's world is its pilot's alone: it neither loops nor recenters on its own.
    fn keep_world(&mut self, map: &Map, chart: &Chart) {
        if self.following {
            return;
        }
        let (Some(found), Some(world)) = (self.below.clone(), self.world.clone()) else { return };
        let k = map.k;
        let units = found.height.abs();
        let height = units * map.rho;
        let level = if height < LOW {
            self.levels + dives(height, k)
        } else if height > LOW * (k * k) as f64 && self.levels > 0 {
            self.levels - 1
        } else {
            self.levels
        };
        let c = self.drone.pose.position;
        let far = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt() / map.rho;
        let near = far < map.recenter_units.max(units * map.recenter_heights);
        let key = if level > self.levels && near {
            let kb = IBig::from(k).pow((level - self.levels) as usize);
            map.mesh.key(world.face, &(&world.u * &kb), &(&world.v * &kb), &(&world.n * &kb))
        } else {
            if level == self.levels && near {
                return;
            }
            // The lattice point of the level nearest the point below (a dive too, far out: a fast dive dived every
            // tick and never recentered, and the drone's place off the anchor, k times further in map units with each
            // dive while its height stayed, outgrew the floats' room for its height in a second)
            let m = IBig::from(k).pow(level as usize);
            let Some((u, v)) = cell_place(self.levels, k, (&found.base.0, &found.base.1), found.d, level) else {
                return;
            };
            let (i, j) = nearest_point_exact(map.mesh.sides(found.face), &u, &v, &m);
            map.mesh.key(found.face, &i, &j, &m)
        };
        let text = world_text(level, &key);
        if text == self.text {
            return;
        }
        let Some((levels, new)) = World::from_text(&text, map.rho, k, &map.mesh) else { return };
        if let Err(error) = self.enter_world(map, chart, text.clone(), levels, new, true) {
            godot_warn!("ErSurfaceMap: placing the world {text}: {error:?}");
        }
    }

    /// Into the world of that text (levels and new: World::from_text()'s), placed where it is in the world now
    /// (World::place_of(): exactly): the surface drawn, built in an earlier world, carried into it as the camera is
    /// till it's built again, and with carry_drone the drone too (a loop's or a recenter's: a follower's pose is its
    /// pilot's, in the new world already). The floor and the frames place what they built in another world
    /// themselves. A world that can't be placed is entered all the same by a follower, with no surface till it's
    /// built in it; a loop or a recenter stays where it is (Err). The placing: where the world before is in this one
    /// (offset, and how many times bigger its units are here), None if it couldn't be placed.
    fn enter_world(
        &mut self,
        map: &Map,
        chart: &Chart,
        text: String,
        levels: i64,
        new: World,
        carry_drone: bool,
    ) -> Result<Option<(V3, f64)>, eternal_return_engine::smooth::Stop> {
        let placed = match self.world.clone() {
            Some(world) => map.asked(|| new.place_of(chart, &world, map.k, levels, self.levels)).map(Some),
            None => Ok(None),
        };
        let placing = placed.as_ref().ok().copied().flatten();
        match placed {
            Ok(Some((offset, scale))) => {
                if carry_drone {
                    self.drone.rescale(scale, offset);
                }
                for view in [&mut self.view_last, &mut self.view_before].into_iter().flatten() {
                    *view = ([0, 1, 2].map(|a| offset[a] + scale * view.0[a]), scale * view.1);
                }
                if let Some(shown) = self.plain.rays.as_mut() {
                    shown.base = [0, 1, 2].map(|a| offset[a] + scale * shown.base[a]);
                    shown.scale *= scale;
                }
                for mark in &mut self.marks {
                    mark.rescale(offset, scale);
                }
                for kept in [&mut self.plain.whole.shown, &mut self.plain.near.shown] {
                    if let Some(shown) = kept.as_mut() {
                        shown.base = [0, 1, 2].map(|a| offset[a] + scale * shown.base[a]);
                        shown.reach *= scale;
                        shown.scale *= scale;
                        if !(shown.scale.is_finite() && shown.scale > 0.0) {
                            *kept = None;
                        }
                    }
                }
            }
            Err(error) if carry_drone => return Err(error),
            _ => {
                (self.plain.whole.shown, self.plain.near.shown, self.plain.rays) = (None, None, None);
                (self.view_last, self.view_before) = (None, None);
                self.marks.clear();
            }
        }
        if levels == self.levels {
            self.recenters += 1;
        } else {
            self.loops += 1;
        }
        self.corner = match (&self.below, &self.world) {
            (Some(found), Some(was)) if carry_drone => found.corner_in(chart, was, &new),
            _ => None,
        };
        (self.world, self.text, self.levels, self.below) = (Some(Arc::new(new)), text, levels, None);
        Ok(placing)
    }

    /// Where a flight state's world is in another's (flight_between()): the worlds' own placing, exact
    fn placing(&mut self, from: &serde_json::Value, to: &serde_json::Value, _seconds: f64) -> Option<drone::Placing> {
        self.charted(true);
        let map = self.map.clone()?;
        let read =
            |state: &serde_json::Value| World::from_text(state.get("world")?.as_str()?, map.rho, map.k, &map.mesh);
        let ((from_levels, from), (to_levels, to)) = (read(from)?, read(to)?);
        let chart = map.chart();
        map.asked(|| to.place_of(&chart, &from, map.k, to_levels, from_levels)).ok()
    }

    /// Where the mesh's origin is in a flight state's world (flight_between()): what orbit goes round, a globe's center
    fn center_of(&mut self, state: &serde_json::Value) -> Option<V3> {
        self.charted(true);
        let map = self.map.clone()?;
        let (_, world) = World::from_text(state.get("world")?.as_str()?, map.rho, map.k, &map.mesh)?;
        let origin = map.asked(|| world.origin(&map.chart())).ok()?;
        origin.iter().all(|x| x.is_finite()).then_some(origin)
    }

    /// follow(), its errors as text
    fn follow_state(&mut self, text: &str) -> Result<(), String> {
        // (a state's world is placed by the chart: waited for here, by whoever follows with no regard to loading())
        self.charted(true);
        let Some(map) = self.map.clone() else { return Err("no map loaded".into()) };
        let state = drone::read_state(text, "surface", &map.name)?;
        let world = state.get("world").and_then(|w| w.as_str()).ok_or("no world's text")?;
        // Where the last state had the drone, and how big, in the world of this one
        let mut was = self.following.then(|| (self.drone.shown().position, self.drone.shown().scale));
        // (a state is taken whole or not at all: its world read, its drone taken, the world entered then. Entered
        // before the drone was read, a state with a good world and a bad drone left the follower in the pilot's new
        // world with its drone where it was in the old one: the code review of 17 December 2026, every map's alike)
        let entering = if world != self.text {
            let levels: i64 = world.split(' ').next().and_then(|n| n.parse().ok()).ok_or("no world's levels")?;
            let most = if matches!(map.chart(), Chart::Smooth(_)) { MOST_LEVELS_SMOOTH } else { MOST_LEVELS };
            if levels.saturating_sub(self.levels) > most {
                return Err(format!("a world {levels} levels down, more than {most} below this one's {}", self.levels));
            }
            Some(World::from_text(world, map.rho, map.k, &map.mesh).ok_or_else(|| format!("a world {world} unread"))?)
        } else {
            None
        };
        self.drone.follow(state.get("drone").ok_or("no drone")?)?;
        if let Some((levels, new)) = entering {
            let chart = map.chart();
            // (never an Err for a follower: unplaced, it's entered all the same)
            let placing = self.enter_world(&map, &chart, world.to_string(), levels, new, false).ok().flatten();
            was = was
                .zip(placing)
                .map(|((p, size), (offset, scale))| ([0, 1, 2].map(|a| offset[a] + scale * p[a]), scale * size));
        }
        // A jump (the first state followed, one from a standing start, or states lost or late: the drone more than
        // DRONE_HEIGHT of its meters from where the last state had it): the drone's motion over the surface forgotten,
        // which the floor and the frames build ahead by. Measured across the jump, it was a flight of thousands of
        // heights a second, every level was built round a point that far ahead, and those builds, round where the
        // drone would be, stood (a jump from a Penrose sphere's bottom halfway back up drew no frames). Its meters
        // the bigger of the two states' (a dive that shrank it: in the user's torus flight of 11 December, 75 loops
        // a second, each state a tenth of a second on was some 8 levels down, the drone some 250 times smaller and
        // many of its new heights from where it was: every state taken for a jump, the motion forgotten, and the
        // frames followed so built no level ahead of the dive, 4.7 s of 120 behind)
        let shown = self.drone.shown();
        let apart = |p: V3| (0..3).map(|a| (shown.position[a] - p[a]).powi(2)).sum::<f64>().sqrt();
        if !was.is_some_and(|(p, size)| apart(p) <= DRONE_HEIGHT * shown.scale.max(size)) {
            (self.motion.last, self.motion.descent) = (None, 0.0);
        }
        // (the pilot's drone is sized already: the first point below doesn't size this one)
        (self.started, self.following) = (true, true);
        // (selected as the pilot is, the map's config applied as a click applies it, or let go as the pilot's Auto
        // Deselect let go, the scene's default config applied as it was there)
        let (selected, released) = map::selection_of(&state);
        if (selected.is_some(), released) != (self.selected, self.released) {
            match released {
                true => self.release(&map),
                false => {
                    (self.selected, self.released) = (selected.is_some(), false);
                    if let (true, Some(config)) = (self.selected, map.config.as_ref()) {
                        self.live.apply_config(config);
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    /// The name of the code in the library (build.rs) is the one the build scripts work out for the checkout
    #[test]
    fn the_scripts_know_this_code_by_the_same_name() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let said = std::process::Command::new("bash")
            .args(["-c", "source tools/game_copy.sh && code_name"])
            .current_dir(root)
            .output()
            .unwrap();
        let name = String::from_utf8_lossy(&said.stdout).trim().to_string();
        assert_eq!(
            super::BUILT_FROM,
            format!("eternal_tide_code={name};"),
            "{}",
            String::from_utf8_lossy(&said.stderr)
        );
    }
}
