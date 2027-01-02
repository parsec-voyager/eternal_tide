//! A cells map's floor levels drawn with no builds (the engine's ground.rs): a patch of the cells' motif, made once
//! in the cells' own units, placed as each level every frame by that level's lattice under the drone.
//!
//! A patch is the motif's bars on the cells within so many of a lattice point (a square face's cells, or a
//! triangle's two halves a cell), outlined on the cells near it as a built level's are near the camera, and the
//! cores alone further out. Its faces carry their bar's code where a built level's carry a color: every level draws
//! the same patch, each with its own colors (its material's table). One mesh a radius serves every level there is,
//! and a level is where the drone is the frame it's wanted, however fast the drone goes: nothing is asked of the
//! builders and nothing lands late.
//!
//! A level whose cells are bigger than the sight is its bars near the drone instead, cut on the spot to a box
//! round the foot (near(): a few hundred polygons, kept while the drone stays by them, loops and all). And near a
//! side of the drone's face a level is drawn on each face there (the engine's grounds()): a patch cut at its
//! face's sides by its material (clipped()), a cut level's bars by the cut itself.
//!
//! Which way draws a level, and when it hands over to another: one rule for both floors, at the top of sub_patches.rs.

use crate::map::Map;
use crate::mesh_data::MeshBuilder;
use crate::workers::Lane;
use eternal_tide_engine::below::{Below, Others, World};
use eternal_tide_engine::chart::{Chart, V3};
use eternal_tide_engine::ground::{Ground, Lattice, Square, WIDEST, grounds};
use eternal_tide_engine::smooth::Stop;
use godot::classes::{ArrayMesh, MeshInstance3D, Node3D, Shader, ShaderMaterial};
use godot::prelude::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A coarse level's bars are cut finest within this many of the drone's heights of the foot (ground::near()'s
/// `fine`; a level's own share of it, by its number, down to an eighth) ...
const NEAR_FINE: f64 = 0.125;
/// ... and cut again once the drone is this many heights from that foot, or has dived till that finest part is as
/// many across: a part under the drone is then some thousand heights across, and its place there a float's
/// digits of that
pub const NEAR_COARSE: f64 = 512.0;
/// ... and ahead of that, this share of the way there (or of the way to the end of its reach), in a tick no other
/// level is cut in
const NEAR_SOON: f64 = 0.25;
/// A coarse level's bars are cut this many sights round the foot: the sight, and a quarter more to fly before the
/// next cut
pub const NEAR_REACH: f64 = 1.25;

/// How many codes a level's table of colors has room for: three a paint (a core's, a strip's, their mean)
const TABLE: usize = 24;

/// A bar's code as its corners' color, which the floor's shaders look up in their level's table. (Its color itself was
/// written there till 21 December 2026, cut to a 255th in linear light: the smooth Darb torus's outline, its floor's
/// own color, lost its green, and the ground changed shade whenever a wide outline came in or left it to the plain
/// surface.)
pub(crate) fn coded(code: i64) -> Color {
    Color::from_rgba((code.clamp(0, TABLE as i64 - 1) as f32 + 0.5) / 255.0, 0.0, 0.0, 1.0)
}

/// Level d's colors by bar code (the map's table for it: each paint's core, strip and mean), for a shader's `table`
pub(crate) fn color_table(map: &Map, d: i64) -> Variant {
    let mut table: PackedVector3Array =
        map.level_colors(d).iter().take(TABLE).map(|c| Vector3::new(c[0], c[1], c[2])).collect();
    table.resize(TABLE);
    table.to_variant()
}

/// The patches' material: a face's color its level's for its bar's code (`table`), the rest as the built levels'
/// (lib.rs's SHADER: the share of its colors a level shows, the fog)
pub const SHADER: &str = "shader_type spatial;
render_mode cull_disabled;
#include \"res://fog.gdshaderinc\"
uniform float shown = 1.0;
uniform vec4 floor_color;
uniform vec3 table[24];
uniform vec3 curve_xx = vec3(0.0);
uniform vec3 curve_xy = vec3(0.0);
uniform vec3 curve_yy = vec3(0.0);
uniform vec2 curve_at = vec2(0.0);
void vertex() {
    // (bent onto the surface by its second order at the foot, the patch's own units, and its normal with it: about the
    // foot, curve_at in the patch's cells, where the place and tangents were taken)
    vec2 at = VERTEX.xy - curve_at;
    VERTEX += 0.5 * (at.x * at.x * curve_xx + 2.0 * at.x * at.y * curve_xy + at.y * at.y * curve_yy);
    vec3 along_x = vec3(1.0, 0.0, 0.0) + at.x * curve_xx + at.y * curve_xy;
    vec3 along_y = vec3(0.0, 1.0, 0.0) + at.x * curve_xy + at.y * curve_yy;
    NORMAL = (NORMAL.z < 0.0 ? -1.0 : 1.0) * normalize(cross(along_x, along_y));
}
void fragment() {
    ErMaterialFog fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
    ALBEDO = mix(floor_color.rgb, table[clamp(int(COLOR.r * 255.0 + 0.5), 0, 23)], shown) * fog.tint;
    if (dot(NORMAL, VIEW) < 0.0) { NORMAL = -NORMAL; }
    FOG = fog.fog;
}
";

/// A floor level's material's draw order (render_priority), 0 without one (floor_drawn())
pub(crate) fn order_of(material: Option<Gd<godot::classes::Material>>) -> f64 {
    material.map_or(0.0, |m| m.get_render_priority() as f64)
}

/// The last draw order a floor level takes, from 1 up (the map's own surface comes after them all, at 127)
const LAST_RANK: i64 = 126;

/// The floor's levels' draw orders (render_priority): a finer level's comes before a coarser one's, the built levels'
/// with the rest, each drawn where none before it was. (A substitution map's ranked only its supertiles once, its
/// built levels drawn first at 0: the code review of 16 December 2026.) A level keeps its own from frame to frame:
/// Godot sets up again everything drawn with a material whose order changes, and numbered from 1 each frame, all of
/// them changed with each level the drone passed: every node of the floor, every frame of a fast dive.
#[derive(Default, Clone, Copy)]
pub(crate) struct Ranks {
    /// The level whose place would be 0: a level's place is how much coarser than it the level is
    top: i64,
}

impl Ranks {
    /// The levels drawn this frame: all numbered anew only if one of them is past either end, with the room left on
    /// the side the drone is going to. Past LAST_RANK levels at once, which no map comes near, the coarsest share the
    /// last place.
    pub fn draw(&mut self, levels: impl Iterator<Item = i64>) {
        let (coarsest, finest) = levels.fold((i64::MAX, i64::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
        if coarsest > finest {
            return;
        }
        if finest >= self.top {
            self.top = (coarsest + LAST_RANK).max(finest + 1);
        } else if self.top - coarsest > LAST_RANK {
            self.top = finest + 1;
        }
    }

    /// The place of a level drawn
    pub fn of(&self, d: i64) -> i32 {
        (self.top - d).clamp(1, LAST_RANK) as i32
    }
}

/// A level's material and the draw order last set on it: Godot is asked only to change it. (Fetched from its node and
/// asked for its order every frame it was a microsecond and more a node, 25 December 2026.)
pub(crate) struct Ordered {
    pub material: Gd<ShaderMaterial>,
    order: i32,
}

impl Ordered {
    pub fn new(material: Gd<ShaderMaterial>) -> Ordered {
        let order = material.get_render_priority();
        Ordered { material, order }
    }

    pub fn order(&mut self, order: i32) {
        if self.order != order {
            self.material.set_render_priority(order);
            self.order = order;
        }
    }
}

/// A node's place and size, set in one go
pub(crate) fn sized(at: [f32; 3], scale: f32) -> Transform3D {
    Transform3D::new(Basis::from_scale(Vector3::splat(scale)), Vector3::new(at[0], at[1], at[2]))
}

/// A level drawn as a patch this frame: which patch (its face's sides, its radius in cells), where (the patch's own
/// units to the map's, from the camera) and the share of its colors it shows
pub struct Placed {
    pub d: i64,
    pub sides: usize,
    pub radius: i64,
    /// How much further it goes one way than the other (stretch())
    pub stretch: i32,
    /// Its bars in parts no more than 2^-split of a cell across by the point, 2^-far further out (PatchLevel's)
    pub split: u32,
    pub far: u32,
    /// The surface's second order at the foot in the patch's own units (a cell a unit, its transform's columns):
    /// along x twice, x and y, y twice
    pub curve: [Vector3; 3],
    /// The rest of the surface's polynomial there, the same way (the engine's HIGH orders), if it has more
    pub high: Option<[Vector3; HIGH]>,
    /// The foot in the patch's cells from its point, where the curve was taken
    pub curve_at: Vector2,
    /// The face's sides from the patch's point, in cells (the engine's Lattice::sides): it's drawn up to them and no
    /// further (the faces across them have patches of their own)
    pub from: [f64; 4],
    /// Whether its cells by the point are outlined (PatchLevel's)
    pub outlined: bool,
    pub transform: Transform3D,
    pub shown: f64,
}

/// What a slot last drew, so only what changed is set again
#[derive(Default, PartialEq, Clone, Copy)]
struct Drawn {
    d: Option<i64>,
    patch: PatchKey,
    shown: f64,
    curve: [Vector3; 3],
    high: [Vector3; HIGH],
    curve_at: Vector2,
    /// Its face's sides from its point, cut at them, and whether the face is a triangle
    clip: Option<([f32; 4], bool)>,
}

/// A patch's node, its material, and what it last drew
struct Slot {
    node: Gd<MeshInstance3D>,
    material: Ordered,
    drawn: Drawn,
}

/// How many kinds of patch there are (Patches::slots)
const KINDS: usize = 4;

/// How many orders past the second a patch is bent by
pub const HIGH: usize = eternal_tide_engine::chart::HIGH.len();

/// A coarse level drawn from the bars near the drone (the engine's ground::near()): its mesh, each corner from the
/// foot it was cut round; the world it was cut in and where that foot is (map units from the anchor's point); how far
/// from that foot the cut reaches (map units); whether a bar of it holds the whole box; and its node, once placed
struct Near {
    mesh: Gd<ArrayMesh>,
    triangles: usize,
    world: Arc<World>,
    levels: i64,
    foot: [f64; 3],
    reach: f64,
    /// How far from the foot its bars are cut finest (map units of its world)
    fine: f64,
    cover: bool,
    node: Option<(Gd<MeshInstance3D>, Ordered)>,
    fresh: bool,
    /// Not drawn yet: the rest of its level's cuts are still to come (decide())
    waiting: bool,
    /// Where its foot is in today's map, and how much bigger its world's units are there (this frame's)
    placed: ([f64; 3], f64),
}

/// The world a coarse level's bars are cut in, and where another world's map is in it (placed())
pub struct Today<'a> {
    pub world: &'a Arc<World>,
    pub levels: i64,
    map: &'a Map,
    /// The world asked for last, and its place
    last: RefCell<Option<(Arc<World>, ([f64; 3], f64))>>,
}

impl<'a> Today<'a> {
    pub fn new(map: &'a Map, world: &'a Arc<World>, levels: i64) -> Today<'a> {
        Today { world, levels, map, last: RefCell::new(None) }
    }

    /// Where the origin of another world's map (of so many levels) is in today's, and how much bigger its units are
    /// (the engine's World::place_of(); None if the chart can't say now)
    pub fn placed(&self, world: &Arc<World>, levels: i64) -> Option<([f64; 3], f64)> {
        if Arc::ptr_eq(world, self.world) {
            return Some(([0.0; 3], 1.0));
        }
        // (the pieces of a level cut in one tick are of one world, asked after one by one: the map's places are behind
        // a lock, and the smooth Penrose monkey's dive asks for two thousand)
        let mut last = self.last.borrow_mut();
        if let Some((_, placed)) = last.as_ref().filter(|(of, _)| Arc::ptr_eq(of, world)) {
            return Some(*placed);
        }
        let placed = self.map.place(self.world, self.levels, world, levels).ok()?;
        *last = Some((world.clone(), placed));
        Some(placed)
    }
}

/// A coarse level placed this frame, on one of the faces near the drone
pub struct PlacedNear {
    pub d: i64,
    pub face: usize,
}

/// What a patch bent by the rest of the surface's polynomial does besides ([`bent`])
const BENT: &str = "    // (and by the rest of its polynomial, the engine's HIGH orders: Lattice::bent() again)
    float x = at.x;
    float y = at.y;
    float xx = x * x;
    float yy = y * y;
    float xy = x * y;
    VERTEX += xx * (x * (high[0] + x * high[4]) + y * (high[1] + x * high[5])) + yy * (x * (high[2] + y * high[7]) + y * (high[3] + y * high[8])) + xx * yy * (high[6] + x * high[9] + y * high[10] + xy * high[11]);
    along_x += xx * (3.0 * high[0] + 4.0 * x * high[4] + 3.0 * y * high[5]) + 2.0 * xy * high[1] + yy * (high[2] + y * high[7] + 2.0 * x * high[6] + 3.0 * xx * high[9] + 2.0 * xy * high[10] + 3.0 * xx * y * high[11]);
    along_y += yy * (3.0 * high[3] + 4.0 * y * high[8] + 3.0 * x * high[7]) + 2.0 * xy * high[2] + xx * (high[1] + x * high[5] + 2.0 * y * high[6] + 2.0 * xy * high[9] + 3.0 * yy * high[10] + 3.0 * x * yy * high[11]);
";

/// The patches' material for a level bent by all of the surface's polynomial (the engine's Lattice::bent()): the same
/// code with the orders past the second added to its vertices and normals. A shader of its own, so the levels too flat
/// for them, most of a dive's, don't pay for them
fn bent(code: &str) -> String {
    const NORMAL: &str = "    NORMAL = (NORMAL.z < 0.0 ?";
    let out = code.replacen("void vertex() {\n", "uniform vec3 high[12];\nvoid vertex() {\n", 1).replacen(
        NORMAL,
        &format!("{BENT}{NORMAL}"),
        1,
    );
    if !(out.contains("uniform vec3 high[12]") && out.contains(BENT)) {
        godot_warn!("patches: the material's code has no vertex() or normal to bend by the surface's higher orders");
    }
    out
}

/// The patches' material cut at a face's sides: the same code with each fragment's place in the patch's cells
/// held against them (`face_sides`, `triangle_face`). A material of its own, so the patches inside a face, nearly
/// all of them, keep one whose fragments are never thrown away (a renderer sorts and culls those ahead).
fn clipped(code: &str) -> String {
    let uniforms = "uniform vec4 face_sides = vec4(1e30);\nuniform bool triangle_face = false;\nvarying vec2 cell;\nvoid vertex() {\n    cell = VERTEX.xy;\n";
    let cut = "void fragment() {\n    if (triangle_face ? (cell.y < -face_sides.x || cell.x + cell.y > face_sides.y || cell.x < -face_sides.z) : (cell.y < -face_sides.x || cell.x > face_sides.y || cell.y > face_sides.z || cell.x < -face_sides.w)) {\n        discard;\n    }\n";
    let out = code.replacen("void vertex() {\n", uniforms, 1).replacen("void fragment() {\n", cut, 1);
    if !(out.contains("cell = VERTEX.xy") && out.contains("discard")) {
        godot_warn!("patches: the material's code has no vertex() or fragment() to cut at a face's sides in");
    }
    out
}

#[derive(Default)]
pub struct Patches {
    /// How many coarse levels were cut this tick (near()), and the time it took (s)
    cuts: usize,
    pub spent: f64,
    /// How long the last place() took (s); of it, its meshes' share (those made at once and the uploads of those the
    /// workers made: meshes.rs), and how many were made at once
    pub placing: f64,
    pub meshing: f64,
    pub meshed: usize,
    /// How many outgrown cuts were drawn as they were a tick longer, all flight (their tick's cutting over
    /// NEAR_RECUT_BUDGET): the stats' count
    pub put_off: usize,
    /// Every cut so far: how many, the time they took (s), the polygons they made
    pub cut: (usize, f64, usize),
    meshes: crate::meshes::Meshes<PatchKey>,
    /// The patches' nodes by kind, each its own material: those inside their face, those cut at its sides (1 more),
    /// and either bent by all of the surface's polynomial (2 more)
    slots: [Vec<Slot>; KINDS],
    /// The coarse levels cut, by level and face
    near: BTreeMap<(i64, usize), Near>,
    /// The levels drawn as patches last tick (decide()), each with the mesh's part it was on, and whether outlined
    patched: BTreeMap<(usize, i64), bool>,
    shader_code: String,
    shaders: [Option<Gd<Shader>>; KINDS],
    /// How many triangles the patches placed last have
    pub triangles: usize,
}

impl Patches {
    /// With the patches' material's code as the host draws it (lib.rs's material_code() of [`SHADER`])
    pub fn new(shader_code: String) -> Patches {
        Patches { shader_code, ..Default::default() }
    }

    /// The patches' shader of a kind (`slots`): made once
    fn shader(&mut self, kind: usize) -> Gd<Shader> {
        let code = &self.shader_code;
        self.shaders[kind]
            .get_or_insert_with(|| {
                let code = if kind >= 2 { bent(code) } else { code.clone() };
                crate::kept_shader(&if kind % 2 == 1 { clipped(&code) } else { code })
            })
            .clone()
    }

    /// Its shaders, for the map to draw once with its first picture (first_draws.rs)
    pub fn shaders(&mut self) -> [Gd<Shader>; KINDS] {
        std::array::from_fn(|kind| self.shader(kind))
    }

    /// How far from the patch's point its cells are outlined, in cells: where a strip is the engine's OUTLINE_PX wide
    /// seen from a cell's distance (tick.rs's outline_within(), in the level's own cells: the same at every level). On a
    /// stretched patch a cell is as long as the mean of its sides, about what the level's unit is for a build
    pub fn outlined_within(map: &Map) -> f64 {
        let s = &map.settings;
        s.focal * s.outline * 2.0 * s.half_width / eternal_tide_engine::tick::OUTLINE_PX
    }

    /// A patch's mesh (patch_mesh()) and its key. One not made yet is asked of the workers, and till it's there the
    /// nearest of those made is drawn in its place: the same face's sides, the same sides kept or all of them (the cells
    /// past a side are thrown away by the material), and the nearest radius above the one wanted (its cells further out
    /// are past the sight: more triangles a frame or two, the same picture) or, with none, one no more than a quarter
    /// under it, stretched (stretch()) as nearly as it is. With none like it, made at once.
    fn mesh(&mut self, map: &Arc<Map>, lane: Option<&Lane>, key: PatchKey) -> (Gd<ArrayMesh>, usize, PatchKey) {
        if let Some((mesh, triangles)) = self.meshes.get(&key) {
            return (mesh, triangles, key);
        }
        let (sides, radius, split, far_split, keep, outlined, stretch) = key;
        let near = |k: &&PatchKey| k.0 == sides && (k.4 == keep || k.4 == 0) && 4 * (radius - k.1) <= radius.max(4);
        let other = self
            .meshes
            .keys()
            .filter(near)
            .min_by_key(|k| {
                (
                    k.6.abs_diff(stretch),
                    k.1 < radius,
                    (k.1 - radius).abs(),
                    k.5 != outlined,
                    k.4 != keep,
                    k.2.abs_diff(split),
                    k.3.abs_diff(far_split),
                )
            })
            .copied();
        if let Some(other) = other {
            let owned = Arc::clone(map);
            if self
                .meshes
                .ask(lane, key, move || patch_mesh(&owned, sides, radius, split, far_split, keep, outlined, stretch))
                && let Some((mesh, triangles)) = self.meshes.get(&other)
            {
                return (mesh, triangles, other);
            }
        }
        let (mesh, triangles) =
            self.meshes.make(key, || patch_mesh(map, sides, radius, split, far_split, keep, outlined, stretch));
        (mesh, triangles, key)
    }

    /// A coarse level's bars near the drone, cut again if the ones kept no longer reach the sight from where the foot
    /// is now, or the drone has left where they were cut finest (gone NEAR_COARSE of its heights from that foot, or
    /// dived until that is as many of them across): whether a bar of it holds the view (a level under such a one
    /// isn't seen). The ones kept are another world's after a loop: the same bars, placed in today's (a dive loops
    /// several times a second, and cutting them all again at every loop was most of a tick). A level is cut again
    /// ahead of need, NEAR_SOON of the way there, if no other was this tick: a dive wears them all out at once, and
    /// twenty cut in one tick was a frame lost every few levels.
    /// `foot`: the foot's place (map units from the anchor's point); `square`: what the cut goes out to, in cells.
    #[allow(clippy::too_many_arguments)]
    pub fn near(
        &mut self,
        map: &Map,
        today: &Today,
        d: i64,
        face: usize,
        sides: usize,
        lattice: &Lattice,
        foot: [f64; 3],
        square: &Square,
        sight: f64,
        height: f64,
    ) -> Option<bool> {
        let cuts = self.cuts;
        if let Some(kept) = self.near.get_mut(&(d, face))
            && let Some((origin, scale)) = today.placed(&kept.world, kept.levels)
        {
            let at = [0, 1, 2].map(|a| origin[a] + scale * kept.foot[a]);
            let apart = (0..3).map(|a| (at[a] - foot[a]).powi(2)).sum::<f64>().sqrt();
            // (how much of what they're good for is used: of the way the foot may go before the box's edge comes
            // into sight, and of how coarse they may be under the drone. As the sight's share of the reach, a cut
            // was 0.8 used as it was made, past NEAR_SOON: in every tick no other level was cut in, the first one
            // was cut again, a cut almost every frame of a dive (the smooth monkey's, 17 December 2026))
            let spare = scale * kept.reach - sight;
            let used = if spare > 0.0 { apart / spare } else { f64::INFINITY }
                .max((scale * kept.fine).max(apart) / (NEAR_COARSE * height));
            // (outgrown, but cut again only while this tick's cutting is within the substitution floor's
            // NEAR_RECUT_BUDGET: past it, drawn as it is till a later tick, its box a frame or two short of the
            // sight (a cut reaches NEAR_REACH sights, the view clip_end, a fifth less). Every coarse level's box
            // is the same size on the ground, so a dive outgrows them in the same tick: nine cut at once at the
            // smooth monkey's loop 24, 4 ms of the tick)
            // (and only while the foot is still in its box: one left far behind (a reset, a replay's seek) would
            // draw nothing under the drone, and its cover hide every coarser level (the review of 17 December))
            let put_off =
                used > 1.0 && apart < scale * kept.reach && self.spent > crate::sub_patches::NEAR_RECUT_BUDGET;
            self.put_off += put_off as usize;
            if put_off || used <= 1.0 && (used <= NEAR_SOON || cuts > 0) {
                (kept.placed, kept.waiting) = ((at, scale), false);
                return Some(kept.cover);
            }
        }
        let kinds: &[i64] = if sides == 3 { &[1, 2] } else { &[0] };
        fn of<'a>(motif: &'a [crate::map::OwnedBars], kinds: &[i64]) -> Vec<eternal_tide_engine::bars::Bars<'a>> {
            motif.iter().filter(|bars| kinds.contains(&bars.kind)).map(|bars| bars.borrowed()).collect()
        }
        let began = std::time::Instant::now();
        let (bars, cores) = (of(&map.outlined, kinds), map.cores.as_deref().map(|cores| of(cores, kinds)));
        // (the cells past the outlines' reach from the lattice point drawn with the cores alone, as a patch's)
        let far = cores.as_deref().map(|cores| (cores, Self::outlined_within(map)));
        // (finer by the level's number, so levels cut in one tick, the first, don't wear out in one)
        let fine_units = NEAR_FINE * height / (1u32 << d.rem_euclid(4)) as f64;
        self.cuts += 1;
        let found = eternal_tide_engine::ground::near(
            lattice.foot,
            square,
            fine_units / square.unit,
            &bars,
            far,
            sides == 3,
            Some(&lattice.foot_sides),
        );
        if !(found.inside > 0.0) {
            // (none of the face in the box: nothing of this level is drawn on it)
            if let Some((mut node, _)) = self.near.remove(&(d, face)).and_then(|kept| kept.node) {
                node.queue_free();
            }
            return None;
        }
        let mut mesh = MeshBuilder::default();
        let mut at = 0;
        for (&size, &code) in found.sizes.iter().zip(&found.codes) {
            // Each corner on the surface by its polynomial about the foot (Lattice::bent(): the cut is a piece of the
            // surface, kept as the drone flies on), its normal bent with it
            // (about where the curve was taken: its cells from the foot)
            let from = [lattice.curve_at[0] - lattice.foot[0], lattice.curve_at[1] - lattice.foot[1]];
            let polygon = &found.corners[at..at + size];
            let bent: Vec<_> = polygon.iter().map(|c| lattice.bent(c[0] - from[0], c[1] - from[1])).collect();
            let corners = polygon
                .iter()
                .zip(&bent)
                .map(|(c, (off, _))| [0, 1, 2].map(|a| (c[0] * lattice.eu[a] + c[1] * lattice.ev[a] + off[a]) as f32));
            at += size;
            let normals: Vec<Vector3> = bent
                .iter()
                .map(|&(_, [eu, ev])| {
                    // (over the larger side first: a coarse level's are far past a float's range squared)
                    let s = eu.iter().chain(&ev).fold(0.0f64, |m, x| m.max(x.abs())).max(1e-300);
                    let (eu, ev) = (eu.map(|x| x / s), ev.map(|x| x / s));
                    Vector3::new(
                        (eu[1] * ev[2] - eu[2] * ev[1]) as f32,
                        (eu[2] * ev[0] - eu[0] * ev[2]) as f32,
                        (eu[0] * ev[1] - eu[1] * ev[0]) as f32,
                    )
                    .normalized()
                })
                .collect();
            mesh.polygon_shaded(corners, &normals, coded(code as i64));
        }
        let data = mesh.finish();
        let made = data.mesh();
        let took = began.elapsed().as_secs_f64();
        self.spent += took;
        self.cut = (self.cut.0 + 1, self.cut.1 + took, self.cut.2 + found.sizes.len());
        let node = self.near.remove(&(d, face)).and_then(|kept| kept.node);
        self.near.insert(
            (d, face),
            Near {
                mesh: made,
                triangles: data.triangles(),
                world: today.world.clone(),
                levels: today.levels,
                foot,
                // (where the face's cells are too small for its square to go that far (near_square()), all the same: cut
                // again, it would go no further)
                reach: NEAR_REACH * sight,
                fine: fine_units,
                cover: found.cover,
                node,
                fresh: true,
                waiting: false,
                placed: (foot, 1.0),
            },
        );
        Some(found.cover)
    }

    /// The coarse levels drawn this frame placed, each in a node of its own (made when first wanted, with the built
    /// levels' material: `material` makes a level's), and the ones no longer drawn let go.
    pub fn place_near(
        &mut self,
        parent: &mut Node3D,
        camera: [f64; 3],
        placed: &[PlacedNear],
        ranks: &Ranks,
        material: &dyn Fn(i64) -> Gd<ShaderMaterial>,
    ) {
        let wanted: std::collections::BTreeSet<(i64, usize)> =
            placed.iter().map(|level| (level.d, level.face)).collect();
        self.near.retain(|key, kept| {
            if wanted.contains(key) || kept.waiting {
                return true;
            }
            if let Some((mut node, _)) = kept.node.take() {
                node.queue_free();
            }
            false
        });
        for (&(d, _), kept) in &mut self.near {
            let (node, _) = kept.node.get_or_insert_with(|| {
                let mut node = MeshInstance3D::new_alloc();
                let material = Ordered::new(material(d));
                node.set_material_override(&material.material);
                parent.add_child(&node);
                (node, material)
            });
            if kept.fresh {
                node.set_mesh(&kept.mesh);
                kept.fresh = false;
            }
            // (one waiting for the rest of its level's: its node made, not shown)
            if kept.waiting {
                node.set_visible(false);
            }
        }
        for level in placed {
            let Some(kept) = self.near.get_mut(&(level.d, level.face)) else { continue };
            let Some((node, material)) = kept.node.as_mut() else { continue };
            material.order(ranks.of(level.d));
            let (foot, scale) = kept.placed;
            let at = [0, 1, 2].map(|a| (foot[a] - camera[a]) as f32);
            // (past a float's range here, as Godot places it: not drawn. A spectator following a pilot many levels
            // down placed one so on joining, "Condition !v.is_finite()" in the log every frame, 14 December 2026)
            if !crate::placeable(&[at[0], at[1], at[2], scale as f32]) {
                node.set_visible(false);
                continue;
            }
            node.set_transform(sized(at, scale as f32));
            node.set_visible(true);
            self.triangles += kept.triangles;
        }
    }

    /// Each level drawn this frame as its node has it: its number, its material's draw order, and the node's size (a
    /// patch's cell, or how many times bigger a cut level's units are now): what the host's floor_drawn() adds to
    /// the built levels' for a test (tests/floor_order.gd)
    pub fn drawn(&self) -> Vec<(i64, f64, f64)> {
        let order = |node: &Gd<MeshInstance3D>| order_of(node.get_material_override());
        let mut out = Vec::new();
        for Slot { node, drawn, .. } in self.slots.iter().flatten() {
            if let (true, Some(d)) = (node.is_visible(), drawn.d) {
                out.push((d, order(node), node.get_transform().basis.col_a().length() as f64));
            }
        }
        for ((d, _), kept) in &self.near {
            if let Some((node, _)) = kept.node.as_ref().filter(|(node, _)| node.is_visible()) {
                out.push((*d, order(node), node.get_transform().basis.col_a().x as f64));
            }
        }
        out
    }

    /// Whether every mesh asked is made, and every cut: no level is drawn by another's meanwhile, nor by its build or
    /// patch till its cuts are there
    pub fn settled(&self) -> bool {
        self.meshes.settled() && !self.near.values().any(|cut| cut.waiting)
    }

    /// The levels drawn as patches this frame, each in a slot (a node of the map's, made when first wanted); the
    /// slots left over hidden. A patch cut at its face's sides, or bent by the surface's higher orders, takes a slot of
    /// another kind (clipped(), bent()).
    pub fn place(
        &mut self,
        parent: &mut Node3D,
        map: &Arc<Map>,
        lane: Option<&Lane>,
        placed: &[Placed],
        ranks: &Ranks,
    ) {
        let began = std::time::Instant::now();
        self.triangles = 0;
        self.meshes.tick();
        let mut used = [0usize; KINDS];
        for level in placed {
            // (the sides within a cell of the point: the engine's Lattice::sides)
            let keep = (0..4).filter(|&s| level.from[s] <= 1.0).fold(0u8, |bits, s| bits | 1 << s);
            let (mesh, triangles, given) = self.mesh(
                map,
                lane,
                (level.sides, level.radius, level.split, level.far, keep, level.outlined, level.stretch),
            );
            self.triangles += triangles;
            // (how far out the one given goes, and whether any side is nearer)
            let edge = cells_out(given.1, given.6) + 2.0;
            let clip = level.from.iter().any(|&side| side < edge).then_some(level.from);
            let edge = edge as f32;
            // (how far off each order puts the edge, cells: a patch they move by under a thousandth is bent without)
            let at_edge = |i: usize, c: Vector3| {
                let (a, b) = eternal_tide_engine::chart::HIGH[i];
                c.length() * edge.powi((a + b) as i32)
            };
            let high = level.high.filter(|high| (0..HIGH).any(|i| at_edge(i, high[i]) >= 1e-3));
            let is_bent = high.is_some();
            let kind = clip.is_some() as usize + 2 * is_bent as usize;
            let slot = used[kind];
            used[kind] += 1;
            if slot == self.slots[kind].len() {
                let mut material = ShaderMaterial::new_gd();
                material.set_shader(&self.shader(kind));
                let floor = map.colors.floor;
                material.set_shader_parameter("floor_color", &crate::linear_uniform(floor));
                let mut node = MeshInstance3D::new_alloc();
                node.set_material_override(&material);
                parent.add_child(&node);
                self.slots[kind].push(Slot { node, material: Ordered::new(material), drawn: Drawn::default() });
            }
            let Slot { node, material: ordered, drawn } = &mut self.slots[kind][slot];
            ordered.order(ranks.of(level.d));
            let material = &mut ordered.material;
            // (a side too far to matter as far as a float goes)
            let sides = |from: [f64; 4]| (from.map(|x| x.clamp(-1e30, 1e30) as f32), level.sides == 3);
            // (the mesh it has: the one given, its own or till that's made one in its place)
            let mut now = Drawn {
                d: Some(level.d),
                patch: given,
                shown: level.shown,
                curve: level.curve,
                high: high.unwrap_or_default(),
                curve_at: level.curve_at,
                clip: clip.map(sides),
            };
            if drawn.patch != now.patch || drawn.d.is_none() {
                node.set_mesh(&mesh);
            }
            if drawn.d != now.d {
                material.set_shader_parameter("table", &color_table(map, level.d));
            }
            if drawn.shown != now.shown || drawn.d.is_none() {
                material.set_shader_parameter("shown", &level.shown.to_variant());
            }
            // (the curve moves a little every frame as the foot does: sent again once what was sent would put the
            // patch's edge CURVE_STALE of its distance off; one that bends the edge by under a thousandth of a cell is
            // sent as none, once)
            if now.curve.iter().map(|c| 0.5 * c.length() * edge * edge).fold(0.0, f32::max) < 1e-3 {
                now.curve = [Vector3::ZERO; 3];
                now.curve_at = Vector2::ZERO;
            }
            let bends = |curve: [Vector3; 3], high: [Vector3; HIGH]| {
                curve.iter().map(|c| 0.5 * c.length() * edge * edge).sum::<f32>()
                    + if is_bent { (0..HIGH).map(|i| at_edge(i, high[i])).sum::<f32>() } else { 0.0 }
            };
            let change = bends(
                std::array::from_fn(|i| now.curve[i] - drawn.curve[i]),
                std::array::from_fn(|i| now.high[i] - drawn.high[i]),
            );
            // (the foot's move turns every order's own power of the way out: the bend's slope there, 6 at most)
            let slid = 6.0 * bends(now.curve, now.high) * (now.curve_at - drawn.curve_at).length() / edge;
            let moved = !(change + slid <= CURVE_STALE * edge);
            if moved || drawn.d != now.d {
                for (name, c) in [("curve_xx", now.curve[0]), ("curve_xy", now.curve[1]), ("curve_yy", now.curve[2])] {
                    material.set_shader_parameter(name, &c.to_variant());
                }
                material.set_shader_parameter("curve_at", &now.curve_at.to_variant());
                if is_bent {
                    material.set_shader_parameter("high", &PackedVector3Array::from(now.high.as_slice()).to_variant());
                }
            } else {
                // (what's on the material: the curve last sent)
                (now.curve, now.high, now.curve_at) = (drawn.curve, drawn.high, drawn.curve_at);
            }
            if let Some(([a, b, c, d], triangle)) = now.clip.filter(|_| now.clip != drawn.clip) {
                material.set_shader_parameter("face_sides", &Vector4::new(a, b, c, d).to_variant());
                material.set_shader_parameter("triangle_face", &triangle.to_variant());
            }
            *drawn = now;
            // (a level's lattice past a float's range here, as Godot places it: not drawn, as the near cuts above)
            let t = level.transform;
            let columns = [t.basis.col_a(), t.basis.col_b(), t.basis.col_c(), t.origin].map(|v| [v.x, v.y, v.z]);
            if !crate::placeable(columns.as_flattened()) {
                node.set_visible(false);
                continue;
            }
            node.set_transform(level.transform);
            node.set_visible(true);
        }
        for (slots, used) in self.slots.iter_mut().zip(used) {
            for slot in slots.iter_mut().skip(used) {
                slot.node.set_visible(false);
            }
        }
        (self.placing, self.meshing, self.meshed) =
            (began.elapsed().as_secs_f64(), self.meshes.spent, self.meshes.at_once);
    }
}

/// A patch's mesh's key: its face's sides, its radius in cells, its two splits, the sides kept and whether it's
/// outlined (patch_mesh())
type PatchKey = (usize, i64, u32, u32, u8, bool, i32);

/// The patch of `radius` cells round a lattice point of a face of so many sides, its bars in parts no more
/// than 2^-split of a cell across in the cells by the point (PATCH_NEAR) and 2^-far_split in the rest (the engine's
/// ground::split(): whole if 0), as a mesh's bytes: made once (Patches::mesh()), on a worker.
///
/// `keep`: a bit for each of the face's sides (the mesh's order) that runs within a cell of the point: only
/// the cells that reach the face's side of it are in the mesh. A drone over an edge or a corner has its point
/// on it at every level, and each face there got the whole patch to throw most of away: round a corner of
/// six triangles 17 million triangles a frame (the triangles' monkey from its start, 11 December 2026).
fn patch_mesh(
    map: &Map,
    sides: usize,
    radius: i64,
    split: u32,
    far_split: u32,
    keep: u8,
    outlined: bool,
    stretch: i32,
) -> crate::mesh_data::MeshData {
    // (a side a cell from the point at most: the cells two short of the point and beyond are past it)
    let kept = |i: i64, j: i64| {
        let bit = |s: u8| keep & (1 << s) != 0;
        if sides == 3 {
            !(bit(0) && j < -2) && !(bit(1) && i + j > 0) && !(bit(2) && i < -2)
        } else {
            !(bit(0) && j < -2) && !(bit(1) && i > 1) && !(bit(2) && j > 1) && !(bit(3) && i < -2)
        }
    };
    let kinds: &[i64] = if sides == 3 { &[1, 2] } else { &[0] };
    let away = |x: f64, y: f64| eternal_tide_engine::ground::away(x, y, sides == 3);
    let mut mesh = MeshBuilder::default();
    let [x, y] = steps(stretch);
    let near = if outlined { Patches::outlined_within(map) * 0.5 * (x + y) } else { 0.0 };
    let out_to = |step: f64| (radius as f64 / step).ceil() as i64;
    for i in -out_to(x) - 2..=out_to(x) + 1 {
        for j in -out_to(y) - 2..=out_to(y) + 1 {
            let far = away(x * (i as f64 + 0.5), y * (j as f64 + 0.5));
            // (every cell that comes within the radius: its middle up to its half diagonal further)
            if far > radius as f64 + past_middle(stretch) || !kept(i, j) {
                continue;
            }
            let motif = match map.cores.as_ref() {
                Some(cores) if far > near => cores,
                _ => &map.outlined,
            };
            let by_point = (-PATCH_NEAR..PATCH_NEAR).contains(&i) && (-PATCH_NEAR..PATCH_NEAR).contains(&j);
            let split = if by_point { split } else { far_split };
            for bars in motif.iter().filter(|bars| kinds.contains(&bars.kind)) {
                for (p, &count) in bars.counts.iter().enumerate() {
                    let corners = (0..count.max(0) as usize).map(|c| {
                        let at = 2 * (p * bars.width + c);
                        [bars.polygons[at] + i as f64, bars.polygons[at + 1] + j as f64]
                    });
                    // (the bar's code as the face's color: a byte, read back whole by the shader)
                    let code = (bars.codes[p].max(0) as f32 + 0.5) / 255.0;
                    let mut add = |part: &mut dyn Iterator<Item = [f64; 2]>| {
                        mesh.polygon(
                            part.map(|c| [c[0] as f32, c[1] as f32, 0.0]),
                            Vector3::new(0.0, 0.0, 1.0),
                            Color::from_rgba(code, 0.0, 0.0, 1.0),
                        );
                    };
                    if split == 0 {
                        add(&mut { corners });
                    } else {
                        let whole: Vec<[f64; 2]> = corners.collect();
                        for part in eternal_tide_engine::ground::split(&whole, 0.5f64.powi(split as i32)) {
                            add(&mut part.into_iter());
                        }
                    }
                }
            }
        }
    }
    mesh.finish()
}

/// How far a level drawn with no build may be off the surface (Patches::way())
#[derive(Clone, Copy, PartialEq)]
enum Bent {
    /// As far as is allowed, HOLD times that for one drawn so last tick
    Measured,
    /// ... and sunk as deep as that too: a patch last tick, till its cuts are there
    Held,
    /// However far, on its face: it has nothing else to be drawn by
    Any,
}

/// What a cells map's floor draws with no builds this tick (Patches::decide()): its levels drawn as patches and those
/// cut near the drone (level and face), the levels it needs no builds for, why the first left to the builds is, and
/// how many faces are near
pub(crate) struct Decided {
    pub patch_levels: Vec<PatchLevel>,
    pub near_levels: Vec<(i64, usize)>,
    pub left_why: String,
    pub unbuilt: std::collections::BTreeSet<i64>,
    pub faces_near: usize,
}

impl Patches {
    /// The levels drawn with no builds this tick: a cells map's, each where what's drawn of it stays inside the drone's
    /// face and on the surface (the engine's ground.rs). A level whose cells are small next to the sight is a patch of
    /// cells round its lattice point under the drone, as far as its build would reach; one whose cells are bigger is
    /// its bars near the drone cut to a box round the foot, and the levels coarser than one whose bar holds that box
    /// aren't drawn at all. A level with little room to spare (to a side of its face, or of its bend) is built as
    /// well, so the build is there by the time it can't be drawn this way. Out of lib.rs's tick (A1 step 0).
    /// `ahead`: the levels asked for that don't show yet; those that will be patches with room to spare are among the
    /// `unbuilt` too. `built`: whether a level's build was drawn last tick; `has_build`: whether it has one
    /// that can be.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn decide(
        &mut self,
        map: &Map,
        chart: &Chart,
        world: &Arc<World>,
        levels: i64,
        found: &Below,
        sight: f64,
        full: f64,
        height: f64,
        nearest: f64,
        wanted: &[(i64, f64, bool)],
        ahead: &[i64],
        built: &dyn Fn(i64) -> bool,
        has_build: &dyn Fn(i64) -> bool,
    ) -> Decided {
        // (this tick's cuts counted from none: reset in place() till 18 December 2026, which a tick that returned
        // early never reached, so the next began with the last one's count and budget spent, its early re-cuts off.
        // The code review of 17 December)
        self.cuts = 0;
        self.spent = 0.0;
        // (the cuts of a level still short of some are kept only while it's drawn some other way: marked again below)
        for cut in self.near.values_mut() {
            cut.waiting = false;
        }
        let mut patch_levels: Vec<PatchLevel> = Vec::new();
        let mut near_levels: Vec<(i64, usize)> = Vec::new();
        let mut left_why = String::new();
        let mut unbuilt = std::collections::BTreeSet::new();
        let mut patched = BTreeMap::new();
        let mut faces_near = 1;
        match self.feet(map, chart, world, levels, found, sight, full, height, nearest, wanted) {
            Ok((feet, mut known)) => {
                faces_near = feet.iter().map(|foot| foot.grounds.len()).sum();
                let today = Today::new(map, world, levels);
                // (on each part of the mesh, whether a bar holds the view there)
                let mut covered = vec![false; feet.len()];
                // (finest first: wanted's order. A level that doesn't show yet is only looked at: a build for one that
                // will be a patch is made for nothing. On the triangles monkey's slow dive four or five were, a tenth
                // of the builders' time in its first two seconds)
                let ahead = ahead.iter().map(|&d| (d, 0.0));
                for (d, shown) in ahead.chain(wanted.iter().map(|&(d, shown, _coarse)| (d, shown))) {
                    let early = shown <= 0.0;
                    if covered.iter().all(|&held| held) {
                        // (under a bar that holds the view: neither drawn nor built)
                        unbuilt.insert(d);
                        continue;
                    }
                    // How the level is drawn on each of the mesh's parts: on them all with no build, or left to its
                    // build, which is on them all
                    let mut ways = Vec::new();
                    let mut left = None;
                    for (which, foot) in feet.iter().enumerate().filter(|&(which, _)| !covered[which]) {
                        let known = if which == 0 { known.remove(&d) } else { None };
                        match known.unwrap_or_else(|| {
                            self.way(map, chart, foot, d, sight, full, height, nearest, Bent::Measured)
                        }) {
                            Ok(way) => ways.push(way),
                            Err(why) => {
                                // (one drawn with no build last tick stays drawn so, however bent, till its build is
                                // there: by a sharp smooth corner a level goes from room to spare to far too bent
                                // within a tick or two, and was drawn by nothing for as long as its build took, 7 to
                                // 23 frames of a dive to a smooth cone's tip. Never past its face's sides)
                                let part = map.mesh.part_of(foot.grounds[0].face);
                                let unbuilt = self.patched.contains_key(&(part, d)) || self.was_near(map, d, part);
                                if !early
                                    && unbuilt
                                    && !built(d)
                                    && !has_build(d)
                                    && let Ok(way) =
                                        self.way(map, chart, foot, d, sight, full, height, nearest, Bent::Any)
                                {
                                    if left_why.is_empty() {
                                        left_why = format!("{why} kept");
                                    }
                                    ways.push(Way { spare: false, ..way });
                                    continue;
                                }
                                left = Some(why);
                                break;
                            }
                        }
                    }
                    if let Some(why) = left {
                        if left_why.is_empty() && !early {
                            left_why = why;
                        }
                        continue;
                    }
                    if early {
                        let patch = |way: &Way| way.on.is_empty() || matches!(way.draw, Draw::Patch { .. });
                        if ways.iter().all(|way| way.spare && patch(way)) {
                            unbuilt.insert(d);
                        }
                        continue;
                    }
                    let open: Vec<usize> = (0..feet.len()).filter(|&which| !covered[which]).collect();
                    // A level newly cut near that something else drew till now, its build or a patch, has its first cuts
                    // made within NEAR_RECUT_BUDGET a tick, drawn as it was till every face's is there (the substitution
                    // floor's rule, sub_patches.rs). In a dive the coarse levels come to it together, each on every face
                    // about the foot: the smooth knot's four coarsest on nine faces each, 36 cuts in one tick, 43 to 53
                    // ms of a frame on the user's Mac and in their headset, 25 December 2026 (its levels too bent for a
                    // patch were built till that day, way()'s `sunk`)
                    let mut owed = false;
                    for (&which, way) in open.iter().zip(&mut ways) {
                        let foot = &feet[which];
                        let part = map.mesh.part_of(foot.grounds[0].face);
                        let cut = |near: &BTreeMap<(i64, usize), Near>, g: usize| {
                            near.get(&(d, foot.grounds[g].face)).is_some()
                        };
                        if !matches!(way.draw, Draw::Near) || way.on.iter().all(|&g| cut(&self.near, g)) {
                            continue;
                        }
                        // (what it's drawn by meanwhile; with nothing, it's all cut now)
                        let patch = if built(d) {
                            None
                        } else if self.patched.contains_key(&(part, d)) {
                            match self.way(map, chart, foot, d, sight, full, height, nearest, Bent::Held) {
                                Ok(way) if matches!(way.draw, Draw::Patch { .. }) => Some(way),
                                _ => continue,
                            }
                        } else {
                            continue;
                        };
                        for &g in &way.on {
                            if !cut(&self.near, g) && self.spent <= crate::sub_patches::NEAR_RECUT_BUDGET {
                                let (ground, lattice) = (&foot.grounds[g], &way.lattices[g]);
                                let square = near_square(lattice, sight);
                                let (face, sides, place) = (ground.face, ground.sides, ground.place);
                                self.near(map, &today, d, face, sides, lattice, place, &square, sight, nearest);
                            }
                        }
                        // (one none of whose face is in the box is cut in no time, and never there)
                        if way.on.iter().all(|&g| cut(&self.near, g))
                            || self.spent <= crate::sub_patches::NEAR_RECUT_BUDGET
                        {
                            continue;
                        }
                        match patch {
                            Some(patch) => {
                                for g in &way.on {
                                    if let Some(cut) = self.near.get_mut(&(d, foot.grounds[*g].face)) {
                                        cut.waiting = true;
                                    }
                                }
                                *way = patch;
                            }
                            None => owed = true,
                        }
                    }
                    if owed {
                        for (_, cut) in self.near.iter_mut().filter(|(key, _)| key.0 == d) {
                            cut.waiting = true;
                        }
                        if left_why.is_empty() {
                            left_why = format!(" ({d}: cuts to come)");
                        }
                        continue;
                    }
                    if ways.iter().all(|way| way.spare) {
                        unbuilt.insert(d);
                    }
                    for (which, Way { lattices, on, draw, .. }) in open.into_iter().zip(ways) {
                        let grounds = &feet[which].grounds;
                        match draw {
                            Draw::Patch { shapes, split, far, outlined } => {
                                for (g, (radius, stretch)) in on.into_iter().zip(shapes) {
                                    let lattice = lattices[g];
                                    patch_levels.push(PatchLevel {
                                        d,
                                        lattice,
                                        radius,
                                        stretch,
                                        shown,
                                        split,
                                        far,
                                        sides: grounds[g].sides,
                                        from: lattice.sides,
                                        outlined,
                                    });
                                    *patched.entry((map.mesh.part_of(grounds[g].face), d)).or_insert(false) |= outlined;
                                }
                            }
                            Draw::Near => {
                                // (held by a bar on every face it's on: nothing coarser is seen)
                                let (mut held, mut drawn) = (true, false);
                                for g in on {
                                    let ground = &grounds[g];
                                    if let Some(cover) = self.near(
                                        map,
                                        &today,
                                        d,
                                        ground.face,
                                        ground.sides,
                                        &lattices[g],
                                        ground.place,
                                        &near_square(&lattices[g], sight),
                                        sight,
                                        nearest,
                                    ) {
                                        near_levels.push((d, ground.face));
                                        held &= cover;
                                        drawn = true;
                                    }
                                }
                                covered[which] = drawn && held;
                            }
                        }
                    }
                }
            }
            Err(error) => godot_warn!("ErSurfaceMap: the ground: {error:?}"),
        }
        self.patched = patched;
        Decided { patch_levels, near_levels, left_why, unbuilt, faces_near }
    }

    /// The drone's foot with the faces near it, and the point nearest it, with those near that, of each thing else of
    /// the mesh that comes by: another part of it, or its own folded back (the far wall of a narrow gap, joined to the
    /// drone's only far off). As far off as the levels that need no build under the drone reach, the rest being left to
    /// their builds on all of it. (Of the monkey's three parts all are in sight till some 12 halvings: as far as the
    /// sight on each, a tick took 0.8 ms more for a dozen faces a part no level was drawn on, 25 December 2026.) And how
    /// the levels are drawn under the drone (way()).
    #[allow(clippy::too_many_arguments)]
    fn feet(
        &self,
        map: &Map,
        chart: &Chart,
        world: &Arc<World>,
        levels: i64,
        found: &Below,
        sight: f64,
        full: f64,
        height: f64,
        nearest: f64,
        wanted: &[(i64, f64, bool)],
    ) -> Result<(Vec<Foot>, BTreeMap<i64, Result<Way, String>>), Stop> {
        let near = |at: &Below, reach: f64| map.asked(|| grounds(&map.mesh, chart, world, levels, map.k, at, reach));
        let mut feet = vec![Foot { grounds: near(found, GROUND_REACH * sight)?, off: 0.0 }];
        let known: BTreeMap<i64, Result<Way, String>> = wanted
            .iter()
            .map(|&(d, ..)| (d, self.way(map, chart, &feet[0], d, sight, full, height, nearest, Bent::Measured)))
            .collect();
        let reach = known
            .values()
            .flatten()
            .map(|way| match way.draw {
                // (its cells may be twice as big there; bigger yet, the level is left to its build)
                Draw::Patch { ref shapes, .. } => {
                    let reach = |&(radius, stretch): &(i64, i32)| {
                        (radius as f64 + PATCH_ROOM) * across(&way.lattices[0], stretch)
                    };
                    2.0 * shapes.first().map_or(0.0, reach)
                }
                Draw::Near => f64::INFINITY,
            })
            .fold(0.0, f64::max);
        let foot = found.foot.map(|x| world.rho * x);
        let off = reach.min(sight);
        let more = map.asked(|| {
            let mut others = Others::new(&map.mesh, chart, &map.search, world, foot, off)?;
            let mut more: Vec<Foot> = Vec::new();
            let on = |foot: &Foot, face: usize| foot.grounds.iter().any(|ground| ground.face == face);
            while let Some(there) = others.next(&|face| feet.iter().chain(&more).any(|foot| on(foot, face)))? {
                let reach = reach.min(GROUND_REACH * sight);
                let mut grounds = grounds(&map.mesh, chart, world, levels, map.k, &there.at, reach)?;
                // (a face is drawn on from the first foot it's near)
                grounds.retain(|ground| !feet.iter().chain(&more).any(|foot| on(foot, ground.face)));
                more.push(Foot { grounds, off: there.off });
            }
            Ok(more)
        });
        feet.extend(more?);
        Ok((feet, known))
    }

    /// Whether level d was cut near on that part of the mesh last tick
    fn was_near(&self, map: &Map, d: i64, part: usize) -> bool {
        self.near.keys().any(|&(level, face)| level == d && map.mesh.part_of(face) == part)
    }

    /// How level d is drawn on one of the mesh's parts with no build, or why it can't be (empty where its lattice has no
    /// place): a patch, or its bars near the foot there, by how bent it may be (`may`). Over faces far longer than
    /// they're wide its patch is as far both ways (stretch()); or where that doesn't fit, over the faces beside them or
    /// the surface's bend, as many cells each way, so that no more levels are left to their builds there than elsewhere
    #[allow(clippy::too_many_arguments)]
    fn way(
        &self,
        map: &Map,
        chart: &Chart,
        foot: &Foot,
        d: i64,
        sight: f64,
        full: f64,
        height: f64,
        nearest: f64,
        may: Bent,
    ) -> Result<Way, String> {
        let by =
            |stretches: &[i32]| self.way_stretched(stretches, map, chart, foot, d, sight, full, height, nearest, may);
        let stretches: Vec<i32> = foot.grounds.iter().map(stretch).collect();
        let way = by(&stretches);
        if stretches.iter().all(|&stretch| stretch == 0) || way.as_ref().is_ok_and(|way| way.spare) {
            return way;
        }
        match (way, by(&vec![0; stretches.len()])) {
            (Ok(way), Ok(round)) => Ok(Way { spare: round.spare, ..way }),
            (Ok(way), Err(_)) => Ok(way),
            (Err(_), round) => round,
        }
    }

    /// [`Patches::way`], its patch stretched so on each of the foot's faces
    #[allow(clippy::too_many_arguments)]
    fn way_stretched(
        &self,
        stretches: &[i32],
        map: &Map,
        chart: &Chart,
        foot: &Foot,
        d: i64,
        sight: f64,
        full: f64,
        height: f64,
        nearest: f64,
        may: Bent,
    ) -> Result<Way, String> {
        let grounds = &foot.grounds;
        let part = map.mesh.part_of(grounds[0].face);
        // (how far the surface may stray from a level's plane so far out: a share of that distance)
        let allowed = |reach: f64| PATCH_FLAT * map.constants.measures[0] * reach.max(height);
        // The level on each face near the foot (its own first)
        let lattices: Vec<Lattice> = grounds.iter().map(|ground| ground.level(d)).collect();
        let drawable = |l: &Lattice| {
            let curve = if may == Bent::Any { &l.curve[..] } else { &[] };
            [l.origin, l.eu, l.ev].iter().chain(curve).flatten().all(|x| x.is_finite())
        };
        if !lattices.iter().all(drawable) {
            return Err(String::new());
        }
        let cell = across(&lattices[0], stretches[0]);
        // (as far as the sight from the foot, which is up to a cell's half diagonal from the point)
        let cells = sight / cell + 0.75;
        // (a level cut near last frame drawn as a patch again only past PATCH_BACK times the cells: a
        // drone hovering where a level is handed from one to the other otherwise flips it back and forth)
        let was_near = self.was_near(map, d, part);
        let was_patch = self.patched.contains_key(&(part, d));
        let least = if was_near { PATCH_BACK * PATCH_LEAST } else { PATCH_LEAST };
        let whole = cells >= least || cells >= full;
        // (a part off the drone's foot is in the level's reach round that foot only so far round its own point)
        let (off, reach) = (foot.off / cell, cells.min(full));
        if whole && off >= reach {
            return Ok(Way { lattices, on: Vec::new(), draw: Draw::Near, spare: true });
        }
        // (a level too bent for a patch is cut near as well, while its cut holds: past PATCH_SPLIT_MOST
        // halvings its flat parts under the drone sag below the map's own surface, drawn PLAIN_BEHIND
        // behind, and the whole level is hidden by it till its cells are big enough to be cut: levels 2 to 4
        // of the smooth knot for two or three loops of every dive, and a jump of 4.6 and 7.4% of the picture
        // as one came back where a wide bar of it was in view (2 dives in 39, 21 December 2026). A cut's
        // parts by the drone are as fine as its height wants, but coarser than a patch's further out: so no
        // sooner than that)
        let bend = (0..grounds.len())
            .filter(|&g| face_within(&lattices[g].foot_sides, grounds[g].sides == 3, FOOT_BY))
            .map(|g| lattices[g].bend)
            .fold(0.0, f64::max);
        let sag = bend / 4.0 * 0.25f64.powf(PATCH_SPLIT_MOST);
        let deep = match (may, was_near) {
            (Bent::Held, _) => crate::sub_patches::HOLD,
            (Bent::Any, _) if was_patch => f64::INFINITY,
            (_, true) => 1.0 / PATCH_BACK,
            _ => 1.0,
        };
        let sunk = sag > deep * PATCH_SAG * crate::PLAIN_BEHIND * nearest;
        // (the faces its cut is on, if it may be cut near)
        let square_on = |g: usize| near_square(&lattices[g], sight);
        let cut_on: Vec<usize> = if whole && !sunk {
            Vec::new()
        } else {
            (0..grounds.len()).filter(|&g| grounds[g].in_square(&lattices[g], &square_on(g))).collect()
        };
        // (a level cut near last frame kept so while its bend is up to the substitution floor's HOLD
        // times what's allowed, one that wasn't up to what's allowed: each tick measured afresh, a
        // level at the limit went from its cut to its build and back, and as the dive came down every
        // coarse level's box, the same size on the ground, passed in the same tick. Its room to the
        // face's sides isn't held: past them the cut isn't the surface.)
        let cut_fits = |spare: f64, held: f64| {
            // (a cut bent about the foot, where it's cut, as a patch is)
            cut_on.iter().all(|&g| {
                let (ground, lattice, square) = (&grounds[g], &lattices[g], square_on(g).wider(spare));
                ground.has_room(lattice, &square)
                    && !ground.cut_strays(chart, d, lattice, &square, held * allowed(square.reach()))
            })
        };
        let held = |was: bool| match may {
            Bent::Any => f64::INFINITY,
            _ if was => crate::sub_patches::HOLD,
            _ => 1.0,
        };
        let held_near = held(was_near);
        if whole && !(sunk && cells < full && cut_fits(1.0, held_near)) {
            let reach = if off > 0.0 { (reach * reach - off * off).sqrt() } else { reach };
            let radius = reach.ceil().min(full);
            // (each face's as far as the foot's, by the cells there; where it or that one is stretched, by its own)
            let round = |g: usize| stretches[g] == 0 && stretches[0] == 0;
            let cell_on = |g: usize| if round(g) { cell } else { across(&lattices[g], stretches[g]) };
            let shapes: Vec<(f64, i32)> = (0..grounds.len())
                .map(|g| {
                    if round(g) {
                        return (radius, 0);
                    }
                    let (out_to, off) = (sight / cell_on(g) + past_middle(stretches[g]), foot.off / cell_on(g));
                    ((out_to.min(full).powi(2) - off * off).max(0.0).sqrt().ceil().min(full), stretches[g])
                })
                .collect();
            // (a patch's cells reach two past its radius: the faces any of it is on)
            let on: Vec<usize> = (0..grounds.len())
                .filter(|&g| match shapes[g] {
                    (radius, 0) => face_within(&lattices[g].sides, grounds[g].sides == 3, radius + 2.0),
                    shape => grounds[g].in_patch(&lattices[g], &patch_round(shape, 2.0)),
                })
                .collect();
            // (a level drawn as a patch last tick kept so while its bend is up to the substitution floor's
            // HOLD times what's allowed, as a near cut is: the one rule, sub_patches.rs)
            let held = held(was_patch);
            let fits = |spare: f64, held: f64| {
                // (the patch bent by all of the surface's polynomial: off it only where it reaches past the
                // piece of the surface that's of)
                on.iter().all(|&g| {
                    let (lattice, (radius, stretch)) = (&lattices[g], shapes[g]);
                    let (r, allowed) = (radius + spare, held * allowed((radius + spare) * cell_on(g)));
                    if stretch != 0 {
                        // (so many of its narrow side's cells to spare both ways: the long ones are past the sight)
                        let room =
                            Square::stretched(radius + spare * 0.5f64.powf(0.5 * stretch.abs() as f64), steps(stretch));
                        return grounds[g].patch_fits(
                            chart,
                            d,
                            lattice,
                            &room,
                            &patch_round(shapes[g], spare),
                            allowed,
                        );
                    }
                    lattice.room >= r && !grounds[g].strays(chart, d, lattice, r, [0.0; 2], allowed)
                })
            };
            if !fits(1.0, held) {
                let worst =
                    on.iter().map(|&g| lattices[g]).min_by(|a, b| a.room.total_cmp(&b.room)).unwrap_or(lattices[0]);
                return Err(format!(
                    " ({d}: {:.3} cells to a side for {radius}, bent {:.2e} of {:.2e})",
                    worst.room,
                    worst.stray(radius + 1.0, [0.0; 2]),
                    allowed((radius + 1.0) * cell)
                ));
            }
            // (its bars in parts by the drone's height, PATCH_PIECE, and by the surface's bend: the
            // shader bends a part's corners onto the surface and the part is flat between them, off
            // the surface by the bend (a cell out: times the square of the cells out) across its half
            // diagonal. By the point, no more than a bar may stray under the drone, the map's
            // bar_flatness of the height; further out, PATCH_NEAR, no more than keeps it over the
            // map's own surface, drawn behind by PLAIN_BEHIND of the distance and up to half of that
            // off itself (plain.rs). Each up to its most: a level that wants more is drawn so still,
            // not left to its build, which a level drawn as a patch till then hasn't got)
            let bend = on.iter().map(|&g| lattices[g].bend).fold(0.0, f64::max);
            let halvings = |stray: f64| ((bend / (2.0 * stray)).log2() / 2.0).ceil().max(0.0);
            let split = (norm3(lattices[0].eu).max(norm3(lattices[0].ev)) / (PATCH_PIECE * nearest))
                .log2()
                .ceil()
                .max(halvings(map.constants.measures[0] * nearest))
                .min(PATCH_SPLIT_MOST);
            let far = halvings(0.5 * crate::PLAIN_BEHIND * nearest).min(PATCH_FAR_MOST).min(split);
            // (outlined where the drone is within the outlines' reach of its cells, as a build is
            // (cell_floor.rs, build_ask_held()); and one flat enough for the surface's second order alone
            // always, as it was when only those were patches. Held so while either is nearly so)
            let was = self.patched.get(&(part, d)) == Some(&true);
            let [x, y] = steps(stretches[0]);
            let (near, flat) = if was { (PATCH_BACK, crate::sub_patches::HOLD) } else { (1.0, 1.0) };
            let outlined = height.hypot(foot.off) < near * Self::outlined_within(map) * 0.5 * (x + y) * cell
                || on.iter().all(|&g| {
                    lattices[g].stray_in(&patch_round(shapes[g], 1.0))
                        <= flat * allowed((shapes[g].0 + 1.0) * cell_on(g))
                });
            let spare = fits(PATCH_ROOM, 1.0);
            let shapes = on.iter().map(|&g| (shapes[g].0 as i64, shapes[g].1)).collect();
            let draw = Draw::Patch { shapes, split: split as u32, far: far as u32, outlined };
            return Ok(Way { lattices, on, draw, spare });
        }
        if !cut_fits(1.0, held_near) {
            let worst = cut_on
                .iter()
                .copied()
                .min_by(|&a, &b| lattices[a].foot_room.total_cmp(&lattices[b].foot_room))
                .unwrap_or(0);
            let (lattice, square) = (lattices[worst], square_on(worst));
            return Err(format!(
                " ({d}: {:.3} cells to a side for {:.3}, bent {:.2e} of {:.2e})",
                lattice.foot_room,
                square.half,
                lattice.stray(square.half, lattice.foot),
                allowed(square.reach())
            ));
        }
        let spare = cut_fits(2.0, 1.0);
        Ok(Way { lattices, on: cut_on, draw: Draw::Near, spare })
    }
}

/// A level is drawn as a patch where the surface strays from the patch's plane by no more than this share of what a
/// bar may stray (the map's bar_flatness of the patch's reach, or of the drone's height where that's more)
pub(crate) const PATCH_FLAT: f64 = 0.25;
/// How far off a patch's edge may be by a curve sent some frames ago, a share of its distance: a fifth of what the patch
/// may stray (PATCH_FLAT of the maps' bar_flatness)
const CURVE_STALE: f32 = 1e-4;
/// A level drawn as a patch is built as well once it has fewer cells than this to spare
pub(crate) const PATCH_ROOM: f64 = 4.0;
/// A level is a patch of whole cells if its patch is at least this many cells out, and its bars cut to a box round
/// the foot if its cells are bigger: a patch's corners are a float's digits from its lattice point, up to a cell's
/// half diagonal from the drone, so under a sight from it at most (a level a million sights across is drawn too).
/// The levels cut are the ones of a few cells in sight, a few hundred polygons each: they're cut again every few
/// levels of a dive, or seconds of flight (Patches::near()), and with the levels of up to eight cells out among
/// them that was 4,000 polygons and over a millisecond a cut, most ticks.
const PATCH_LEAST: f64 = 2.5;
/// ... and a level cut near drawn as a patch again once its patch is this many times PATCH_LEAST out
pub(crate) const PATCH_BACK: f64 = 1.25;
/// A patch's bars are in parts no more than this many of the drone's heights across (halved till they are:
/// ground::split()), so each part under the drone has its corners near (see ground::near()): a part's corners that
/// far off are a float's digits of it out under the drone, 0.04% of the height at most. (1024 while the levels were
/// pushed apart in depth, 0.06% a level; 4 times that with the stencil's order, the pictures the same pixel for
/// pixel at seven held moments of three flights, 5 to 9% fewer triangles, 0.3 ms of the headset's GPU a frame at the
/// user's Penrose monkey's slow moment, 17 December 2026.)
///
/// And no more than the surface's bend lets a flat part span (decide()): by the height alone, a coarse level's patch
/// in a dive's first loops, the surface still bent under it, had parts thousands of heights long whose middles were
/// under the surface, hidden by it: handed from its build to a patch and on to its near cut, the level's widest bars
/// were out of the picture for the few frames between (4 to 10% of it, the smooth monkey's and knot's slow dives at
/// loops 17 to 26, one dive in four; taken for the patch's reach past its cut's box till 18 December 2026).
pub(crate) const PATCH_PIECE: f64 = 4096.0;
/// The cells this many each way from a patch's point have their parts as fine as a bar under the drone wants (it's
/// over one of the four at the point: PatchLevel's split); the rest only as fine as keeps them in the picture (far):
/// every cell cut as the ones under the drone was three to five times the triangles for a moment (the smooth knot's
/// 280,000 were 800,000)
const PATCH_NEAR: i64 = 2;
/// The most halvings of a patch's parts by the point (4^5 parts a cell, 16 cells) and further out (four times the
/// parts, every other cell): the triangles a patch may cost. A level bent past them, a dive's first loops' coarsest
/// patch, is drawn with parts that long still.
pub(crate) const PATCH_SPLIT_MOST: f64 = 5.0;
const PATCH_FAR_MOST: f64 = 1.0;
/// A level is too bent for a patch once its finest parts sag by this share of the room they have over the map's own
/// surface (PLAIN_BEHIND of the height): a part's sag is a quarter of the bend across a cell, times its size squared ...
const PATCH_SAG: f64 = 0.9;
/// ... on the drone's face, and on one across a side this share of a cell from the foot: a patch's finest part
const FOOT_BY: f64 = 1.0 / 32.0;
/// The faces across the sides of the drone's that are within this many sights of the foot are drawn with it
/// (ground::grounds()): as far as the coarsest patch and its cells to spare reach (PATCH_ROOM), and a cut level's
/// box twice over
pub(crate) const GROUND_REACH: f64 = 4.5;
/// A level drawn as a patch this tick, on one of the faces near the drone: its lattice there, the patch (its
/// radius in cells, its bars' split, the face's sides) and the face's sides from its point where it's cut at them
pub(crate) struct PatchLevel {
    pub d: i64,
    pub lattice: Lattice,
    pub radius: i64,
    /// ... and how much further it goes one way than the other (stretch())
    pub stretch: i32,
    pub shown: f64,
    /// Its bars' parts 2^-split of a cell across at most in the cells by the point (PATCH_NEAR), 2^-far further out
    /// (decide())
    pub split: u32,
    pub far: u32,
    pub sides: usize,
    /// How far its point is from each of them, in cells
    pub from: [f64; 4],
    /// Whether its cells within the outlines' reach (outlined_within()) of its point are outlined
    pub outlined: bool,
}
/// Where the levels are placed on one of the mesh's parts, or a fold of it (Patches::feet()): its faces near the point
/// there (the one it's on first), and how far the point is from the drone's foot (map units: 0, the drone's own)
struct Foot {
    grounds: Vec<Ground>,
    off: f64,
}
/// How a level is drawn on one of the mesh's parts with no build (Patches::way()): its lattice on each of the faces near
/// the foot there, which of them it's drawn on, and whether it has room to spare, so needs no build as well
struct Way {
    lattices: Vec<Lattice>,
    on: Vec<usize>,
    draw: Draw,
    spare: bool,
}
/// ... as a patch of so many cells round its lattice point, its bars split so and outlined or not (PatchLevel's), or as
/// its bars near the foot
enum Draw {
    Patch { shapes: Vec<(i64, i32)>, split: u32, far: u32, outlined: bool },
    Near,
}
/// What a coarse level's bars near the foot are cut out to: the sight and a quarter each way in the map, however long
/// its cells are either way there, and no more of them than STRETCH_MOST times as many of the longer side's each way.
/// It's cut again once the drone has flown that quarter, or sooner for its depth, Patches::near(). (Till 1 January 2027
/// as many cells one way as the other: a face 10 times as long as it's wide had its bars end at half the sight)
fn near_square(lattice: &Lattice, sight: f64) -> Square {
    let longer = norm3(lattice.eu).max(norm3(lattice.ev)).max(1e-300);
    let most = crate::sub_patches::STRETCH_MOST * NEAR_REACH * sight / longer;
    lattice.square(NEAR_REACH * sight, most.min(WIDEST))
}

/// How many times as many cells a patch goes one way of a face's lattice as the other, as a power of 2, over 0 for more
/// along its first: 0, a round patch, but where a face's cells are some 4 times as long as they're wide or more
/// (UNLIKE). There one as wide both ways on the map, of as many cells as a round one of its radius: till 1 January 2027
/// it was as many cells each way, and on a face ten times as long as it's wide every level ended at a tenth of the
/// sight the narrow way, its widest bars too. (A triangle's lattice has three ways: always 0. Over STRETCH_MOST a level's
/// patch would be wanted past the faces known round the foot, GROUND_REACH)
fn stretch(ground: &Ground) -> i32 {
    let unlike = (norm3(ground.ev) / norm3(ground.eu)).log2();
    if ground.sides == 4 && (UNLIKE..f64::INFINITY).contains(&unlike.abs()) {
        unlike.round().clamp(-STRETCH_MOST, STRETCH_MOST) as i32
    } else {
        0
    }
}
const UNLIKE: f64 = 2.0;
const STRETCH_MOST: f64 = 6.0;

/// How long a cell of a patch so stretched is each way, in its radius's units
fn steps(stretch: i32) -> [f64; 2] {
    [2f64.powf(-0.5 * stretch as f64), 2f64.powf(0.5 * stretch as f64)]
}

/// How many cells out a patch goes, the way it goes furthest
fn cells_out(radius: i64, stretch: i32) -> f64 {
    let [x, y] = steps(stretch);
    radius as f64 / x.min(y)
}

/// A little more than the half diagonal of a cell of a patch so stretched, in its radius's units
fn past_middle(stretch: i32) -> f64 {
    let [x, y] = steps(stretch);
    0.75 + 0.5 * (x.hypot(y) - 1f64.hypot(1.0))
}

/// How long a patch's radius's unit is on the map: one that isn't stretched, a cell's longer side
fn across(lattice: &Lattice, stretch: i32) -> f64 {
    let [x, y] = steps(stretch);
    (norm3(lattice.eu) / x).max(norm3(lattice.ev) / y).max(1e-300)
}

/// A patch's radius each way, and so many of its cells more
fn patch_round((radius, stretch): (f64, i32), more: f64) -> Square {
    Square::stretched(1.0, steps(stretch).map(|step| step / (radius + more * step)))
}

/// Whether any of a face is in the box `reach` cells each way about a point: its sides from there (the engine's
/// Lattice::sides, or foot_sides). A triangle's long side is counted along both of the lattice's ways at once: the box's
/// corner nearest it is the one to hold, of the box's part within the two short sides. (Each side held by itself, the
/// long one at twice the reach, as it was till 18 December 2026, a box past an end of the long side was taken as on
/// the face: a level cut there every tick and found empty, its `cuts > 0` cutting every other level early.)
fn face_within(sides: &[f64; 4], triangle: bool, reach: f64) -> bool {
    if triangle {
        sides[0] > -reach && sides[2] > -reach && (-sides[2]).max(-reach) + (-sides[0]).max(-reach) < sides[1]
    } else {
        (0..4).all(|s| sides[s] > -reach)
    }
}
fn norm3(a: V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

#[cfg(test)]
mod tests {
    use super::face_within;

    /// The levels' draw orders: finest first whatever the drone does, from 1 to 126, and a level's own kept from frame
    /// to frame but where they run out
    #[test]
    fn a_level_keeps_its_draw_order_as_the_drone_passes_levels() {
        let mut ranks = super::Ranks::default();
        let mut last = std::collections::BTreeMap::new();
        let mut renumbered = 0;
        // Down 1,000 levels, 55 drawn (one left out here and there), back up, and to another depth at once
        for step in (0..1000).chain((0..1000).rev()).chain([600, 20, 21]) {
            let levels: Vec<i64> = (step..step + 55).rev().filter(|d| d % 17 != 3).collect();
            ranks.draw(levels.iter().copied());
            let now: std::collections::BTreeMap<i64, i32> = levels.iter().map(|&d| (d, ranks.of(d))).collect();
            assert!(levels.windows(2).all(|w| now[&w[0]] < now[&w[1]]), "not finest first at {step}: {now:?}");
            assert!(now.values().all(|k| (1..=126).contains(k)), "past the range at {step}: {now:?}");
            renumbered += usize::from(last.iter().any(|(d, k)| now.get(d).is_some_and(|n| n != k)));
            last = now;
        }
        assert!(renumbered <= 30, "numbered again {renumbered} times in 2,000 levels passed");
        // More levels than orders: finest first, the coarsest sharing the last
        ranks.draw(0..200);
        assert_eq!([199, 75, 74, 0].map(|d| ranks.of(d)), [1, 125, 126, 126]);
        // None drawn, above the map's own size too: nothing to number, those there before keep theirs
        ranks.draw([-20, -30].into_iter());
        let before = ranks.of(-20);
        ranks.draw(std::iter::empty());
        assert_eq!(ranks.of(-20), before);
    }

    /// A stretched patch's cells: as far on the map one way as the other, whichever way they're longer, and about as many
    /// as a round one's; and one not stretched is the round one
    #[test]
    fn a_stretched_patch_is_as_wide_both_ways() {
        let cells = |radius: f64, stretch: i32| {
            let [x, y] = super::steps(stretch);
            let most = (radius / x.min(y)) as i64 + 3;
            let far = |i: i64, j: i64| (x * (i as f64 + 0.5)).hypot(y * (j as f64 + 0.5));
            let (mut count, mut furthest) = (0, [0i64; 2]);
            for (i, j) in (-most..most).flat_map(|i| (-most..most).map(move |j| (i, j))) {
                if far(i, j) <= radius + super::past_middle(stretch) {
                    (count, furthest) = (count + 1, [furthest[0].max(i + 1), furthest[1].max(j + 1)]);
                }
            }
            (count as f64, furthest.map(|f| f as f64))
        };
        assert_eq!((super::steps(0), super::past_middle(0)), ([1.0, 1.0], 0.75));
        for radius in [3.0, 9.0, 13.0] {
            let (round, [out_to, _]) = cells(radius, 0);
            assert!(out_to >= radius);
            for stretch in [-5, -4, -3, -2, 2, 3, 4, 5] {
                let (count, furthest) = cells(radius, stretch);
                let [x, y] = super::steps(stretch);
                assert!(furthest[0] * x >= radius && furthest[1] * y >= radius, "{radius} {stretch}: {furthest:?}");
                assert_eq!(furthest[0] > furthest[1], stretch > 0);
                assert!(count < 2.5 * round, "{radius} {stretch}: {count} cells, {round} in a round one");
            }
        }
    }

    /// face_within() against a look at the box point by point: a triangle's and a square's sides from points on the
    /// face, beside each side and past each corner. (Past an end of a triangle's long side the sides held one by one
    /// took the box as on the face: [5, -1.8, -0.5] at a reach of 1.)
    #[test]
    fn a_face_in_a_box() {
        assert!(!face_within(&[5.0, -1.8, -0.5, f64::INFINITY], true, 1.0));
        const STEPS: i32 = 80;
        let mut seen = [0usize; 2];
        for case in 0..4000u32 {
            // (a spread of numbers in -3..9, no two cases alike)
            let number = |k: u32| {
                ((case.wrapping_mul(2654435761).wrapping_add(k.wrapping_mul(40503)) >> 8) % 12001) as f64 / 1000.0 - 3.0
            };
            let triangle = case % 2 == 0;
            let reach = 0.25 + 0.5 * (case % 7) as f64;
            // (the point from the face's first corner, and the face's size: 0.5 to 6.5 cells)
            let (x, y, size) = (number(1), number(2), 0.5 + (number(3) + 3.0) / 2.0);
            let sides = if triangle { [y, size - x - y, x, f64::INFINITY] } else { [y, size - x, size - y, x] };
            // (how far the box's best point is inside the face, or outside it: under a step, the look can't tell)
            let mut most = f64::NEG_INFINITY;
            for i in 0..=STEPS {
                for j in 0..=STEPS {
                    let (x, y) =
                        (reach * (2.0 * i as f64 / STEPS as f64 - 1.0), reach * (2.0 * j as f64 / STEPS as f64 - 1.0));
                    let inside = if triangle {
                        (y + sides[0]).min(sides[1] - x - y).min(x + sides[2])
                    } else {
                        (y + sides[0]).min(sides[1] - x).min(sides[2] - y).min(x + sides[3])
                    };
                    most = most.max(inside);
                }
            }
            if most.abs() < 4.0 * reach / STEPS as f64 {
                continue;
            }
            assert_eq!(face_within(&sides, triangle, reach), most > 0.0, "case {case}: {sides:?} at {reach}, {most}");
            seen[(most > 0.0) as usize] += 1;
        }
        assert!(seen[0] > 500 && seen[1] > 500, "{seen:?}");
    }
}
