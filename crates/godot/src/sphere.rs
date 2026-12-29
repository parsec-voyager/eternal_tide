//! A sphere map flown in Godot: the node ErSphere draws an endless sphere floor, the add-on's sphere.py with either of
//! its layouts' charts, the cube's or the icosahedron's (sphere_ico.py), and either of its motifs on it, the Sierpinski
//! motifs (sphere_sierpinski.py: the cube's binary carpet, the icosahedron's Sierpinski globe) or the stars, per pixel on
//! the GPU (a shader for each layout and motif on a quad over the whole view: sphere_head.gdshaderinc lists them), and
//! flies the engine's drone over it (drone::Drone: the core's physics and flight features), the same calls for the
//! scripts as the other maps' nodes. The world and the plan of each frame are the engine's (sphere_world and sphere_plan
//! for the cube, sphere_ico for the icosahedron, each plan walking either motif's levels), the add-on's function for
//! function. The map's world's text says which layout (the icosahedron's starts with its name, as the add-on's
//! World.from_text() reads it) and its "motif" which motif ("sierpinski" or "stars", as the add-on's map object's
//! setting; a map that says none is the stars', as the host's maps were before the Sierpinski motifs, though the
//! add-on's own default is Sierpinski's); everything the node does with a world or a plan goes through Globe and Planned,
//! which call the layout's and motif's own, so all fly and draw alike.
//!
//! The world is N = 2^n and an anchor A, a lattice point of the cube's surface (sphere_world::World) or of the
//! icosahedron's faces (sphere_ico::IcoWorld). Map coordinates are the layout's axes in map units from the anchor's point
//! on the sphere, whose radius is rho N, so the numbers near the drone stay small however big the sphere grows; the
//! drone's pose is float64 in them. The world keeps the drone near them as the add-on's flight does (its sphere.loop(),
//! loop_factor() and recenter_move()):
//! - a loop when the drone's height leaves LOW..LOW L^2 units, L the scene's loop factor made a power of 2: a dive (the
//!   unit halves, N and A double: everything in map units L times bigger about the anchor's point) or a climb (the
//!   anchor first onto the L times coarser lattice under the drone, then the unit doubles), none past the globe
//!   (N = 1), from where the drone flies away freely
//! - a recenter once the drone is a few units or heights from the anchor's point: the anchor onto the lattice point
//!   below it, the map's origin with it
//!
//! each moving the drone with the world, exactly, so the picture doesn't jump. The loops' window is the host's own (its
//! height, as the surface maps' and the Mandelbrot floor's), not the add-on's (the drone's scale against the scene's
//! Min and Max Scale): the numbers stay near 1 however the drone flies, auto scale on or off.
//!
//! Right before each frame is drawn, the plan for the camera drawing (sphere_plan::Plan: which levels, their data, the
//! chart's references scaled for the view) is made, kept while the camera stays within PLAN_MOVE of its height of where
//! it was made (the add-on's plan_for()), and its rows go to the shader's uniforms (sphere_head.gdshaderinc lists them).
//!
//! The tile pass (the add-on's, sphere_tile_pass.gdshaderinc) is drawn before the view, into a SubViewport of its own
//! (PassViewport): a texel for each tile of TILE x TILE of the view's pixels, which levels can show anything there, so the
//! main pass walks only those. The levels it leaves out are the ones every pixel of a tile would leave at its first
//! test, so what it saves is those tests: a tenth to a fifth of a deep view's frame at a Quest eye's size on an M1
//! (sphere_tiles_check.gd), less on the icosahedron's, whose tiles keep more levels. Its tiles are worked out
//! for each eye the view has (the screen's camera, a headset's two eyes) in the eye's view as it stands right before
//! the frame is drawn (tile_views()), and the main pass finds a pixel's tile by where the point it sees is in that view:
//! its own tile on a screen; in a headset whose head turned a little since, the one that holds its point, or none
//! (every level walked). On unless the map's "tile_pass" is false or the run's --tile-pass=0.
//!
//! The lower resolution pass (the Mandelbrot floor's): while the share of the view's pixels to draw at is under 1, the
//! floor is drawn at that share in a SubViewport with a world of its own ("low"), by the same shader on a quad of its
//! own, seen by a camera put where the view's is right before the frame is drawn (a headset's: its head, through a lens
//! wide enough for both eyes: low_pass::lens()). The main pass still meets the sphere at every pixel, so its depth and
//! its fog are its own, and takes the color from where that camera saw the same point (sphere_pass.gdshaderinc's
//! lowColor()), so one pass serves both eyes; where the pass's picture has nothing for the point (outside it, next to
//! the sphere's limb) it draws the pixel itself. The pass's pixels are bigger, but it draws the view's levels and fades
//! their thin lines as the view's pixels would (er_low_fine: sphere_head.gdshaderinc), so its picture scaled up has the
//! view's levels and light, only softer. The tile pass is off meanwhile: its tiles would have to be worked out for the
//! pass's view and drawn before the pass, a chain of two SubViewports whose order Godot doesn't promise, for a saving
//! the headset didn't show at full resolution, and less with the pass's bigger pixels (a tile of them spans more of the
//! floor, so fewer levels are clear of it). The share: the map's "resolution", else 1 on a screen and
//! HEADSET_RESOLUTION in a headset (the OpenXR interface initialized, as the Mandelbrot floor tells them apart),
//! lowered while frames miss the display's refresh (low_pass::AutoResolution) if the map's "auto_resolution" says so,
//! else in a headset only, so a screen draws every pixel unless asked; the run's --resolution=<share> holds it at that
//! share, a test's set_resolution() too.
//!
//! The 3D frames of either layout, if the map has them (its "frames", as a surface map's export writes them:
//! tools/sphere_map.py carries them over): frames.rs's machinery on its sphere lattice, which tells the layout by the
//! world's text, the level objects and giant levels under a node of the map's axes (Blender's, as a surface map's node
//! is), ticked once the world is kept (process()) about the drone's camera, and that node moved in the same frame's
//! processing by how far the camera has moved since (follow_frames()), so the frames stand where the floor's shader
//! draws the floor's lattice.
//!
//! A planet under the motif (the add-on's planet.py), if the map names a tile pyramid's folder ("planet": a path, "~/"
//! for the home folder's, else from the map file's folder): the planet's image drawn as the sphere's surface where it
//! has detail (sphere_planet.gdshaderinc's planetColor(), from floorColor() in every pass that paints), the motif's
//! levels starting where its finest texels are "planet_handoff" (2) of a cell across (the engine's plans'
//! with_planet()), so from far away the planet is all there is and diving gives way to the motif level by level. Its
//! tiles: planet.rs's, the view's found by the engine's planet::view_tiles() for each eye the tile pass works out
//! (tile_views()), at the level whose texels are a pixel, "planet_level_bias" (0.5) levels coarser, as the add-on's
//! settings; read and decoded on workers, put in the atlas within a small budget a frame. Its credit is the node's
//! attribution().
//!
//! Left out, in the add-on: 3D tiles. The fog is the pass's own, as every material's (fog.gdshaderinc), the add-on's
//! fog rows unset.
//!
//! The sphere is selected as a surface map's floor is (map::Selection): a click whose ray meets the sphere within the
//! clip end selects it, one at the sky lets go of it, and so does letting go of the click with Auto Deselect; let go,
//! nothing is measured (no auto scale, tidal lock, gravity toward it or horizon level with it) and the drone flies free
//! at its size, through the sphere too, as through a surface map's floor. From inside it the floor is drawn as from
//! over it (sphere_main.gdshaderinc's rayHit()), and selected again there, it holds the drone on the side it's on
//! (Around's floor). The world's loops and recenters go on either way, on both sides: they're by the drone's height,
//! not its scale, and relabel the world without moving the drone, so a drone let go that flies down to the sphere, or
//! is shrunk there by the scale control, still keeps its numbers near 1.
//!
//! A follower (the spectator view: flight_state(), follow()) is in its pilot's world, the world's exact text, with the
//! drone at the pilot's pose and the sphere selected as the pilot's is; it neither loops nor recenters on its own, and
//! draws the floor and builds the frames round that drone at this host's own resolution and Piece Size.

use crate::drone::GodotDrone;
use crate::drone::{self, DRONE_HEIGHT, Drone, godot_axes, map_axes, overrides};
use crate::frames::{self, Frames, FramesMap, Lattice, SphereKept};
use crate::low_pass::{self, AutoResolution};
use crate::map::{Live, Selection, Sky, configs, field, floats};
use crate::planet::{self, Planet};
use crate::util::Uniforms;
use eternal_return_core::features::{Surroundings, Target};
use eternal_return_engine::chart::V3;
use eternal_return_engine::motion::Motion;
use eternal_return_engine::numbers::ldexp;
use eternal_return_engine::planet::{GRID, Handoff, Key, fitting, planet_rows, view_tiles};
use eternal_return_engine::settle::Tunables;
use eternal_return_engine::sphere_ico::{self as ico, IcoPlan, IcoStars, IcoWorld};
use eternal_return_engine::sphere_plan::{CubeStars, Frame, MAX_LEVELS, Plan, clamp32, level_buffer, sphere_rows};
use eternal_return_engine::sphere_sierpinski::{self as sierpinski, Carpet, Gasket, LEVEL_ROWS};
use eternal_return_engine::sphere_world::{self as sphere, World};
use godot::classes::camera_3d::KeepAspect;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::sub_viewport::UpdateMode;
use godot::classes::{
    Camera3D, ColorRect, Environment, INode3D, Mesh, MeshInstance3D, Node3D, QuadMesh, RenderingServer, ResourceLoader,
    Shader, ShaderMaterial, SubViewport, Viewport, XrInterface, XrServer,
};
use godot::prelude::*;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

mod globe;
pub(crate) mod passes;
use globe::*;
use passes::*;

/// The floor's shaders, one for each layout and motif (the cube's stars and carpet, the icosahedron's stars and
/// gasket: the add-on's sphere shader for each, its layout's chart and its motif's includes, as sphere_head.gdshaderinc
/// says)
const CUBE_SHADER: &str = "res://sphere.gdshader";
const CARPET_SHADER: &str = "res://sphere_carpet.gdshader";
const ICO_SHADER: &str = "res://sphere_ico.gdshader";
const GASKET_SHADER: &str = "res://sphere_gasket.gdshader";
/// Each one's tile pass (sphere_tile_pass.gdshaderinc says how it's drawn)
const CUBE_TILES: &str = "res://sphere_tiles.gdshader";
const CARPET_TILES: &str = "res://sphere_carpet_tiles.gdshader";
const ICO_TILES: &str = "res://sphere_ico_tiles.gdshader";
const GASKET_TILES: &str = "res://sphere_gasket_tiles.gdshader";
/// The stars' name among a map's motifs (the Sierpinski motifs' is sphere_sierpinski::MOTIF)
const STARS: &str = "stars";

/// A sphere map's motif (the add-on's map object's "motif" setting): the layout's Sierpinski motif (the cube's binary
/// carpet, the icosahedron's Sierpinski globe) or its stars
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motif {
    Sierpinski,
    Stars,
}

impl Motif {
    /// The motif a map's "motif" names: the stars where it names none (the host's maps from before the Sierpinski
    /// motifs), the add-on's default (Sierpinski's) where it names one there's none of, with a warning
    fn of_map(name: Option<&str>) -> Motif {
        match name {
            None | Some(STARS) => Motif::Stars,
            Some(sierpinski::MOTIF) => Motif::Sierpinski,
            Some(other) => {
                godot_warn!(
                    "ErSphere: no motif {other:?} (\"{}\" or \"{STARS}\"): the Sierpinski motif",
                    sierpinski::MOTIF
                );
                Motif::Sierpinski
            }
        }
    }

    fn name(self) -> &'static str {
        match self {
            Motif::Sierpinski => sierpinski::MOTIF,
            Motif::Stars => STARS,
        }
    }
}
/// The tile pass's tiles, TILE x TILE of the main pass's pixels (sphere_head.gdshaderinc's TILE); its rows for each
/// view (er_tile_rows), at most TILE_VIEWS views (a headset's eyes); and uTiles's row in the sphere's rows
const TILE: f32 = 8.0;
const TILE_ROWS: usize = 6;
const TILE_VIEWS: usize = 2;
const TILES_ROW: usize = 22;
/// uPlanet's row in the sphere's rows (uPlanetGrid's the next), and the planet's settings without the map's (the
/// add-on's DEFAULTS' planet_handoff and planet_level_bias)
const PLANET_ROW: usize = 24;
const PLANET_HANDOFF: f64 = 2.0;
const PLANET_LEVEL_BIAS: f64 = 0.5;
/// The lower resolution pass's share of the view's pixels in a headset without the map's (the Mandelbrot floor's, at
/// which a Quest 3 holds its 72 fps there); a screen's is 1, every pixel
const HEADSET_RESOLUTION: f64 = 0.5;
/// The drone's height is kept between LOW and LOW L^2 units (L the loop's factor) by loops
const LOW: f64 = 1.0;
/// The loop's factor without the scene's, and the most loops a frame: a dive that left the drone far under LOW (a jump)
/// loops again until it's over it
const DEFAULT_LOOP_FACTOR: f64 = 8.0;
const MOST_LOOPS: usize = 64;
const MOST_LOOP_POWER: usize = 30;
/// A recenter once the drone is further from the anchor's point than so many units, or heights (the add-on's
/// RECENTER_UNITS and RECENTER_HEIGHTS): every move makes the frame's plan again
const RECENTER_UNITS: f64 = 4.0;
const RECENTER_HEIGHTS: f64 = 2.0;
/// A frame's plan is kept while the camera stays within this share of its height of where it was made, at the same
/// height to this share (the add-on's PLAN_MOVE): the shader gets the camera's place every frame, the plan only says
/// which levels to draw and how to scale them
const PLAN_MOVE: f64 = 0.05;
/// The sun without the scene's (the add-on's, map axes)
const DEFAULT_SUN: V3 = [0.35, -0.45, 0.82];

/// A frame's plan and its level rows (the shader's whole array, zero-padded), and what it was made for: the world (its
/// text), the pixel's angle and the clip end in eighths of an octave, and whether over the planet; and the camera's
/// place and height
struct Drawn {
    key: (Arc<str>, i64, i64, bool),
    at: V3,
    height: f64,
    plan: Planned,
    levels: PackedVector4Array,
}

impl Drawn {
    /// Whether it still does for the camera at a place and height (PLAN_MOVE). Measured from where it was made, not in
    /// steps of a grid: in steps of the height as it changes, a place many of them from the anchor's point was another
    /// step's with every half a percent of the height.
    fn near(&self, at: V3, height: f64) -> bool {
        (0..3).all(|i| (at[i] - self.at[i]).abs() <= PLAN_MOVE * self.height)
            && (height / self.height).log2().abs() <= PLAN_MOVE
    }
}

/// The sphere's 3D frames, of either layout (frames.rs's sphere lattice): their settings, the level objects and giant
/// levels (under root, a node of the map's axes), what the frame's thread keeps of the worlds, the drone's motion over
/// the sphere (which the builds are scheduled by), the map's builds' tunables, and the world (its text) and camera (map
/// units) the last tick placed them about; and where root was last put (its place and scale), None while it's hidden
struct SphereFrames {
    map: Arc<FramesMap>,
    frames: Frames,
    kept: SphereKept,
    motion: Motion,
    tunables: Tunables,
    root: Gd<Node3D>,
    placed: Option<(Arc<str>, V3)>,
    stands: Option<(Vector3, f32)>,
}

/// A quad over the whole view drawn with material (the floor's shader puts its corners on the view's), never culled
fn view_quad(mesh: &Gd<Mesh>, material: &Gd<ShaderMaterial>) -> Gd<MeshInstance3D> {
    let mut quad = MeshInstance3D::new_alloc();
    quad.set_mesh(mesh);
    quad.set_material_override(material);
    quad.set_custom_aabb(Aabb::new(Vector3::splat(-1.0e9), Vector3::splat(2.0e9)));
    quad.set_extra_cull_margin(16384.0);
    quad.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    quad
}

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct ErSphere {
    /// The map's file (its .sphere.json)
    #[export]
    map_path: GString,
    name: String,
    world: Option<Globe>,
    /// The world's text (Globe::text()), kept as the world changes (its loops, its recenters, a follower's pilot's):
    /// flight_state()'s world, what follow() tells the pilot's world from, and each frame's (its digits are written out
    /// again only when the world is another)
    text: Arc<str>,
    /// Whether the map follows a pilot's flight (follow(): the spectator view): its worlds and the drone's pose are the
    /// pilot's, nothing flies the drone here, and the world neither loops nor recenters on its own
    following: bool,
    /// The motif drawn (the map's "motif")
    motif: Motif,
    /// The scene's sky (None: the host's own) and the sun's direction (map axes, unit) the globe is shaded by
    sky: Option<Sky>,
    sun: V3,
    quad: Option<Gd<MeshInstance3D>>,
    material: Option<Uniforms>,
    drawn: Option<Drawn>,
    /// The tile pass, and whether it's on (the map's "tile_pass", the run's --tile-pass=0 or 1, a test's
    /// set_tile_pass())
    tiles: Option<PassViewport>,
    tile_pass: bool,
    /// The world text a plan last couldn't be made for (said once)
    failed: Option<Arc<str>>,
    /// The share of the view's pixels, across and down, the floor is worked out at and scaled up from (the map's
    /// "resolution"; None: 1 on a screen, HEADSET_RESOLUTION in a headset), and whether it's lowered while frames miss
    /// the display's refresh (the map's "auto_resolution"; None: in a headset, not on a screen)
    resolution: Option<f64>,
    auto_resolution: Option<bool>,
    auto: AutoResolution,
    /// The share the last frame was drawn at
    drawn_resolution: f64,
    /// The lower resolution pass (its viewport, a world of its own with the floor's shader on a quad, and the camera
    /// there kept where the view's is) and whether the main pass reads its picture this frame
    low: Option<PassViewport>,
    low_camera: Option<Gd<Camera3D>>,
    low_read: bool,
    /// A test's: the pass taken through a lens of these tangents (across, up) from a camera this far off the view's
    /// (camera heights over the sphere, the camera's axes), as a headset's pass is off its eyes
    low_lens: Option<(f64, f64, Vector3)>,
    /// A test's: the drone held where it is, so the same view is drawn every frame
    frozen: bool,
    /// The 3D frames (None: a map without them)
    frames: Option<SphereFrames>,
    /// What the host tells its frames (lib.rs's, frames::HostSettings)
    frames_host: frames::HostSettings,
    /// The planet under the motif (None: a map without one, or one that couldn't be read), whether it's shown (a test's
    /// set_planet()), its handoff and level bias (the map's "planet_handoff" and "planet_level_bias"), and the frame's
    /// plan's say: whether it's under the levels drawn, and the first level walked
    planet: Option<Planet>,
    planet_shown: bool,
    planet_handoff: f64,
    planet_bias: f64,
    planet_under: (bool, i64),
    /// The view the planet was last drawn for: the world's text, the camera (map units) and the first eye's rays (map
    /// axes, by columns)
    planet_drawn: Option<(Arc<str>, V3, [[f64; 3]; 3])>,
    /// Whether the sphere is selected, and the configs a click and letting go of it apply
    selected: Selection,
    /// The side of the sphere the drone was on when it was selected, inside it (true) or over it, which it's held on
    /// while it's selected; None while it's let go
    inside: Option<bool>,
    live: Live,
    host_clip_start: Option<f64>,
    drone: Drone,
    zoom_log10: f64,
    dives: u64,
    climbs: u64,
    recenters: u64,
    plans: u64,
    plan_ms: f64,
    spent: f64,
    ticks: u64,
    base: Base<Node3D>,
}

/// What the drone flies over, for the core's features: the sphere, and the side of it the drone is held on while it's
/// selected (ErSphere's inside)
struct Around<'a> {
    world: &'a Globe,
    /// How near the sphere the drone is too big for its place (Drone::close(): drone meters), and its size
    close: f64,
    size: f64,
    inside: Option<bool>,
}

impl Surroundings for Around<'_> {
    /// The sphere from p, while it's selected (let go, nothing): its point straight below, which auto scale measures
    /// to (surface_only), and its center, which zoom and orbit scale and turn about, as the add-on's surface_vector()
    /// and center_vector() (the point below past float32's range)
    fn measure(&mut self, p: V3) -> Option<Target> {
        self.inside?;
        let below = point_below(self.world, p)?;
        Some(Target {
            origin: center(self.world).unwrap_or(below),
            nearest: Some(below),
            surface_only: true,
            rotation: [1.0, 0.0, 0.0, 0.0],
            selection: 1,
        })
    }

    /// A step into the sphere: the height of its start, and as far past the sphere as the rest of it is to what's before.
    /// (By the heights of both its ends, as the add-on's crossing() has it, a step right through a small globe and out on
    /// its other side went unseen.)
    fn crossing(&mut self, a: V3, b: V3) -> Option<(f64, f64)> {
        let met = self.world.ray_hit(a, [0, 1, 2].map(|i| b[i] - a[i]));
        let height = self.world.height(a);
        (met <= 1.0).then_some((height, height * (1.0 - met) / met))
    }

    fn close(&self) -> Option<f64> {
        self.inside.map(|_| self.close)
    }

    /// The drone put back on its side of the sphere while it's selected (zoomed through it; let go, the drone flies
    /// through it, as through a surface map's floor), to where it's not too big: kept off a point straight past the
    /// sphere, as far past it as twice its height and that, by that much more (the sphere flat there, at the drone's
    /// size). (Until 26 December 2026 the side was always over it: a drone inside was thrown out as the sphere was
    /// selected again.)
    fn floor(&mut self, p: V3) -> Option<(V3, f64)> {
        let side = if self.inside? { -1.0 } else { 1.0 };
        let (h, d) = (side * self.world.height(p), self.world.down(p).map(|x| side * x));
        if h > 0.0 {
            return None;
        }
        let mut keep = self.close * self.size;
        if side < 0.0 {
            // (as far in as halfway to the center at the most: further, it would be out on the other side)
            keep = keep.min(0.5 / self.world.kappa());
        }
        let past = 2.0 * h.abs() + keep;
        let point = [0, 1, 2].map(|i| p[i] + (h + past) * d[i]);
        point.iter().all(|x| x.is_finite()).then_some((point, past + keep))
    }
}

#[godot_api]
impl INode3D for ErSphere {
    fn init(base: Base<Node3D>) -> Self {
        ErSphere {
            map_path: GString::new(),
            name: String::new(),
            world: None,
            text: Arc::from(""),
            following: false,
            motif: Motif::Stars,
            sky: None,
            sun: DEFAULT_SUN,
            quad: None,
            material: None,
            drawn: None,
            tiles: None,
            tile_pass: true,
            failed: None,
            resolution: None,
            auto_resolution: None,
            auto: AutoResolution::new(),
            drawn_resolution: 1.0,
            low: None,
            low_camera: None,
            low_read: false,
            low_lens: None,
            frozen: false,
            frames: None,
            frames_host: frames::HostSettings::default(),
            planet: None,
            planet_shown: true,
            planet_handoff: PLANET_HANDOFF,
            planet_bias: PLANET_LEVEL_BIAS,
            planet_under: (false, 0),
            planet_drawn: None,
            selected: Selection::new(&Value::Null),
            inside: None,
            live: Live::none(),
            host_clip_start: None,
            drone: Drone::default(),
            zoom_log10: 0.0,
            dives: 0,
            climbs: 0,
            recenters: 0,
            plans: 0,
            plan_ms: 0.0,
            spent: 0.0,
            ticks: 0,
            base,
        }
    }

    fn ready(&mut self) {
        if let Err(error) = self.load() {
            drone::refused(&mut self.base_mut(), "ErSphere", &error);
        }
    }

    fn process(&mut self, _delta: f64) {
        let began = Instant::now();
        self.keep_world();
        if let Some(world) = self.world.as_ref() {
            // (how far from the surface, over it or inside)
            let height = world.height(self.drone.shown().position).abs();
            self.drone.fit_camera(self.selected.on.then_some(height));
            let h = height.max(f64::MIN_POSITIVE);
            self.zoom_log10 = world.n() as f64 * std::f64::consts::LOG10_2 + (world.rho() / h).log10();
        }
        self.tick_frames();
        // The frames' node placed here, in the frame's processing, not at frame_pre_draw: a node moved there reaches
        // the renderer a frame late, so the frames stood a frame's flight behind the floor (the shader's, told at
        // once), and a frame in the world before at every loop and recenter
        self.follow_frames();
        self.spent += began.elapsed().as_secs_f64();
        self.ticks += 1;
        crate::mesh_data::frame_end();
    }
}

impl crate::drone::Reloaded for ErSphere {
    fn is_loaded(&self) -> bool {
        self.world.is_some()
    }

    fn map_name(&self) -> &str {
        &self.name
    }

    /// (the resolution this machine keeps up with as it was found, as the Mandelbrot floor's)
    fn carried(&mut self, from: &Self, state: Value) -> Result<Value, String> {
        self.auto = from.auto.clone();
        Ok(state)
    }
}

impl ErSphere {
    fn load(&mut self) -> Result<(), String> {
        let path = self.map_path.to_string();
        let text = String::from_utf8(crate::read_file(&path)?).map_err(|e| format!("{path}: {e}"))?;
        let data: Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        self.name = data.get("name").and_then(|x| x.as_str()).unwrap_or("sphere").to_string();
        let rho =
            field(&data, "rho")?.as_f64().filter(|r| *r > 0.0 && r.is_finite()).ok_or("rho: the map units a unit")?;
        let state = field(&data, "world")?.as_str().ok_or("the world: not a world's text")?;
        let world = Globe::from_text(state, rho)
            .ok_or_else(|| format!("the world {state:?} is neither a cube sphere's nor an icosahedron's"))?;
        let camera: V3 = floats(&data, "camera")?.try_into().map_err(|_| "the camera: not three numbers")?;
        let over = world.height(camera);
        if !(over > 0.0 && over.is_finite()) {
            return Err("the camera isn't over the sphere".into());
        }
        let motif = Motif::of_map(data.get("motif").and_then(|x| x.as_str()));
        self.sky = data.get("sky").and_then(crate::map::sky);
        let sun = self.sky.as_ref().and_then(|s| s.sun.as_ref()).map_or(DEFAULT_SUN, |s| s.direction);
        let length = (sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2]).sqrt();
        self.sun = if length > 0.0 { sun.map(|x| x / length) } else { [0.0, 0.0, 1.0] };
        // The lower resolution pass's share and auto resolution: the map's, else the device's (draw())
        self.resolution = data.get("resolution").and_then(|x| x.as_f64()).filter(|x| *x > 0.0);
        self.auto_resolution = data.get("auto_resolution").and_then(|x| x.as_bool());
        // The tile pass: the map's say, then a test's --tile-pass=0 (or 1)
        self.tile_pass = data.get("tile_pass").and_then(|x| x.as_bool()).unwrap_or(true);
        for argument in crate::user_args() {
            if let Some(on) = argument.strip_prefix("--tile-pass=") {
                self.tile_pass = on != "0";
            }
            // A test's --resolution=<share>: held at that share (not adjusted)
            if let Some(share) = argument.strip_prefix("--resolution=").and_then(|x| x.parse::<f64>().ok()) {
                (self.resolution, self.auto_resolution) = (Some(share), Some(false));
            }
        }
        // (selected, as its flight was exported)
        self.selected = Selection::new(&data);
        let scene = data.get("scene").filter(|s| s.is_object()).cloned();
        // (the sphere's loops are its world's: the scene's loop stays off)
        self.live =
            Live::new(scene, data.get("rig").cloned().unwrap_or(Value::Null), configs(data.get("configs")), true);
        if let Err(problem) = &self.live.flight {
            godot_warn!("ErSphere: no drone to fly ({problem}): free flight only");
        }
        // The drone sized for its height: DRONE_HEIGHT of its meters over the sphere (auto scale keeps it there)
        self.drone = Drone::new(self.live.flight.as_ref().ok(), camera, over / DRONE_HEIGHT);
        self.drone.set_host_clip_start(self.host_clip_start);
        let shader_path = world.shader(motif);
        let shader = ResourceLoader::singleton()
            .load(shader_path)
            .and_then(|resource| resource.try_cast::<Shader>().ok())
            .ok_or_else(|| format!("no shader at {shader_path}"))?;
        let mut material = ShaderMaterial::new_gd();
        material.set_shader(&shader);
        // The quad over the whole view (the shader puts its corners on the view's)
        let mut mesh = QuadMesh::new_gd();
        mesh.set_size(Vector2::new(2.0, 2.0));
        let mut quad = view_quad(&mesh.clone().upcast(), &material);
        quad.set_visible(false);
        quad.set_name("sphere");
        self.base_mut().add_child(&quad);
        // The lower resolution pass: the floor alone in a world of its own, on a clear background (where its rays miss
        // the sphere, its alpha 0), linear light (HDR 2D, the environment's linear tone map), seen by a camera kept
        // where the view's is (draw()), drawn only while the pass is on
        let mut low_material = ShaderMaterial::new_gd();
        low_material.set_shader(&shader);
        low_material.set_shader_parameter("er_low_mode", &2.to_variant());
        let mut low = SubViewport::new_alloc();
        low.set_name("low");
        low.set_use_own_world_3d(true);
        low.set_use_hdr_2d(true);
        low.set_transparent_background(true);
        low.set_size(Vector2i::new(1, 1));
        low.set_update_mode(UpdateMode::DISABLED);
        let mut eye = Camera3D::new_alloc();
        eye.set_environment(&Environment::new_gd());
        low.add_child(&eye);
        low.add_child(&view_quad(&mesh.upcast(), &low_material));
        self.base_mut().add_child(&low);
        eye.set_current(true);
        if let Some(picture) = low.get_texture() {
            material.set_shader_parameter("er_low", &picture.to_variant());
        }
        self.low = Some(PassViewport { viewport: low, material: Uniforms::new(low_material), drawn: None });
        self.low_camera = Some(eye);
        // The tile pass: a canvas item far bigger than its picture can be, so it covers all of it at any size from
        // the frame the picture is resized on (a Control's own resize would only be drawn a frame later)
        let tile_path = world.tile_shader(motif);
        let tile_shader = ResourceLoader::singleton()
            .load(tile_path)
            .and_then(|resource| resource.try_cast::<Shader>().ok())
            .ok_or_else(|| format!("no shader at {tile_path}"))?;
        let mut tile_material = ShaderMaterial::new_gd();
        tile_material.set_shader(&tile_shader);
        let mut viewport = SubViewport::new_alloc();
        viewport.set_name("tiles");
        viewport.set_disable_3d(true);
        viewport.set_use_hdr_2d(true);
        viewport.set_transparent_background(true);
        viewport.set_size(Vector2i::new(1, 1));
        viewport.set_update_mode(UpdateMode::DISABLED);
        let mut cover = ColorRect::new_alloc();
        cover.set_material(&tile_material);
        cover.set_size(Vector2::splat(65536.0));
        viewport.add_child(&cover);
        self.base_mut().add_child(&viewport);
        if let Some(picture) = viewport.get_texture() {
            material.set_shader_parameter("tileMask", &picture.to_variant());
        }
        self.tiles = Some(PassViewport { viewport, material: Uniforms::new(tile_material), drawn: None });
        // The planet, if the map names one (a map whose planet can't be read is flown without it, as the add-on's)
        self.planet_handoff = data
            .get("planet_handoff")
            .and_then(Value::as_f64)
            .filter(|x| *x > 0.0 && x.is_finite())
            .unwrap_or(PLANET_HANDOFF);
        self.planet_bias = data
            .get("planet_level_bias")
            .and_then(Value::as_f64)
            .filter(|x| x.is_finite())
            .unwrap_or(PLANET_LEVEL_BIAS);
        if let Some(named) = data.get("planet").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            let folder = planet_folder(named, &path);
            let began = Instant::now();
            match Planet::open(&folder) {
                Ok(planet) => {
                    // (the main pass's and the lower resolution pass's: the tile pass paints nothing)
                    let low = self.low.as_ref().map(|low| low.material.material.clone());
                    for mut pass in std::iter::once(material.clone()).chain(low) {
                        pass.set_shader_parameter("planetAtlas", &planet.atlas.to_variant());
                        pass.set_shader_parameter("planetPages", &planet.pages.to_variant());
                    }
                    godot_print!(
                        "ErSphere: the planet {} ({}: {} levels of {}-texel tiles, level 0 in {:.0} ms)",
                        planet.pyramid.name,
                        folder.display(),
                        planet.pyramid.grid.levels,
                        planet.pyramid.grid.tile,
                        1000.0 * began.elapsed().as_secs_f64()
                    );
                    self.planet = Some(planet);
                }
                Err(error) => godot_warn!("ErSphere: no planet from {} ({error}): the motif alone", folder.display()),
            }
        }
        // The 3D frames, if the map has them
        if let Some(mut frames_map) = frames::load(&data)? {
            // (level 0, the cube's corners alone or the icosahedron's 12, isn't a lattice the chart's domain allows: the
            // coarsest is 1)
            frames_map.first = frames_map.first.max(1);
            // (a giant level's beams bent as the instanced levels' are: map.rs's)
            frames_map.giant.shape.bend = Some(eternal_return_engine::pieces::Bend::Curve);
            frames_map.lines = crate::edges::own();
            let tunables = crate::map::tunables(field(&data, "constants")?)?;
            let mut root = Node3D::new_alloc();
            root.set_name("frames");
            // (the map's axes are Blender's, z up: turned to Godot's, y up)
            root.set_rotation_degrees(Vector3::new(-90.0, 0.0, 0.0));
            self.base_mut().add_child(&root);
            let made = Frames::new(&frames_map, &mut root, "ErSphere");
            self.frames = Some(SphereFrames {
                map: Arc::new(frames_map),
                frames: made,
                kept: SphereKept::default(),
                motion: Motion::default(),
                tunables,
                root,
                placed: None,
                stands: None,
            });
        }
        // The view's uniforms set once every node has moved the view's camera (a headset's head too), right before
        // the frame is drawn
        let draw = self.base().callable("sync_view");
        RenderingServer::singleton().connect("frame_pre_draw", &draw);
        godot_print!(
            "ErSphere: {} ({}, {}, world {state}, rho {rho}, drone {over:.3} map units over the sphere, tile pass {}, {})",
            self.name,
            world.layout(),
            motif.name(),
            if self.tile_pass { "on" } else { "off" },
            if self.frames.is_some() { "frames" } else { "no frames" }
        );
        self.text = world.text().into();
        (self.world, self.motif, self.quad) = (Some(world), motif, Some(quad));
        self.material = Some(Uniforms::new(material));
        Ok(())
    }

    /// The loop's factor as a power of 2 (the add-on's loop_factor(): the nearest one to the scene's loop factor), at
    /// least 2
    fn loop_power(&self) -> usize {
        let factor = self.live.flight.as_ref().map_or(DEFAULT_LOOP_FACTOR, |f| f.features.loop_factor);
        let power = factor.log2().round();
        if power >= 1.0 { (power as usize).min(MOST_LOOP_POWER) } else { 1 }
    }

    /// The world kept about the drone (the add-on's loop() and recenter_move()): a dive under LOW units from the sphere,
    /// over it or inside, a climb over LOW L^2 (no higher than the globe), then a recenter if the drone has left the
    /// anchor's point; each time the drone moved and scaled with the world, so the view is the same. A follower's world
    /// is its pilot's alone: it neither loops nor recenters on its own.
    fn keep_world(&mut self) {
        if self.following {
            return;
        }
        let power = self.loop_power();
        let high = LOW * ldexp(1.0, 2 * power as i64);
        for _ in 0..MOST_LOOPS {
            let Some(world) = self.world.as_ref() else { return };
            let units = world.height(self.drone.pose.position).abs() / world.rho();
            let looped =
                if units > 0.0 && units < LOW { self.dive_loop(power) } else { units > high && self.climb_loop(power) };
            if !looped {
                break;
            }
        }
        let Some(world) = self.world.as_ref() else { return };
        let h = world.height(self.drone.pose.position);
        self.recenter(RECENTER_UNITS.max(h.abs() / world.rho() * RECENTER_HEIGHTS));
    }

    /// A dive loop by 2^power about the map's origin, the anchor's point: everything in map units that many times
    /// bigger, the drone with it. Whether the world could.
    fn dive_loop(&mut self, power: usize) -> bool {
        let Some(world) = self.world.as_mut() else { return false };
        let n = world.n();
        world.dive(power);
        if world.n() == n {
            return false;
        }
        self.text = world.text().into();
        self.drone.rescale(ldexp(1.0, power as i64), [0.0; 3]);
        self.dives += 1;
        true
    }

    /// A climb loop, as far as the globe: the anchor onto the coarser lattice under the drone first (the map's origin
    /// moves by offset, at the old scale), then everything in map units 2^k times smaller, the drone with it. Whether
    /// the world could.
    fn climb_loop(&mut self, power: usize) -> bool {
        let Some(world) = self.world.as_mut() else { return false };
        if world.n() <= 0 || !world.can_climb(power.min(world.n() as usize)) {
            return false;
        }
        let k = power.min(world.n() as usize);
        let Some(offset) = world.climb(k, self.drone.pose.position) else { return false };
        self.text = world.text().into();
        let s = ldexp(1.0, -(k as i64));
        self.drone.rescale(s, offset.map(|o| -s * o));
        self.climbs += 1;
        true
    }

    /// The anchor onto the lattice point below the drone if it's more than reach units from it, the map's origin and
    /// the drone with it. Whether it moved.
    fn recenter(&mut self, reach: f64) -> bool {
        let Some(world) = self.world.as_mut() else { return false };
        let Some(offset) = world.recenter(self.drone.pose.position, reach) else { return false };
        self.text = world.text().into();
        self.drone.rescale(1.0, offset.map(|o| -o));
        self.recenters += 1;
        true
    }

    /// The frames ticked about the drone's camera (frames.rs's sphere lattice), once the world is kept: their node at
    /// the camera, which follow_frames() moves by how far the camera goes before the frame is drawn
    fn tick_frames(&mut self) {
        let (Some(world), Some(frames)) = (self.world.as_ref(), self.frames.as_mut()) else { return };
        let camera = self.drone.shown().position;
        let Some(below) = point_below(world, camera) else { return };
        let here = frames::Here {
            on: Lattice::Sphere(frames::Sphere { frames: &frames.map, rho: world.rho(), kept: &frames.kept, below }),
            text: &self.text,
            levels: world.n(),
            camera,
            forward: self.drone.view(),
            // (the nearest the view draws anything, the clip start if lens clip has pushed it further than the
            // drone's height: the frames' detail goes by it)
            h: world.height(camera).abs().max(1e-300).max(self.drone.shown_clip().0),
            clip_end: self.drone.features.clip_end,
            piece_cells: self.frames_host.piece_cells(),
            reach_most: self.frames_host.reach_most,
            reach: false,
            most: self.frames_host.pieces_most,
            ahead_most: 0.0,
            lod: self.frames_host.lod,
            whole: 1,
        };
        frames.frames.tick(&frames.map, &here, &mut frames.motion, &frames.tunables);
        frames.placed = Some((self.text.clone(), camera));
    }

    /// The frames' node where the camera the last tick placed them about is now (the fly script may move the drone after
    /// the node's tick, and a test may loop the world): from the camera now, in the world now, so the frames stand where
    /// the floor's shader draws the floor this frame
    fn follow_frames(&mut self) {
        let (Some(world), Some(frames)) = (self.world.as_ref(), self.frames.as_mut()) else { return };
        let Some((text, camera)) = frames.placed.as_ref() else { return };
        let now = &self.text;
        let moved = if text == now { Some(([0.0; 3], 1.0)) } else { frames.kept.transform(now, world.rho(), text) };
        let shown = self.drone.shown().position;
        let stands = moved.map(|(offset, scale)| {
            let at = [0, 1, 2].map(|i| offset[i] + scale * camera[i] - shown[i]);
            (godot_axes(at), scale as f32)
        });
        // (nearly always where it was, no way from the camera: a node moved, even to where it is, has every piece under
        // it placed again)
        if stands == frames.stands && frames.root.is_visible() == stands.is_some() {
            return;
        }
        if let Some((at, scale)) = stands {
            frames.root.set_position(at);
            frames.root.set_scale(Vector3::splat(scale));
        }
        frames.root.set_visible(stands.is_some());
        frames.stands = stands;
    }

    /// The view drawn: the plan for the camera drawing (the view's middle, between a headset's eyes) and the shader's
    /// uniforms for it, and the tile pass's for its views or the lower resolution pass's for its camera
    fn draw(&mut self) {
        let Some(viewport) = self.base().get_viewport() else { return };
        let Some(camera) = viewport.get_camera_3d() else { return };
        let eye_size = headset_size();
        let Some(lens) = low_pass::lens(&viewport, &camera, eye_size) else { return };
        // The radians a pixel spans in the middle of the view (a headset's eye's, its pixels counted as the Earth's
        // view() counts them)
        let pixel_angle = 1.0 / lens.pixels;
        let size = main_size(&viewport);
        // The share of the view's pixels the floor is drawn at (the map's, else the device's), and the lower resolution
        // pass's picture at it, through the view's lens (or a test's)
        let top = self.resolution.unwrap_or(if eye_size.is_some() { HEADSET_RESOLUTION } else { 1.0 });
        let auto = self.auto_resolution.unwrap_or(eye_size.is_some());
        self.auto.headset(eye_size.map(|_| headset_refresh()));
        let resolution = self.auto.current(top, auto);
        self.auto.drawn(top, auto);
        self.drawn_resolution = resolution;
        let low_view = (resolution < 1.0).then(|| {
            let (across, up) = self.low_lens.map_or((lens.across, lens.up), |(across, up, _)| (across, up));
            let pixels = |tangent: f64| ((2.0 * tangent * lens.pixels * resolution).round() as i32).clamp(1, 8192);
            LowView { size: Vector2i::new(pixels(across), pixels(up)), up }
        });
        // The map's units and axes from the world's: the node is drawn about the drone's camera, at the headset's scale
        let to_map = self.base().get_global_transform().affine_inverse();
        // (world directions to map directions by rows, map_axes() of to_map's: for the tile pass's views, which are
        // left out under the lower resolution pass, and the planet's tiles, which are found for the same eyes)
        let b = basis_rows(&to_map.basis);
        let tile_pass = self.tile_pass && low_view.is_none();
        let planet_on = self.planet_shown && self.planet.is_some();
        let eyes =
            if tile_pass || planet_on { tile_views(&camera, &[b[0], b[2].map(|x| -x), b[1]], size) } else { None };
        let views = eyes.as_ref().filter(|_| tile_pass);
        let tile_rows = views.and_then(|views| tile_rows(views));
        let column = |v: Vector3| {
            let m = map_axes(v);
            Vector3::new(m[0] as f32, m[1] as f32, m[2] as f32)
        };
        let map_from_world =
            Basis::from_cols(column(to_map.basis.col_a()), column(to_map.basis.col_b()), column(to_map.basis.col_c()));
        let offset = map_axes(to_map * camera.get_global_position());
        let shown = self.drone.shown().position;
        let at = [0, 1, 2].map(|i| shown[i] + offset[i]);
        let clip_end = self.drone.shown_clip().1;
        let (sun, motif) = (self.sun, self.motif);
        let (Some(world), Some(quad), Some(material)) =
            (self.world.as_mut(), self.quad.as_mut(), self.material.as_mut())
        else {
            return;
        };
        let h = world.height(at).abs().max(1e-300);
        let octaves = |x: f64| (x.max(1e-300).log2() * 8.0).round() as i64;
        let key = (self.text.clone(), octaves(pixel_angle), octaves(clip_end), planet_on);
        // The plan over the planet hands the motif over at its finest texels
        let handoff = self
            .planet
            .as_ref()
            .filter(|_| planet_on)
            .map(|p| Handoff { finest_texel: p.pyramid.grid.finest_texel(), handoff: self.planet_handoff });
        if !self.drawn.as_ref().is_some_and(|drawn| drawn.key == key && drawn.near(at, h)) {
            let began = Instant::now();
            let made = world.plan(motif, at, pixel_angle, clip_end, handoff.as_ref());
            self.plan_ms = 1000.0 * began.elapsed().as_secs_f64();
            self.drawn = match made {
                Some((plan, rows)) => {
                    let mut levels: Vec<Vector4> = rows.iter().map(|r| Vector4::new(r[0], r[1], r[2], r[3])).collect();
                    levels.resize(LEVEL_ROWS * MAX_LEVELS, Vector4::ZERO);
                    self.plans += 1;
                    Some(Drawn { key, at, height: h, plan, levels: PackedVector4Array::from(levels.as_slice()) })
                }
                None => {
                    let text = &self.text;
                    if self.failed.as_ref() != Some(text) {
                        godot_warn!("ErSphere: no plan for the camera at {at:?} in the world {text}");
                        self.failed = Some(text.clone());
                    }
                    None
                }
            };
        }
        let Some(drawn) = self.drawn.as_ref() else {
            quad.set_visible(false);
            for pass in [self.tiles.as_mut(), self.low.as_mut()].into_iter().flatten() {
                pass.stop();
            }
            return;
        };
        let (width, tall) = (size.x as f64, size.y as f64);
        // The tile pass's tiles for each view (uTiles.zw), if it's on and its views could be worked out, and whether the
        // main pass reads its picture this frame (PassViewport.drawn)
        let (across, up) = ((size.x / TILE).ceil(), (size.y / TILE).ceil());
        let mut tiles = [width, tall, 0.0, 0.0];
        let mut ready = false;
        match (self.tiles.as_mut(), views, tile_rows.as_ref()) {
            (Some(pass), Some(views), Some(_)) => {
                tiles = [width, tall, across as f64, up as f64];
                ready = pass.run(Vector2i::new(views.len() as i32 * across as i32, up as i32), false);
            }
            (Some(pass), ..) => pass.stop(),
            _ => {}
        }
        let frame = Frame {
            camera: at,
            pixel_size: [2.0 / width.max(1.0), 2.0 / tall.max(1.0)],
            fog: [[0.0; 4]; 5],
            sun_direction: sun,
            tiles,
            behind: false,
        };
        // The planet: the tiles the view needs loaded as far as this frame's budget goes (none while a coarser level of
        // the motif covers the view), and its rows (uPlanet, uPlanetGrid) in place of the rows without one
        self.planet_under = drawn.plan.planet();
        let planet_rows = match self.planet.as_mut().filter(|_| planet_on) {
            Some(planet) => {
                let under = self.planet_under.0;
                let needed = match (under, eyes.as_deref()) {
                    (true, Some(eyes)) => {
                        planet_tiles(planet, world, &self.text, eyes, at, h, frame.pixel_size, self.planet_bias)
                    }
                    _ => Arc::default(),
                };
                planet.update(&needed);
                // (what the tests draw the same view with in the add-on from: the world, the camera, the eye's rays)
                self.planet_drawn =
                    eyes.as_deref().and_then(|eyes| eyes.first()).map(|eye| (self.text.clone(), at, eye.rays));
                let grid = planet.pyramid.grid;
                let rows = planet_rows(&grid, under, world.n(), self.planet_bias, planet::SLOTS);
                Some(rows.map(|r| {
                    Vector4::new(clamp32(r[0]) as f32, clamp32(r[1]) as f32, clamp32(r[2]) as f32, clamp32(r[3]) as f32)
                }))
            }
            None => None,
        };
        let with_planet = |mut rows: Vec<Vector4>| {
            if let Some(planet) = planet_rows {
                rows[PLANET_ROW..PLANET_ROW + 2].copy_from_slice(&planet);
            }
            rows
        };
        let rows: Vec<Vector4> =
            with_planet(drawn.plan.rows(&frame).iter().map(|r| Vector4::new(r[0], r[1], r[2], r[3])).collect());
        let g = drawn.plan.fold();
        // (by rows in the plan, a Basis is made of its columns)
        let fold = Basis::from_cols(
            Vector3::new(g[0][0], g[1][0], g[2][0]),
            Vector3::new(g[0][1], g[1][1], g[2][1]),
            Vector3::new(g[0][2], g[1][2], g[2][2]),
        );
        // The main pass's rows say there's no tile pass until its picture is drawn at its size
        let mut main_rows = rows.clone();
        if let Some(row) = main_rows.get_mut(TILES_ROW).filter(|_| !ready) {
            (row.z, row.w) = (0.0, 0.0);
        }
        let main_rows = PackedVector4Array::from(main_rows.as_slice()).to_variant();
        material.set("er_sphere_rows", main_rows.clone());
        material.set("er_level_rows", drawn.levels.to_variant());
        material.set("uFold", fold.to_variant());
        material.set("uMapFromWorld", map_from_world.to_variant());
        // The lower resolution pass, if it's on: its camera where the view's is (a test's off it), through its lens,
        // put straight to the rendering server (the node's own transform would only reach it a frame late from here),
        // the same rows as the main pass's (no tile pass), and the main pass told where that camera sees each point and
        // to read the pass's picture once it's drawn at its size
        let mut low_read = false;
        match (self.low.as_mut(), self.low_camera.as_mut(), low_view.as_ref()) {
            (Some(low), Some(eye), Some(view)) => {
                // (read on the frame it's resized too, as the Mandelbrot floor's is: its viewport is drawn before the
                // view's. Auto Resolution's every step was a frame of every pixel, just as frames were slow already)
                low_read = low.run(view.size, true);
                // (the viewport's shape gives the lens its width)
                eye.set_keep_aspect_mode(KeepAspect::HEIGHT);
                eye.set_fov((2.0 * view.up.atan()).to_degrees() as f32);
                eye.set_near(camera.get_near());
                eye.set_far(camera.get_far());
                let mut from = camera.get_global_transform();
                if let Some((.., aside)) = self.low_lens {
                    // (camera heights to world units: to_map takes a world unit to its basis's columns' length)
                    from.origin += from.basis * aside * (h / to_map.basis.col_a().length() as f64) as f32;
                }
                RenderingServer::singleton().camera_set_transform(eye.get_camera_rid(), from);
                let turn = Transform3D::new(from.basis, Vector3::ZERO).affine_inverse();
                let low_from_eye = eye.get_camera_projection() * Projection::from(turn);
                material.set("er_low_from_eye", low_from_eye.to_variant());
                material.set("er_low_eye", from.origin.to_variant());
                // The pass's rows: the main pass's (no tile pass) but for uCamera, the pass's camera's place (a test's
                // aside of the view's: the plan made for the view's is good for so near it)
                let aside = map_axes(to_map.basis * (from.origin - camera.get_global_position()));
                let low_rows = if aside == [0.0; 3] {
                    main_rows
                } else {
                    let frame = Frame { camera: [0, 1, 2].map(|i| at[i] + aside[i]), ..frame };
                    let rows: Vec<Vector4> = with_planet(
                        drawn.plan.rows(&frame).iter().map(|r| Vector4::new(r[0], r[1], r[2], r[3])).collect(),
                    );
                    PackedVector4Array::from(rows.as_slice()).to_variant()
                };
                let pass = &mut low.material;
                // (the view's pixel over the pass's, both in the middle of the view)
                let fine = pixel_angle * view.size.y as f64 / (2.0 * view.up);
                pass.set("er_low_fine", (fine as f32).to_variant());
                pass.set("er_sphere_rows", low_rows);
                pass.set("er_level_rows", drawn.levels.to_variant());
                pass.set("uFold", fold.to_variant());
                pass.set("uMapFromWorld", map_from_world.to_variant());
            }
            (Some(low), ..) => low.stop(),
            _ => {}
        }
        if low_read != self.low_read {
            material.set("er_low_mode", (low_read as i32).to_variant());
            self.low_read = low_read;
        }
        if let (Some(pass), Some(tile_rows)) = (self.tiles.as_mut().filter(|pass| pass.drawn.is_some()), tile_rows) {
            let tile_rows = tile_rows.to_variant();
            material.set("er_tile_rows", tile_rows.clone());
            let tiles = &mut pass.material;
            tiles.set("er_sphere_rows", PackedVector4Array::from(rows.as_slice()).to_variant());
            tiles.set("er_level_rows", drawn.levels.to_variant());
            tiles.set("uFold", fold.to_variant());
            tiles.set("er_tile_rows", tile_rows);
        }
        quad.set_visible(true);
    }

    /// A frame of dt: Select Nearest's selection, then the drone flown by the raw axes and the keyboard's overrides
    /// (Drone::frame()) over the sphere
    fn fly_frame(&mut self, axes: &[f64], keys: &BTreeMap<String, f64>, dt: f64) {
        if self.world.is_none() {
            return;
        }
        self.selected.nearest(&mut self.live);
        let (Ok(flight), Some(world)) = (self.live.flight.as_ref(), self.world.as_ref()) else { return };
        // (the side it's on as it's selected; let go, it's on neither)
        let inside = self.inside.unwrap_or_else(|| world.height(self.drone.pose.position) < 0.0);
        self.inside = self.selected.on.then_some(inside);
        let (close, size) = (self.drone.close(), self.drone.pose.scale);
        let mut around = Around { world, close, size, inside: self.inside };
        self.drone.frame(flight, &flight.features, axes, &|name: &str| keys.get(name).copied(), dt, &mut around);
    }

    /// Into a pilot's world of that text (a follower's), the pilot's drone in it already: the world, its text and its
    /// loops and recenters counted as its own loops and recenters change them (a change of depth by so many of the
    /// loop's powers, at the globe fewer). What's built carries through it as through a loop or a recenter: the floor's
    /// plan is made for each world (Drawn's key), and the frames place what they built in another world themselves,
    /// exactly, by the worlds' texts (SphereKept::transform()). The placing: where the world before is in this one (its
    /// origin, how many times bigger its units are here), for the frames' motion; None without frames, where nothing
    /// needs it, or if it can't be placed.
    fn enter_world(&mut self, new: Globe, text: Arc<str>) -> Option<(V3, f64)> {
        let placing = self.frames.as_ref().and_then(|frames| frames.kept.transform(&text, new.rho(), &self.text));
        let (was, now, power) = (self.world.as_ref().map_or(0, Globe::n), new.n(), self.loop_power() as i64);
        match now.cmp(&was) {
            std::cmp::Ordering::Greater => self.dives += ((now - was + power - 1) / power) as u64,
            std::cmp::Ordering::Less => self.climbs += ((was - now + power - 1) / power) as u64,
            std::cmp::Ordering::Equal => self.recenters += 1,
        }
        (self.world, self.text) = (Some(new), text);
        placing
    }

    /// Where a flight state's world is in another's (flight_between()): the spheres' own placing, exact
    fn placing(&mut self, from: &Value, to: &Value, _seconds: f64) -> Option<crate::drone::Placing> {
        let rho = self.world.as_ref().map(Globe::rho)?;
        let text = |state: &'_ Value| state.get("world").and_then(Value::as_str).map(str::to_string);
        SphereKept::default().transform(&text(to)?, rho, &text(from)?)
    }

    /// Where the globe's center is in a flight state's world (flight_between())
    fn center_of(&mut self, state: &Value) -> Option<V3> {
        let rho = self.world.as_ref().map(Globe::rho)?;
        center(&Globe::from_text(state.get("world")?.as_str()?, rho)?)
    }

    /// follow(), its errors as text
    fn follow_state(&mut self, text: &str) -> Result<(), String> {
        let Some(rho) = self.world.as_ref().map(Globe::rho) else { return Err("no map loaded".into()) };
        let state = crate::drone::read_state(text, "sphere", &self.name)?;
        let world = state.get("world").and_then(|w| w.as_str()).ok_or("no world's text")?;
        // Where the last state had the drone, in the world of this one
        let mut was = self.following.then(|| self.drone.shown().position);
        // (a state is taken whole or not at all, as a surface map's: ErSurfaceMap's follow_state())
        let mut entering = None;
        if *world != *self.text {
            let new = Globe::from_text(world, rho).ok_or_else(|| format!("a world {world} unread"))?;
            if self.world.as_ref().is_some_and(|w| w.layout() != new.layout()) {
                return Err(format!("a world {world} of another layout"));
            }
            entering = Some(new);
        }
        self.drone.follow(state.get("drone").ok_or("no drone")?)?;
        if let Some(new) = entering {
            let placing = self.enter_world(new, world.into());
            was = was.zip(placing).map(|(p, (offset, scale))| [0, 1, 2].map(|a| offset[a] + scale * p[a]));
        }
        // A jump (the first state followed, one from a standing start, or states lost or late: the drone more than
        // DRONE_HEIGHT of its meters from where the last state had it): the drone's motion over the sphere forgotten,
        // which the frames build ahead by, as a surface map's follower forgets it (ErSurfaceMap's follow_state():
        // measured across a jump, the motion was a flight of thousands of heights a second, every level was built round
        // a point that far ahead, and those builds stood)
        if let Some(frames) = self.frames.as_mut() {
            let shown = self.drone.shown();
            let apart = |p: V3| (0..3).map(|a| (shown.position[a] - p[a]).powi(2)).sum::<f64>().sqrt();
            if !was.is_some_and(|p| apart(p) <= DRONE_HEIGHT * shown.scale) {
                (frames.motion.last, frames.motion.descent) = (None, 0.0);
            }
        }
        self.following = true;
        self.inside = None;
        self.selected.follow(&mut self.live, &state);
        Ok(())
    }
}

// (and the flight #[func]s every map class has alike: drone::flight_funcs!)
crate::drone::flight_funcs!(ErSphere, ErSphere::center_of);

#[godot_api]
impl ErSphere {
    /// The drone flown for dt by the controller's raw axes and the keyboard's overrides (ErSurfaceMap.fly_controls())
    #[func]
    fn fly_controls(&mut self, axes: PackedFloat64Array, keys: VarDictionary, dt: f64) {
        if !self.frozen && !self.following {
            self.fly_frame(axes.as_slice(), &overrides(&keys), dt);
        }
    }

    /// Free flight: the camera moved by delta (Godot's axes, map units), then a frame of dt with the controls at rest
    #[func]
    fn fly(&mut self, delta: Vector3, dt: f64) {
        if !self.frozen && !self.following {
            self.drone.moved(map_axes(delta));
            self.fly_frame(&[], &BTreeMap::new(), dt);
        }
    }

    /// The flight as drawn now, for a follower (the spectator view): one line of JSON (drone::flight_state()), its
    /// world the world's text (exact: Globe::from_text() reads it back: N and the anchor, the icosahedron's with its
    /// layout's name), its selection the map's name while the sphere is selected. Besides the pose and the world, what
    /// the frame draws differently by is the clip end (the floor's plan, the frames' reach), which the drone's state
    /// has; the resolution, the tile pass, the planet shown and the frames' Piece Size are each host's own.
    #[func]
    fn flight_state(&self) -> GString {
        if self.world.is_none() {
            return GString::new();
        }
        let (name, world) = (self.name.as_str(), (*self.text).into());
        let selected = self.selected.state(name);
        GString::from(crate::drone::flight_state("sphere", name, &self.drone, world, selected).as_str())
    }

    /// Right before a frame is drawn (the rendering server's frame_pre_draw), once every node has moved the view's
    /// camera: the plan and the shader's uniforms for it (the frames' node is placed in process(): see there)
    #[func]
    fn sync_view(&mut self) {
        let began = Instant::now();
        self.draw();
        self.spent += began.elapsed().as_secs_f64();
    }

    /// The share of the view's pixels the floor is worked out at (1: every pixel, no lower resolution pass), and
    /// whether it adjusts itself to the frame rate under that
    #[func]
    fn set_resolution(&mut self, share: f64, auto: bool) {
        (self.resolution, self.auto_resolution) = (Some(share), Some(auto));
    }

    /// Whether it adjusts itself on a screen (its map asks for it), so that the view isn't to be drawn in fewer pixels
    /// for it (resolution.gd)
    #[func]
    fn sizes_itself(&self) -> bool {
        self.auto_resolution == Some(true)
    }

    /// The Mandelbrot floor's: nothing to skip here
    #[func]
    fn set_skip_ahead(&mut self, _on: bool) {}

    /// The frames' Piece Size (lib.rs's ErSurfaceMap::set_piece_px())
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
            frames.frames.look_from(&eyes, &lenses, slack);
        }
    }

    /// Whether the frames' faces turned away are drawn too (a test's --frames-both: frames/inside.rs)
    #[func]
    fn set_frames_both(&mut self, both: bool) {
        if let Some(frames) = self.frames.as_mut().map(|f| &mut f.frames) {
            frames.set_both(both);
        }
    }

    /// A test's: every look checked a piece at a time (frames_view_stats()'s last numbers: the pieces in a view and
    /// not drawn, 0 always, then the same for each eye's own view)
    #[func]
    fn set_frames_view_check(&mut self, on: bool) {
        if let Some(frames) = self.frames.as_mut().map(|f| &mut f.frames) {
            frames.set_view_check(on);
        }
    }

    /// What the looks have done (frames.rs's Frames::view_stats()); empty with no frames
    #[func]
    fn frames_view_stats(&self) -> PackedFloat64Array {
        self.frames.as_ref().map(|f| f.frames.view_stats()).unwrap_or_default()
    }

    /// The furthest a level of the frames is built (lib.rs's ErSurfaceMap::set_frames_reach_most())
    #[func]
    fn set_frames_reach_most(&mut self, cells: f64) {
        self.frames_host.set_reach_most(cells);
    }

    /// The frames' ceiling, thousands of pieces (the device's, main.gd's: ErSurfaceMap.set_pieces_most()'s). 0: no limit.
    #[func]
    fn set_pieces_most(&mut self, thousands: f64) {
        self.frames_host.set_pieces_most(thousands);
    }

    /// The host's Plainer Far Frames (ErSurfaceMap.set_far_arches()'s)
    #[func]
    fn set_far_arches(&mut self, on: bool) {
        self.frames_host.set_far_arches(on);
    }

    /// The frames' level of detail in pixels (a test's --frames-lod: ErSurfaceMap.set_frames_lod()'s)
    #[func]
    fn set_frames_lod(&mut self, pixels: f64) {
        self.frames_host.set_lod(pixels);
    }

    /// How the frames' beams follow the sphere, by level (tests/frames_bend.gd, the surface maps' frames_bend()): for
    /// each level shown, [level, beams measured, the worst of (the middle's height over the sphere less its ends'
    /// mean) over the beam's length, straight, then bent as drawn], within reach drone heights of the camera; the
    /// sphere's own height, exact
    #[func]
    fn frames_bend(&self, reach: f64) -> PackedFloat64Array {
        let mut out = Vec::new();
        let (Some(frames), Some(world)) = (self.frames.as_ref(), self.world.as_ref()) else {
            return PackedFloat64Array::from(out.as_slice());
        };
        let camera = self.drone.shown().position;
        let within = reach * world.height(camera).abs();
        let mut worst: std::collections::BTreeMap<i64, (usize, f64, f64)> = std::collections::BTreeMap::new();
        for (level, length, [start, straight, bent, end]) in frames.frames.beam_grounds() {
            let off = ((straight[0] - camera[0]).powi(2)
                + (straight[1] - camera[1]).powi(2)
                + (straight[2] - camera[2]).powi(2))
            .sqrt();
            if !(off <= within) || !(length > 0.0) {
                continue;
            }
            let ends = 0.5 * (world.height(start) + world.height(end));
            let e = worst.entry(level).or_insert((0, 0.0, 0.0));
            e.0 += 1;
            e.1 = e.1.max((world.height(straight) - ends).abs() / length);
            e.2 = e.2.max((world.height(bent) - ends).abs() / length);
        }
        for (level, (count, straight, bent)) in worst {
            out.extend([level as f64, count as f64, straight, bent]);
        }
        PackedFloat64Array::from(out.as_slice())
    }

    /// The 3D frames drawn now, as JSON (tests/sphere_frames_flight.gd): ErSurfaceMap.frames_drawn()'s, each instanced
    /// level with the camera it was built for and the lattice point it's round (its key as the add-on writes keys), and
    /// the level and window builds asked and not back; null for a map without frames
    #[func]
    fn frames_drawn(&self) -> GString {
        let drawn = self.frames.as_ref().map_or(Value::Null, |f| f.frames.drawn());
        GString::from(drawn.to_string().as_str())
    }

    /// The frames' last tick (ms), 0 for a map without frames
    #[func]
    fn frames_tick(&self) -> f64 {
        self.frames.as_ref().map_or(0.0, |f| f.frames.last_ms)
    }

    /// Whose the planet's image is (its pyramid's credit, else its name), while it's shown; empty without one (main.gd
    /// shows it at the bottom left)
    #[func]
    fn attribution(&self) -> GString {
        let Some(planet) = self.planet.as_ref().filter(|_| self.planet_shown) else { return GString::new() };
        let p = &planet.pyramid;
        GString::from(if p.credit.is_empty() { p.name.as_str() } else { p.credit.as_str() })
    }

    /// Whether the view has all it needs: the planet's tiles in view all in (always, without a planet shown), and no
    /// build of the frames' waiting or under way; main.gd takes a map's picture once it has
    #[func]
    fn settled(&self) -> bool {
        self.planet.as_ref().filter(|_| self.planet_shown).is_none_or(|p| p.missing == 0 && p.in_flight() == 0)
            && self.frames.as_ref().is_none_or(|f| f.frames.settled())
    }

    /// The planet shown or not (a test's: the same map's frames with it and without, back to back); without one,
    /// nothing
    #[func]
    fn set_planet(&mut self, on: bool) {
        self.planet_shown = on;
    }

    /// The planet's loading, for the tests (empty without a planet): whether it's shown and under the levels drawn, the
    /// first level the plan walks, the tiles in view, in, still to load and asked of the workers, how many were loaded
    /// and couldn't be read (and the first one's error), and the last frame's update (ms); and the view it was last
    /// drawn for (the world's text, the camera's place in map units and the first eye's rays by columns, nine numbers)
    #[func]
    fn planet_state(&self) -> VarDictionary {
        let mut state = VarDictionary::new();
        let Some(planet) = self.planet.as_ref() else { return state };
        if let Some((text, camera, rays)) = self.planet_drawn.as_ref() {
            state.set("text", &**text);
            state.set("camera", &PackedFloat64Array::from(camera.as_slice()));
            state.set(
                "rays",
                &PackedFloat64Array::from(rays.iter().flatten().copied().collect::<Vec<f64>>().as_slice()),
            );
        }
        state.set("shown", self.planet_shown);
        state.set("under", self.planet_under.0);
        state.set("first", self.planet_under.1);
        state.set("needed", planet.view.as_ref().filter(|_| self.planet_under.0).map_or(0, |v| v.tiles.len()) as i64);
        state.set("in", planet.slots.count() as i64);
        state.set("missing", planet.missing as i64);
        state.set("in_flight", planet.in_flight() as i64);
        state.set("loads", planet.slots.loads as i64);
        state.set("failures", planet.failures as i64);
        state.set("error", planet.error.clone().unwrap_or_default().as_str());
        state.set("update_ms", planet.update_ms);
        state.set("levels", planet.pyramid.grid.levels);
        state
    }

    /// A test's: the world relabelled where the drone is, the view the same, as a loop or a recenter in flight would
    /// (none of them undone by the next keep: the drone stays in the loops' window, near the anchor): "loop" a dive by
    /// the loop's factor L if the drone is under L units over the sphere (then under L^2), else a climb (then from 1 to
    /// L); "recenter" the anchor onto the lattice point below the drone. Whether the world changed.
    #[func]
    fn relabel(&mut self, kind: GString) -> bool {
        let power = self.loop_power();
        let Some(world) = self.world.as_ref() else { return false };
        let units = world.height(self.drone.pose.position).abs() / world.rho();
        match kind.to_string().as_str() {
            "loop" if units > 0.0 && units < ldexp(LOW, power as i64) => self.dive_loop(power),
            "loop" => self.climb_loop(power),
            "recenter" => self.recenter(0.0),
            _ => false,
        }
    }

    /// A test's: the lower resolution pass taken through a lens of its own (the tangents of its half angles across and
    /// up) from a camera aside of the view's (camera heights over the sphere, along the camera's axes), as a headset's
    /// pass is taken from between its eyes; tangents of 0 for the view's own lens again
    #[func]
    fn set_low_lens(&mut self, across: f64, up: f64, aside: Vector3) {
        self.low_lens = (across > 0.0 && up > 0.0).then_some((across, up, aside));
    }

    /// A test's: the drone held where it is (true), so every frame draws the same view
    #[func]
    fn set_frozen(&mut self, on: bool) {
        self.frozen = on;
    }

    /// The tile pass on or off (on: the main pass reads its picture from the frame after next, once it's drawn)
    #[func]
    fn set_tile_pass(&mut self, on: bool) {
        self.tile_pass = on;
    }

    /// A test's: the drone straight down toward the sphere, 2^octaves times nearer it and as many times smaller
    /// (scaled about the point below it: the view the same but for the sphere's curve and the levels), the world's
    /// loops and recenter at once; at most 24 octaves a call, so through the loops the drone's place stays well within
    /// a float64 of the anchor's point. Negative octaves take it straight up, as many times further and bigger.
    #[func]
    fn descend(&mut self, octaves: f64) {
        let Some(below) = self.world.as_ref().and_then(|world| point_below(world, self.drone.pose.position)) else {
            return;
        };
        let s = 2f64.powf(-octaves.clamp(-24.0, 24.0));
        self.drone.rescale(s, below.map(|b| (1.0 - s) * b));
        self.keep_world();
    }

    /// The click pressed (the add-on's click()): the sphere selected if the view points at it (a ray from the camera
    /// meets it within the clip end), its scaling config applied again; at the sky, nothing selected. A follower's
    /// selection is its pilot's (follow()): nothing.
    #[func]
    fn select_center(&mut self) {
        let (Ok(_), Some(world)) = (self.live.flight.as_ref(), self.world.as_ref()) else { return };
        if self.following {
            return;
        }
        let (from, way) = (self.drone.shown().position, self.drone.view());
        // (from inside as from over it: at the far side past the clip end, nothing. Told outright, not traced in steps,
        // which end short of a giant one that the view comes down to by a degree or two)
        let hit = world.ray_hit(from, way) <= self.drone.features.clip_end;
        self.selected.click(&mut self.live, hit);
    }

    /// The click let go (the add-on's click(), released): with Auto Deselect, the sphere let go and the scene's default
    /// config applied; a follower's, nothing
    #[func]
    fn click_released(&mut self) {
        if !self.following {
            self.selected.release(&mut self.live);
        }
    }

    /// The selected object's name: the map's while the sphere is selected, else ""
    #[func]
    fn selected_name(&self) -> GString {
        GString::from(self.selected.name(&self.name).unwrap_or_default())
    }

    /// How far the camera is over the sphere (map units; under 0 inside it, 0 without a world)
    #[func]
    fn height(&self) -> f64 {
        self.world.as_ref().map_or(0.0, |world| world.height(self.drone.shown().position))
    }

    /// The way up off the sphere at the camera (Godot's axes): away from its center, or from inside toward it (as a
    /// surface map's); zero without a world
    #[func]
    fn up(&self) -> Vector3 {
        let Some(world) = self.world.as_ref() else { return Vector3::ZERO };
        let at = self.drone.shown().position;
        let side = if world.height(at) < 0.0 { 1.0 } else { -1.0 };
        godot_axes(world.down(at).map(|x| side * x))
    }

    /// The background's color without a sky of the scene's: the sky's color (sRGB), else a plain one
    #[func]
    fn background(&self) -> Color {
        let [r, g, b] = self.sky.as_ref().map_or([0.114, 0.352, 0.913], |s| s.color).map(|c| c as f32);
        Color::from_rgba(r, g, b, 1.0).linear_to_srgb()
    }

    #[func]
    fn fill_settings(&mut self, defaults: GString) {
        if let Ok(defaults) = serde_json::from_str(&defaults.to_string()) {
            self.live.fill(&defaults);
        }
    }

    #[func]
    fn set_setting(&mut self, group: GString, prop: GString, value: GString) -> GString {
        let result = serde_json::from_str(&value.to_string())
            .map_err(|e| e.to_string())
            .and_then(|v| self.live.set(&group.to_string(), &prop.to_string(), v));
        GString::from(result.err().unwrap_or_default().as_str())
    }

    /// What the HUD's horizon is level with (Godot's axes; zero while hidden): the point below, else with the sphere let
    /// go the drone's gravity
    #[func]
    fn horizon_down(&self) -> Vector3 {
        self.horizon_down_from(Vector3::ZERO)
    }

    /// The horizon's down from the camera moved by eyes (map units, Godot's axes: the headset's eyes off the drone's
    /// camera): toward the sphere's point below the eyes, or with Horizon's Mesh off its center
    #[func]
    fn horizon_down_from(&self, eyes: Vector3) -> Vector3 {
        let (Ok(flight), Some(world)) = (self.live.flight.as_ref(), self.world.as_ref()) else { return Vector3::ZERO };
        let e = map_axes(eyes);
        let c = self.drone.shown().position;
        let Some(below) = point_below(world, [c[0] + e[0], c[1] + e[1], c[2] + e[2]]) else { return Vector3::ZERO };
        let target = self.selected.on.then(|| (center(world).unwrap_or(below), Some(below)));
        self.drone.horizon_down(flight, &flight.features, target, e).map_or(Vector3::ZERO, godot_axes)
    }

    /// The scene's sky (main.gd's sky and fog: crate::sky_dictionary()); empty without one
    #[func]
    fn sky(&self) -> VarDictionary {
        self.sky.as_ref().map(crate::sky_dictionary).unwrap_or_default()
    }

    /// How far you see at the drone's size (map units), 0 without the scene's fog
    #[func]
    fn fog_distance(&self) -> f64 {
        let fog = self.sky.as_ref().and_then(|s| s.fog.as_ref());
        fog.map_or(0.0, |f| self.drone.fog_distance(f.distance))
    }

    #[func]
    fn readouts(&self) -> GString {
        GString::from(self.live.flight.as_ref().map(|f| self.drone.readouts(f)).unwrap_or_default().as_str())
    }

    #[func]
    fn stats(&self) -> GString {
        let ms = if self.ticks > 0 { 1000.0 * self.spent / self.ticks as f64 } else { 0.0 };
        let frames = self.frames.as_ref().map_or(String::new(), |f| f.frames.stats_text());
        let (n, units) = self.world.as_ref().map_or((-1, f64::NAN), |w| (w.n(), self.height() / w.rho()));
        let levels = self.drawn.as_ref().map_or(String::from("no plan"), |d| {
            let (levels, finest, newton) = d.plan.summary();
            format!("{levels} levels to {finest} (newton {}/{})", newton.0, newton.1)
        });
        let planet = self.planet.as_ref().filter(|_| self.planet_shown).map_or(String::new(), |p| {
            let (under, first) = self.planet_under;
            format!(
                ", planet {} (motif from {first}), {} tiles in, {} to load",
                if under { "under" } else { "covered" },
                p.slots.count(),
                p.missing
            )
        });
        GString::from(
            format!(
                "depth 2^{n} (zoom 1e{:.1}), {} loops ({} dives, {} climbs), {} recenters, {levels}{planet}, {} plans (last {:.2} ms), resolution {:.2}{}{}, tile pass {}, height {units:.3e} units, drone x{:.3e}, tick {ms:.2} ms{frames}",
                self.zoom_log10,
                self.dives as i64 - self.climbs as i64,
                self.dives,
                self.climbs,
                self.recenters,
                self.plans,
                self.plan_ms,
                self.drawn_resolution,
                if self.auto_resolution.unwrap_or(headset().is_some()) { " auto" } else { "" },
                if self.drawn_resolution < 1.0 && !self.low_read { " (its pass not read yet)" } else { "" },
                match (self.tile_pass, self.tiles.as_ref().is_some_and(|pass| pass.drawn.is_some())) {
                    (true, true) => "on",
                    (true, false) if self.drawn_resolution < 1.0 => "on (off under the lower resolution pass)",
                    (true, false) => "on (not drawn)",
                    _ => "off",
                },
                self.drone.pose.scale,
            )
            .as_str(),
        )
    }

    #[func]
    fn trace(&self) -> GString {
        let c = self.drone.shown().position;
        let n = self.world.as_ref().map_or(-1, |w| w.n());
        GString::from(
            format!("camera ({:.6e}, {:.6e}, {:.6e}) x{:.4e} at 2^{n}", c[0], c[1], c[2], self.drone.pose.scale)
                .as_str(),
        )
    }

    /// The zoom (log10): how many times smaller than the globe's radius the drone's height is
    #[func]
    fn zoom(&self) -> f64 {
        self.zoom_log10
    }

    /// A test's: the world's depth, n (N = 2^n units: a cube face's half, an icosahedron's edge; 0 the globe), -1
    /// without a world
    #[func]
    fn depth(&self) -> i64 {
        self.world.as_ref().map_or(-1, |w| w.n())
    }

    /// The world's layout: "cube" or "ico" (empty without a world)
    #[func]
    fn layout(&self) -> GString {
        GString::from(self.world.as_ref().map_or("", |w| w.layout()))
    }

    /// The motif drawn: "sierpinski" or "stars" (empty without a world)
    #[func]
    fn motif(&self) -> GString {
        GString::from(if self.world.is_some() { self.motif.name() } else { "" })
    }

    /// A test's: the loops so far, dives less climbs
    #[func]
    fn loops(&self) -> i64 {
        self.dives as i64 - self.climbs as i64
    }
}
