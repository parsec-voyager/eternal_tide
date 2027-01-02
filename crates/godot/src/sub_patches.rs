//! A substitution map's floor levels drawn with no builds (the engine's sub_ground.rs): each level its rule's
//! supertiles, a mesh a kind and mirroring made once, placed every frame at the tiles of the level `j` coarser near
//! the drone; a level whose tiles are bigger than the sight its bars cut near the foot on the spot (as a cells map's
//! coarse levels are: patches.rs).
//!
//! The tiles near the foot are kept a level each (a rung: sub_ground::Rung), cut from the level above when the foot
//! has left what they cover, in the world they were cut in and placed in today's as the drone loops (the map's
//! places, kept through loops). A level's supertiles are a node a mesh on all its faces, the rung's tiles near the foot
//! its instances (a face's written again only when the rung is cut again, or the foot has moved a share of the level's
//! radius, or of a tile where the bars by the foot are cut finer: BY_FOOT); each face's place about the camera, its
//! tangents and curve are its row of a texture sent every frame. The patches' material draws them: a bar's code read
//! against the level's colors.
//!
//! How a level is drawn, and when that changes: one rule for both floors (this one and a cells map's, patches.rs),
//! each tick, the levels finest first.
//!
//! ```text
//!                 many tiles / cells in sight                    few (under SUPER_LEAST / PATCH_LEAST)
//!   WHOLE  (supertiles, or a patch of whole cells)  <------>  NEAR CUT  (its bars cut to a box round the foot)
//!      ^      back to WHOLE only past PATCH_BACK times the least      |
//!      |                                                              |  a bar of it holds the whole box
//!      |  bend within what's allowed                                  v
//!      |  (HOLD times it for a level drawn so last frame)          NOTHING for every coarser level (unbuilt)
//!      v
//!   BUILT  (the engine's builds: settle())
//! ```
//!
//! - A level is drawn without builds (whole or near) while the surface's bend over what it draws strays by no more
//!   than what's allowed (PATCH_FLAT of a bar's stray, at that reach), HOLD times that for one drawn so last frame;
//!   past it, by its build. Room to the face's sides is never held: past them what's drawn isn't the surface.
//! - What stands in: a level with little to spare (SPARE of what's allowed; PATCH_ROOM cells; a cut's box twice
//!   over) is built as well, its build not drawn while it's drawn some other way, so it's there when it's needed.
//! - A near cut is made when the level is first drawn near, kept while it serves (the foot within the part of its
//!   box past the sight, its finest part under NEAR_COARSE heights; here also its own stray within HOLD), made again
//!   once it doesn't (a cells map's ahead of that too, NEAR_SOON of the way, in a tick no other level is cut in), but
//!   only within NEAR_RECUT_BUDGET a tick: past it, drawn as it is a tick longer. It's let go the first frame it isn't
//!   drawn.
//! - A level's first near cuts, where its build is drawn, are made within that budget a tick too, and the build drawn
//!   till every face's is there: the sight may hold hundreds of the map's faces, each face its own cut and mesh.
//! - Whole tiles may lie as flat as can be and the near cut they're due to give way to be too bent, so no build stands
//!   in: here the tiles stay till it's there, down to the least over HOLD.

use crate::map::Map;
use crate::mesh_data::{MeshBuilder, MeshData};
use crate::patches::{NEAR_COARSE, NEAR_REACH, Ordered, Ranks, Today, sized};
use crate::rungs_ahead::{Ahead, Course, Cut, Job, Waiting, no_further};
use crate::workers::Lane;
use eternal_tide_engine::below::{Below, World};
use eternal_tide_engine::chart::{Chart, V3};
use eternal_tide_engine::ground::Square;
use eternal_tide_engine::keep;
use eternal_tide_engine::kept::{In, Kept};
use eternal_tide_engine::levels::{self, Here, Levels};
use eternal_tide_engine::rule::Rule;
use eternal_tide_engine::smooth::Stop;
use eternal_tide_engine::sub_ground::{self, Rung, RungFace};
use eternal_tide_engine::tick;
use godot::classes::image::Format;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, Image, ImageTexture, MeshInstance3D, MultiMesh, MultiMeshInstance3D, Node3D, Shader, ShaderMaterial,
};
use godot::prelude::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

/// A level is supertiles when the sight is at least this many of its tiles' radii, and cut near the foot when it's
/// fewer
const SUPER_LEAST: f64 = 2.5;
/// A rung is cut this many times as wide as it's needed: it's kept till the foot has flown the difference
const RUNG_SLACK: f64 = 1.5;
/// Rungs are cut ahead of a dive for the levels asked for within this many times as long as the last ones took to land,
/// and a moment more (s: a tick or two), AHEAD_MOST levels at most; and each as wide as it's asked for that many levels
/// further on than that (AHEAD_HOLDS), so that one cut serves
const AHEAD_TIMES: f64 = 2.0;
const AHEAD_MORE: f64 = 0.03;
const AHEAD_MOST: i64 = 8;
const AHEAD_HOLDS: i64 = 4;
/// ... and this many times as wide as that (the foot a little off where it was foreseen)
const AHEAD_SLACK: f64 = 1.1;
/// How many levels passed the widest a level was asked for is remembered over (e times less after so many)
const ASKS_KEPT: f64 = 20.0;
/// Once a level is known to stray too far from its rung's faces to be drawn from them, the rest of those faces are
/// fitted for no longer than this a tick (seconds), the nearest first, and the others owed (`fits_owed`), as many again
/// each tick after: the rung's near cuts take their places by the faces' models, and fit one still owed first
const FIT_BUDGET: f64 = 0.5e-3;
/// A level drawn with no build is left unbuilt only while its faces stray from their models by under this share of
/// what's allowed: nearer that, it's built as well (its build not drawn while it's drawn so), and there when it can't
/// be (the patches' PATCH_ROOM). Its build let go the moment it was drawn, a level ruled too bent went from drawn to
/// nothing for as long as a build took (a coarse level's near cut, the drone over its bar: the floor's whole backdrop
/// another color for up to a second, the smooth Darb torus's slow dive, 14 December 2026)
const SPARE: f64 = 0.5;
/// A level drawn so last frame is drawn so while its faces stray by up to this many times what's allowed (one that
/// wasn't, up to what's allowed): at a dive's start a coarse level's near cuts stood at the limit (1.05 to 1.4 times
/// it), cut again every few frames as the sight came in, and each cut measured afresh went in and out by turns, a
/// level drawn by nothing a frame at a time some ten times a dive (the smooth Darb torus, 14 December 2026)
pub(crate) const HOLD: f64 = 2.0;
/// A level is drawn as supertiles only while their pieces under the drone sag by no more than this share of the map's
/// own surface's room (it's drawn PLAIN_BEHIND of the distance behind): a supertile's polygons are drawn flat between
/// their corners on the face's model, and one sunk past that room is behind the surface, not drawn. (Its pieces whole,
/// a strap of the smooth Darb torus's coarsest supertiles a dive's 22nd loop under the drone was 1.9% of the height
/// under the model, drawn, and then 2.5%, gone: 98% of the picture another color for a third of a second; by the
/// worst a piece of its width could sag, 27% of the height. Split finer, each supertile was up to 18 times the
/// triangles: the level is built instead, its build cut as fine as each bar's distance wants.)
const PIECE_SAG: f64 = 0.25;
/// A level's supertiles are placed again (its instances written) once the foot has moved this share of its radius
/// since they were
const REFILL: f64 = 0.25;
/// A supertile's bars are in parts no more than this many of the drone's heights across (the patches' PATCH_PIECE,
/// halved as often at the most) where the drone may be over them: the supertiles within BY_FOOT of a tile of the foot,
/// written again once it has moved half as far. The rest are drawn whole. They stay over an eighth of a tile off, where
/// whole bars' corners are as near the truth, for how far they are, as cut ones' under the drone, and their sag
/// (PIECE_SAG, whole pieces' under the drone) is hundreds of times under the room there. (Every supertile was cut as
/// the ones under the drone till 24 December 2026: with the lens clip pushed out, the nearest anything is drawn, the
/// Penrose maps' floors were 2 million triangles for 0.5, the smooth Darb torus's up to 3.3)
const PIECE: f64 = crate::patches::PATCH_PIECE;
const BY_FOOT: f64 = 0.25;
/// A coarse level's bars are cut finest within this many of the drone's heights of the foot (the patches' NEAR_FINE)
const NEAR_FINE: f64 = 0.125;
/// Over how many frames a level's share of its colors goes to what the floor wants of it (a new level from nothing):
/// all at once, the levels coming in at the loops changed over 1% of the picture in a frame (the battery's floor
/// dive on the Penrose plane: 11 pops, built 2; over 4 frames, 3). In frames, not seconds: eased over half a second,
/// a fast dive's Darb-i Imam levels (8.5 times their neighbors, a tenth of a second each) were never more than faint,
/// the floor half its pattern
const FADE_FRAMES: f64 = 4.0;
/// A MultiMesh instance's floats: a 3 x 4 transform, row by row (the identity: the shader places each corner, and the
/// map's own turn is the node's), then its custom data: where it is on its face from where its row is from (x, y: the
/// face's units), its turn (an angle) and its row
const INSTANCE: usize = 16;
/// A row's texels (four floats each): where its face is from about the camera; its tangents and how many sides it's cut
/// at; its curve and where it's from (from its root); up to four sides
const ROW_TEXELS: usize = 10;
/// ... and which of a row's floats is how many sides it's cut at (under 0: not shown)
const SHOWN: usize = 7;

/// The supertiles' material: the patches' (a face's color its level's for its bar's code, the share shown, the
/// fog), a level's own. A supertile's row (`rows`: its level and face) says where its face is about
/// the camera and its tangents and curve there; the shader puts each corner on the face. On a map whose tiles are cut
/// to their faces, a face whose sides come into a level's reach is cut at them (a fragment past one of its row's sides
/// in the face's frame, the level's units from its root, is thrown away). A node a level and mesh on every face (a node
/// a level, face and mesh before: on a sphere's shallow levels some 900 nodes for 100 supertiles, 1,000 to 2,000 draw
/// calls, the headset's drawing 18 to 48 ms a frame: the user's Darb sphere, 12 December 2026). (The level's
/// share and colors its material's: read from a texture of the levels as well, the Penrose plane's floor drew 15%
/// slower.)
/// What's drawn of a level is chosen as its instances are written (place()), not each frame: a
/// bar kept or dropped by its distance from the foot each frame (a build's window) came and went along the window's
/// edge as the drone moved, and a tile outlined or not by the drone's (a build's outlines) flipped as it came down,
/// some 1% of the picture a frame (the floor dive's pops: 140, built 2); written so, they're 8.
pub const SHADER: &str = "shader_type spatial;
render_mode cull_disabled;
#include \"res://fog.gdshaderinc\"
uniform float shown = 1.0;
uniform vec4 floor_color;
uniform vec3 table[24];
uniform sampler2D rows : filter_nearest;
varying vec2 face_p;
varying flat int row;
varying flat int sides;
void vertex() {
    int r = int(INSTANCE_CUSTOM.w);
    row = r;
    vec4 t0 = texelFetch(rows, ivec2(0, r), 0);
    vec4 t1 = texelFetch(rows, ivec2(1, r), 0);
    vec4 t2 = texelFetch(rows, ivec2(2, r), 0);
    vec4 t3 = texelFetch(rows, ivec2(3, r), 0);
    vec3 q1 = texelFetch(rows, ivec2(4, r), 0).xyz;
    vec3 q2 = texelFetch(rows, ivec2(5, r), 0).xyz;
    sides = int(t1.w);
    vec2 turn = vec2(cos(INSTANCE_CUSTOM.z), sin(INSTANCE_CUSTOM.z));
    vec2 f = INSTANCE_CUSTOM.xy + vec2(turn.x * VERTEX.x - turn.y * VERTEX.y, turn.y * VERTEX.x + turn.x * VERTEX.y);
    vec3 g0 = t1.xyz;
    vec3 g1 = t2.xyz;
    vec3 q0 = t3.xyz;
    vec3 n = normalize(cross(g0 + q0 * f.x + q1 * f.y, g1 + q1 * f.x + q2 * f.y));
    VERTEX = t0.xyz + g0 * f.x + g1 * f.y + 0.5 * (q0 * f.x * f.x + 2.0 * q1 * f.x * f.y + q2 * f.y * f.y);
    NORMAL = n;
    face_p = f + vec2(t2.w, t3.w);
    POSITION = PROJECTION_MATRIX * MODELVIEW_MATRIX * vec4(VERTEX, 1.0);
    if (sides < 0) {
        POSITION = vec4(2.0, 2.0, 2.0, 1.0);
    }
}
void fragment() {
    for (int i = 0; i < sides; i++) {
        vec3 side = texelFetch(rows, ivec2(6 + i, row), 0).xyz;
        if (dot(side.xy, face_p) > side.z) {
            discard;
        }
    }
    ErMaterialFog fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
    ALBEDO = mix(floor_color.rgb, table[clamp(int(COLOR.r * 255.0 + 0.5), 0, 23)], shown) * fog.tint;
    if (dot(NORMAL, VIEW) < 0.0) { NORMAL = -NORMAL; }
    FOG = fog.fog;
}
";

/// The supertiles' shader with no fragment thrown away (Batch's key): the loop over a row's sides taken out
fn unclipped(code: &str) -> String {
    let from = code.find("    for (int i = 0; i < sides; i++) {");
    let to = from.and_then(|from| code[from..].find("    ErMaterialFog").map(|to| from + to));
    let (Some(from), Some(to)) = (from, to) else {
        // (the shader's text changed under it: every supertile would throw fragments away again, the GPU's 2 ms a
        // frame back at the user's Penrose monkey's slow seconds, and nothing else says so)
        godot_warn!(
            "sub_patches: the supertiles' shader has no loop over its sides to take out: unclipped() drew them as clipped"
        );
        return code.to_string();
    };
    format!("{}{}", &code[..from], &code[to..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_of_tangents_of_any_size_is_a_unit_long() {
        // Tangents a unit long, billions (their cross product's square past a 32-bit float) and 1e25 (the cross
        // product itself past it): the same normal, a unit long
        for size in [1.0, 4.0e9, 1.0e15, 1.0e25, 1.0e-25] {
            let n = super::unit_normal([size, 0.0, 0.0], [0.5 * size, size, 0.0]);
            assert!((n.x.abs() + n.y.abs()) < 1e-6 && (n.z - 1.0).abs() < 1e-6, "{size}: {n:?}");
        }
    }

    /// Squeezed faces make a level's radius wider, in the faces' own units, and not what its rung is cut out to, a way in
    /// the map: it was up to 4 times too wide, 16 times the tiles (26 December 2026). And that's never short of the sight.
    #[test]
    fn a_rung_is_cut_no_wider_where_faces_are_squeezed() {
        let (tile, full) = (0.9, 13.0);
        for across in [0.01, 0.5, 1.2, 2.4, 6.0, 40.0] {
            let plain = supers_reach(across, 1.0, tile, full);
            assert_eq!(plain.0, plain.1, "nothing squeezed: all it's drawn out to");
            assert!(plain.1 >= across.min(full), "short of the sight at {across}");
            for whole_tiles in [false, true] {
                let boxed = box_reach(across, tile, whole_tiles);
                assert!(boxed >= NEAR_REACH * across, "short of the sight and a quarter at {across}");
            }
            for stretch in [1.5, 4.0, 9.0] {
                let supers = supers_reach(across, stretch, tile, full);
                assert!(supers.0 >= plain.0, "drawn no further at {across}, stretch {stretch}");
                assert_eq!(supers.1, plain.1, "cut wider at {across}, stretch {stretch}");
            }
        }
    }

    /// A dive's level 0 cut ahead (near_on()) is as wide as any tick on the way asks for it once it's cut near the foot
    /// (box_reach() of the sight then), and not asked for while none does. It was cut in the tick that first asked, 906
    /// faces of it on the smooth Darb torus (1 January 2027).
    #[test]
    fn level_0_is_cut_ahead_as_wide_as_the_dive_will_ask() {
        for (tile, log_loop, whole_tiles) in
            [(0.9, 2f64.ln(), true), (0.7, 1.618f64.ln(), false), (1.3, 5f64.ln(), true)]
        {
            let least = SUPER_LEAST * tile;
            for across in [0.3, 0.9, 1.1, 1.9, 3.7, 6.0, 40.0].map(|x| x * least) {
                for s in 1..=12 {
                    // The ticks from the level before to this one, and what the near ones among them ask
                    let asks: Vec<f64> = (0..=100)
                        .map(|k| across * (-((s - 1) as f64 + k as f64 / 100.0) * log_loop).exp())
                        .filter(|&x| x < least)
                        .map(|x| box_reach(x, tile, whole_tiles))
                        .collect();
                    let ahead = near_on(across, s, log_loop, tile, whole_tiles);
                    let widest = asks.iter().copied().fold(0.0, f64::max);
                    match ahead {
                        Some(ahead) => {
                            assert!(ahead >= widest - 1e-12 && widest > 0.0, "{across}, {s} on: {ahead} for {widest}");
                            assert!(ahead <= 1.05 * widest.max(box_reach(0.95 * least, tile, whole_tiles)));
                        }
                        None => assert!(asks.is_empty(), "{across}, {s} on: {widest} asked and not cut"),
                    }
                }
            }
        }
    }

    /// Every floor shader's look into its table of 24 colors is held within it: a fragment the rasterizer works out
    /// but doesn't show (a huge triangle's edge) carries any COLOR, and past the table the software renderer read
    /// off the end of it and the game fell (signal 11 over plane_2x2_triangles and plane_penrose_frames, the bug hunt
    /// of 22 December 2026)
    #[test]
    fn every_floor_shader_looks_inside_its_table() {
        for (name, code) in [("sub_patches", SHADER), ("patches", crate::patches::SHADER), ("lib", crate::SHADER)] {
            assert!(code.contains("uniform vec3 table[24];"), "{name}: the table's size");
            let looks: Vec<&str> = code.match_indices("table[").map(|(at, _)| &code[at..]).collect();
            assert_eq!(looks.len(), 2, "{name}: the table and one look into it");
            assert!(
                looks[1].starts_with("table[clamp(int(COLOR.r * 255.0 + 0.5), 0, 23)]"),
                "{name}: {}",
                &looks[1][..40]
            );
        }
    }

    /// The unclipped shader throws no fragment away, the clipped one does (unclipped()'s text anchors still in SHADER)
    #[test]
    fn unclipped_has_no_discard() {
        assert!(SHADER.contains("discard"), "the clipped shader throws fragments away past a row's sides");
        assert!(!unclipped(SHADER).contains("discard"), "the unclipped shader throws none away");
    }
}

/// How many levels down a rule's supertiles are: Penrose's three (some 18 half rhombs each), Darb-i Imam's one (its
/// loop factor is 2 phi^3: some 70 tiles)
pub fn levels_down(rule: &Rule) -> u32 {
    if rule.loop_factor > 4.0 { 1 } else { 3 }
}

/// A rung kept: the level's tiles near the foot, placed, the world it was cut in, and its number (each cut's own)
struct KeptRung {
    rung: Rung,
    world: Arc<World>,
    levels: i64,
    number: u64,
}

/// A rung's parent's children (sub_ground::Children: each placed when a cut first needs it, with their parent tiles)
/// and the world and levels they're placed in: the level's next cuts from the same tiles (near the top, the 270 tiles
/// rung 0 holds on the smooth Darb torus, their ~28,000 children) place only children no cut has needed before (moved
/// into today's map)
struct PlacedChildren {
    children: sub_ground::Children,
    world: Arc<World>,
    levels: i64,
}

/// The most sets of a level's children held (PlacedChildren), the last and those before it a new set takes the same
/// tiles' rings and children's places from (sub_ground::Children::of()'s `before`): near the top of the smooth Darb
/// torus, a new parent set's tiles were 0 to 3% in the set just before, 46 to 48% in the last four, 53 to 62% in any
/// set before (levels 1 and 2, the soak's flight replayed on the Mac, 20 December 2026)
const HELD_SETS: usize = 4;

impl PlacedChildren {
    /// These children, with the map their world's is at in today's (placed_in()), if today places their world
    fn in_today(&self, today: &Today) -> Option<(&sub_ground::Children, V3, f64)> {
        placed_in(today, &self.world, self.levels).map(|(offset, scale)| (&self.children, offset, scale))
    }
}

/// A batch: its level, its mesh (a supertile's kind, mirroring, outlined or the cores alone, and split), and whether its
/// faces are cut at their sides (its material's shader throws fragments away past them: one that can throw any away
/// keeps the GPU from dropping what's hidden before shading it, and a face's tiles cut at its sides are few; drawn so
/// every supertile was 2.2 ms of the headset's 14.5 at the slow seconds of the user's Penrose monkey, 16 December 2026)
type BatchKey = (i64, usize, bool, bool, u32, bool);

/// A node of a level's supertiles of one mesh, on every face: its instances (their count, and how many its multimesh
/// holds: some spare, as setting the count makes its buffers anew, and a dive changes it every few frames), each
/// one's triangles
struct Batch {
    node: Gd<MultiMeshInstance3D>,
    multimesh: Gd<MultiMesh>,
    material: Gd<ShaderMaterial>,
    triangles: usize,
    /// The mesh it has: its own, or till that's made another split's of the same supertile (SubPatches::mesh())
    mesh: SuperKey,
    capacity: usize,
    count: usize,
}

/// Nodes and materials of levels drawn no more, hidden, for the next levels drawn: a fast dive leaves a level behind it
/// every frame and comes to another, and each one's some ten nodes and materials were let go and made anew, their
/// buffers in the GPU's memory with them. Of each kind SPARE_KEPT at most.
#[derive(Default)]
struct Spares {
    /// By the mesh they have
    batches: BTreeMap<SuperKey, Vec<Batch>>,
    /// The supertiles' materials, not cut at the faces' sides and cut
    materials: [Vec<Ordered>; 2],
    near: Vec<(Gd<MeshInstance3D>, Ordered)>,
}

const SPARE_KEPT: usize = 8;

impl Spares {
    fn keep_batch(&mut self, mut batch: Batch) {
        let kept = self.batches.entry(batch.mesh).or_default();
        if kept.len() < SPARE_KEPT {
            batch.node.set_visible(false);
            kept.push(batch);
        } else {
            batch.node.queue_free();
        }
    }

    fn keep_near(&mut self, (mut node, material): (Gd<MeshInstance3D>, Ordered)) {
        if self.near.len() < SPARE_KEPT {
            node.set_visible(false);
            self.near.push((node, material));
        } else {
            node.queue_free();
        }
    }
}

/// A level's face drawn: its row of the rows' texture, what its instances were written for, and its instances as last
/// written by batch (a batch is written again when one of its rows' changes: a node of every level's at once sent
/// three times the floats in a fast dive, each refill rewriting the other levels' too, and drew the Penrose plane
/// slower)
struct Row {
    index: usize,
    filled: Option<Filled>,
    blocks: BTreeMap<BatchKey, Vec<f32>>,
    used: bool,
    /// How far its face is from the camera, as last placed (infinite: not shown)
    far: f32,
}

/// What a row's instances were written for: its rung (cut number), where they're from (the foot then, the
/// level's units from the face's root), its mesh's split, the level's radius then (level units), its outlines' reach
/// (level units) and the band of the drone's height in which none of its tiles would be outlined otherwise (in
/// height squared less reach squared: a tile is outlined where that is at most minus its distance squared)
#[derive(Clone, Copy)]
struct Filled {
    number: u64,
    from: [f64; 2],
    split: u32,
    clipped: bool,
    window: f64,
    outline: Option<f64>,
    band: (f64, f64),
}

/// A coarse level cut near the foot on one of its rung's faces: its bars there, if it has any, and what they serve
struct NearCut {
    /// (None: no bar of the level is in the box on that face, as on most: boxed, so that those are gone through quickly)
    bars: Option<Box<NearBars>>,
    world: Arc<World>,
    levels: i64,
    /// Where the drone's foot was as it was cut (map units of the world it was cut in): what it serves while near
    asked: V3,
    reach: f64,
    /// The sight it was cut for (map units of its world)
    sight: f64,
    fine: f64,
    /// How far its model strays from the surface out to its box's corner (map units of the world it was cut in:
    /// sub_ground::local_stray())
    stray: f64,
    /// Whether a bar of it holds the box
    cover: bool,
    used: bool,
    /// Kept but not drawn: others of its level's cuts are still to come (its build drawn meanwhile)
    waiting: bool,
}

/// A near cut's bars: their mesh (corners from the foot, map units of the world it was cut in), the foot (that world's
/// map units) and their node
struct NearBars {
    mesh: Gd<ArrayMesh>,
    triangles: usize,
    foot: V3,
    /// Whether its tiles near the drone were outlined as it was cut (--sub-debug)
    outlined: bool,
    node: Option<(Gd<MeshInstance3D>, Ordered)>,
    fresh: bool,
    /// The face's model it was cut by (its corners the model's, from its foot)
    model: RungFace,
    /// Its level's root on that face, and where the point below is from it this tick, exactly (level units:
    /// sub_ground::below_at(); None off the face below)
    root: Option<keep::Root>,
    below_at: Option<[f64; 2]>,
}

impl NearCut {
    /// A face's with no bar in sight, the foot and the sight in the rung's world: it serves as far as one that couldn't
    /// reach the sight, that sight and a quarter. `cover`: whether it leaves the level's others to hold the view
    fn bare(rung: &KeptRung, asked: V3, sight: f64, cover: bool) -> NearCut {
        NearCut {
            bars: None,
            world: rung.world.clone(),
            levels: rung.levels,
            asked,
            reach: 0.0,
            sight,
            fine: 0.0,
            stray: 0.0,
            cover,
            used: false,
            waiting: false,
        }
    }

    /// Its node, taken from it
    fn node(self) -> Option<(Gd<MeshInstance3D>, Ordered)> {
        self.bars.and_then(|bars| bars.node)
    }

    /// Let go, its node with it
    fn free(self) {
        if let Some((mut node, _)) = self.node() {
            node.queue_free();
        }
    }
}

/// What a tick draws with no builds: the levels as supertiles and those cut near, the levels not to be
/// built (drawn so with room to spare, or under a bar that holds the view), and why the first one left to the builds
/// is
#[derive(Default)]
pub struct Drawn {
    pub supers: Vec<i64>,
    pub near: Vec<i64>,
    pub unbuilt: BTreeSet<i64>,
    pub why: String,
}

/// A level drawn this frame: the share of its colors it shows and how far from the drone its tiles are
/// outlined (map units; None: the cores alone everywhere)
pub struct Placed {
    pub d: i64,
    pub shown: f64,
    pub outline_within: Option<f64>,
}

/// A supertile's mesh's key: its kind, mirroring, outlined (or the cores alone) and its split (super_mesh())
type SuperKey = (usize, bool, bool, u32);

/// A supertile's mesh (kind, mirroring, outlined or the cores alone, its bars in parts no more than 2^-split of a
/// level unit across), as a mesh's bytes: made once (SubPatches::mesh()), on a worker. None for the cores on a map
/// without them.
fn super_mesh(map: &Map, kind: usize, mirror: bool, outlined: bool, split: u32) -> Option<MeshData> {
    let floor = map.rule_floor.as_ref()?;
    let rule = floor.rule;
    let motif = if outlined { floor.drawing.outlined() } else { floor.drawing.cores()? };
    let j = levels_down(rule);
    let tiles = sub_ground::descendants(rule, kind, 0, mirror, j).ok()?;
    let grown = rule.loop_factor.powi(j as i32);
    let m = sub_ground::tile_middle(rule, kind, 0, mirror);
    let bars = sub_ground::super_bars(rule, motif, &tiles, [grown * m[0], grown * m[1]]);
    // (its bytes made here, as the cells' patches' are: given to Godot as arrays, a vertex a call and the mesh
    // made of them vertex by vertex on the frame's thread, a supertile first wanted deep in a flight held its
    // tick: 35 and 53 ms in the headset, the user's Darb torus, 18 December 2026)
    let mut mesh = MeshBuilder::default();
    let mut at = 0;
    for (&size, &code) in bars.sizes.iter().zip(&bars.codes) {
        let corners = &bars.corners[at..at + size];
        at += size;
        // (the bar's code as the face's color: a byte, read back whole by the shader)
        let color = Color::from_rgba((code.max(0) as f32 + 0.5) / 255.0, 0.0, 0.0, 1.0);
        let mut add = |part: &[[f64; 2]]| {
            mesh.polygon(part.iter().map(|c| [c[0] as f32, c[1] as f32, 0.0]), Vector3::new(0.0, 0.0, 1.0), color)
        };
        if split == 0 {
            add(corners);
        } else {
            for part in eternal_tide_engine::ground::split(corners, 0.5f64.powi(split as i32)) {
                add(&part);
            }
        }
    }
    Some(mesh.finish())
}

#[derive(Default)]
pub struct SubPatches {
    rungs: BTreeMap<i64, KeptRung>,
    /// Those cut ahead of a dive and not taken yet, the thread that cuts them (made at the first dive), and how long its
    /// last jobs took to land (s)
    waiting: Waiting,
    ahead: Option<Ahead>,
    ahead_took: f64,
    /// How many of the rungs cut were taken from those cut ahead
    pub rung_ahead: usize,
    /// None cut ahead: the run's --rungs-ahead=0, a test's other side
    pub ahead_off: bool,
    /// The fitted models of the faces of rungs let go or cut again, for the next rungs' same faces (FaceModels)
    face_models: sub_ground::FaceModels,
    /// By level, its rung's faces still owed a fit, or a wider one (FIT_BUDGET), whether or not they're in the rung kept
    /// now, and how far out they were last to be fitted (level units)
    fits_owed: BTreeMap<i64, (BTreeSet<i64>, f64)>,
    /// Each level's children of its last parent rung, placed (PlacedChildren), and of the rungs before it most of whose
    /// rings weren't carried from the rung above, HELD_SETS in all, newest first, by level
    placed_children: BTreeMap<i64, VecDeque<PlacedChildren>>,
    /// Level 0's tiles placed (sub_ground::ZeroPlaces), and the world and levels they're placed in
    zero: Option<(sub_ground::ZeroPlaces, Arc<World>, i64)>,
    /// A deep cut whose faces' places a smooth chart's supplier was asked for still: its level, the world, window and
    /// foot it was cut in
    half_cut: Option<(Kept, Arc<World>, f64, V3)>,
    cut: u64,
    /// The windows the last tick asked of the rungs, finest first, each in its level's units, and the finest level
    asked: Vec<f64>,
    /// The widest each was lately (keep_rungs()), and the finest level then
    asks: Vec<f64>,
    asks_finest: i64,
    finest: i64,
    /// The supertiles' meshes by kind, mirroring, outlined (or the cores alone) and split
    meshes: crate::meshes::Meshes<SuperKey>,
    /// The supertiles' nodes by level and mesh; the rows by level and face (their indices, those free and how many there
    /// have been); the rows' texels as last sent
    batches: BTreeMap<BatchKey, Batch>,
    rows: BTreeMap<(i64, i64), Row>,
    free_rows: Vec<usize>,
    row_count: usize,
    rows_texture: Option<Gd<ImageTexture>>,
    near: BTreeMap<(i64, i64), NearCut>,
    shader_code: String,
    /// The supertiles' shaders: their faces not cut at their sides', and those cut (unclipped(): no fragment thrown away)
    shaders: [Option<Gd<Shader>>; 2],
    /// Each level's material, cut at its faces' sides or not, shared by its nodes: made as the first of them is, its
    /// share shown (as last set) and draw order set as they change
    materials: BTreeMap<(i64, bool), (Ordered, f64)>,
    spares: Spares,
    /// The face each level was ruled too bent to be cut near by last tick, if it was: asked first in the next
    bent_at: BTreeMap<i64, i64>,
    /// The levels drawn as supertiles this tick, each with its radius (its own level units)
    plan: BTreeMap<i64, f64>,
    /// Triangles placed last; rungs cut so far (how many, the time they took, s); cuts near so far (the same)
    pub triangles: usize,
    pub rung_cuts: (usize, f64),
    /// The tiles of the rungs cut so far
    pub rung_tiles: usize,
    /// ... and how many of them were cut from children placed before (cut_from_placed(): the same parent tiles)
    pub rung_reused: usize,
    pub near_cuts: (usize, f64),
    /// Why the near cuts were cut again, so far: none kept there, its box outgrown, its finest part, its model's stray
    pub recut: [u64; 4],
    /// The cuts outgrown but kept a tick longer, its cutting over NEAR_RECUT_BUDGET
    pub recut_put_off: u64,
    /// How long the last place() took (s); the supertiles' instances it sent (floats), their nodes and instances shown
    pub placing: f64,
    /// Of it, its meshes' share (those made at once and the uploads of those the workers made: meshes.rs), and how
    /// many were made at once
    pub meshing: f64,
    pub meshed: usize,
    pub sent: usize,
    pub shown: (usize, usize),
    /// Each level placed last: its outlines' reach (its own units) and share shown (--sub-debug)
    placed_last: BTreeMap<i64, (f64, f64)>,
    /// Each level's share of its colors as drawn, eased toward the floor's over FADE_FRAMES frames
    faded: BTreeMap<i64, f64>,
    /// The face the drone is over this tick (the point below's)
    over: i64,
    /// Each level's place of the point below, from one exact anchor (sub_ground::BelowAt)
    below_at: sub_ground::BelowAt,
    /// The sight and the drone's height the last tick had (map units: --sub-debug)
    sight_last: (f64, f64),
    /// Each level's unit (map units) in the world of so many levels (a rule's shrink to a level's power is worked out
    /// exactly each time it's asked: a tick asks it of every level several times)
    units: (i64, BTreeMap<i64, f64>),
    /// How big the faces are where the drone is (the mesh's units: tick::surface_unit(); None before a tick)
    across: Option<f64>,
}

/// A batch's instances as each row last had them written
fn blocks(rows: &BTreeMap<(i64, i64), Row>, key: BatchKey) -> impl Iterator<Item = &[f32]> {
    let level = rows.range((key.0, i64::MIN)..=(key.0, i64::MAX));
    level.filter_map(move |(_, row)| row.blocks.get(&key).map(Vec::as_slice))
}

pub(crate) fn norm(a: V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// How many times smaller a level unit may be where the faces round the foot are squeezed, at most (stretch in tick()).
/// And a near cut's box holds no more of its level than one so many times as wide as the sight asks (wider, a coarse
/// level's cut was a mesh too big to make in a frame, 82 ms of the headset's climbing back up the smooth Penrose monkey)
pub(crate) const STRETCH_MOST: f64 = 4.0;
/// The near cuts cut again in a tick, as long as this (s) of cutting has gone into them (a new one always, but
/// where its level's build is drawn, or on a cells map its patch: then the level's first cuts as well)
pub(crate) const NEAR_RECUT_BUDGET: f64 = 0.002;

/// A face's frame's narrowest way across a level unit (its rung world's map units): the parallelogram's least height
/// The unit normal of a surface with these tangents (map units a level unit: of any size). Over the larger
/// side first: a coarse level's tangents are billions of map units long deep down, their cross product past a
/// 32-bit float's range, and its length squared past it sooner (the Penrose sphere's wide bar drawn dark brown after
/// a climb from deep, a flight of 14 December 2026: its near cut's normals no length at all, or infinite)
fn unit_normal(tx: V3, ty: V3) -> Vector3 {
    let s = tx.iter().chain(&ty).fold(0.0f64, |m, x| m.max(x.abs())).max(1e-300);
    let (tx, ty) = (tx.map(|x| x / s), ty.map(|x| x / s));
    Vector3::new(
        (tx[1] * ty[2] - tx[2] * ty[1]) as f32,
        (tx[2] * ty[0] - tx[0] * ty[2]) as f32,
        (tx[0] * ty[1] - tx[1] * ty[0]) as f32,
    )
    .normalized()
}

fn narrowest(frame: &[V3; 2]) -> f64 {
    let [a, b] = frame;
    let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    norm(cross) / norm(*a).max(norm(*b))
}

/// How far out a level is drawn as supertiles where the sight is `across` of its units: on its rung's faces, where
/// `stretch` times as many of a face's own units reach as far (tick()), and how far off in the map the rung's tiles are
/// needed for it (level units, both). That one isn't stretched, nor [`box_reach`]'s: a rung is cut by how far off in the
/// map its tiles are, as what's in sight is. Until 26 December 2026 both were: rungs up to 4 times as wide, 16 times the
/// tiles, and as a dive's coarsest levels came to be cut near, rungs 0, 1, 2 and on were each cut again so wide, up to
/// three in one tick, some 39 ms of the headset's frame 1.5 s into a fast dive over the smooth Penrose monkey.
fn supers_reach(across: f64, stretch: f64, tile: f64, full: f64) -> (f64, f64) {
    ((across * stretch + tile).min(full), (across + tile).min(full))
}

/// How far off in the map a level's tiles are needed where it's cut near the foot, the sight `across` of its units (level
/// units). Where a rung keeps every tile any of which comes within its window (`whole_tiles`), that's the sight and a
/// quarter, as far as the box is held to serve (past it nothing's seen, so its corners may be bare), and no less than a
/// tile: without that a level far coarser than the sight was cut again for every half more of it as the drone climbed,
/// 780 rungs in a flight over the smooth Darb torus for 143. Elsewhere, where a rung goes by the tiles' middles, out to
/// its box's corner, and a tile more.
fn box_reach(across: f64, tile: f64, whole_tiles: bool) -> f64 {
    let half = NEAR_REACH * across;
    if whole_tiles { half.max(tile) } else { half * std::f64::consts::SQRT_2 + tile }
}

/// How far out a level's rung is needed (level units) as a dive comes to its next levels, `s` of them on, the sight
/// `across` of its units now: [`box_reach`] where it's cut near the foot by then, at its widest since the level before
/// (the sight shrinks by `log_loop` a level); None while the sight is still [`SUPER_LEAST`] of its tiles.
///
/// Every level but the first is asked for as the one coarser was before it, so what it will need is known. Level 0 was
/// only told as it was cut, the sight's whole width at once: on the smooth Darb torus 906 faces of it in one tick of each
/// dive, ten halvings down (25 ms in the cloud, 1 January 2027).
fn near_on(across: f64, s: i64, log_loop: f64, tile: f64, whole_tiles: bool) -> Option<f64> {
    let (on, least) = (|s: i64| across * (-s as f64 * log_loop).exp(), SUPER_LEAST * tile);
    (on(s) < least).then(|| box_reach(on(s - 1).min(least), tile, whole_tiles))
}

/// How far round a point (its own world's map units) a level has every tile
fn tiles_out_to(level: &Kept, point: V3) -> f64 {
    if level.full {
        return f64::INFINITY;
    }
    level.window - norm([0, 1, 2].map(|a| level.center[a] - point[a]))
}

/// What a rung's cut needs of the one above, past its own window: its children's reach out of their parents (the level
/// above's units). Nothing on a chart with the vertex fix, whose cuts keep every tile what's split from it reaches the
/// window (keep_near_placing())
fn past_window(rule: &Rule, chart: &Chart) -> f64 {
    if keep::fixes_corners(chart) { 0.0 } else { levels::PAD_STRETCH * rule.pad + rule.child_reach }
}

/// Where a world's map is in today's, and how many times bigger its units are there (None if the chart can't say now,
/// or it's past a float's range: a world kept from a thousand loops ago)
fn placed_in(today: &Today, world: &Arc<World>, levels: i64) -> Option<(V3, f64)> {
    today
        .placed(world, levels)
        .filter(|(offset, scale)| offset.iter().all(|x| x.is_finite()) && scale.is_finite() && *scale > 0.0)
}

/// The rows' texels this frame (each its index, ROW_TEXELS of four floats), sent to the shader as a texture of so many
/// rows, one with no texels not shown: into the texture kept if they fit it, else a new one (Some(true): new)
fn send_rows(
    texture: &mut Option<Gd<ImageTexture>>,
    rows: usize,
    texels: &[(usize, [f32; 4 * ROW_TEXELS])],
) -> Option<bool> {
    // (written where Godot takes them from: they went through two more copies till 25 December 2026)
    let mut bytes = PackedByteArray::new();
    bytes.resize(4 * 4 * ROW_TEXELS * rows);
    let (each, _) = bytes.as_mut_slice().as_chunks_mut::<{ 4 * 4 * ROW_TEXELS }>();
    for row in each.iter_mut() {
        row[4 * SHOWN..4 * SHOWN + 4].copy_from_slice(&(-1.0f32).to_le_bytes());
    }
    for (index, t) in texels {
        for (to, x) in each[*index].chunks_exact_mut(4).zip(t) {
            to.copy_from_slice(&x.to_le_bytes());
        }
    }
    let (width, height) = (ROW_TEXELS as i32, rows as i32);
    let image = Image::create_from_data(width, height, false, Format::RGBAF, &bytes)?;
    match texture {
        Some(texture) if texture.get_height() == height => {
            texture.update(&image);
            Some(false)
        }
        _ => {
            *texture = Some(ImageTexture::create_from_image(&image)?);
            Some(true)
        }
    }
}

impl SubPatches {
    /// Level d's material, its nodes': made as the first of them is, its colors and the floor's color (its share where the
    /// level isn't shown), the rows' texture, its share shown and its draw order
    fn material(&mut self, map: &Map, d: i64, clipped: bool, ranks: &Ranks) -> Gd<ShaderMaterial> {
        if let Some((material, _)) = self.materials.get(&(d, clipped)) {
            return material.material.clone();
        }
        let mut ordered = self.spares.materials[clipped as usize].pop().unwrap_or_else(|| {
            let mut made = ShaderMaterial::new_gd();
            made.set_shader(&self.shader(clipped));
            made.set_shader_parameter("floor_color", &crate::linear_uniform(map.colors.floor));
            if let Some(rows) = self.rows_texture.as_ref() {
                made.set_shader_parameter("rows", &rows.to_variant());
            }
            Ordered::new(made)
        });
        let shown = self.faded.get(&d).copied().unwrap_or(1.0);
        ordered.material.set_shader_parameter("table", &crate::patches::color_table(map, d));
        ordered.material.set_shader_parameter("shown", &shown.to_variant());
        ordered.order(ranks.of(d));
        let material = ordered.material.clone();
        self.materials.insert((d, clipped), (ordered, shown));
        material
    }

    /// The supertiles' shader, cut at its faces' sides or not: made once
    fn shader(&mut self, clipped: bool) -> Gd<Shader> {
        let code = &self.shader_code;
        self.shaders[clipped as usize]
            .get_or_insert_with(|| crate::kept_shader(&if clipped { code.clone() } else { unclipped(code) }))
            .clone()
    }

    /// With the patches' material's code as the host draws it (lib.rs's material_code() of patches::SHADER)
    pub fn new(shader_code: String) -> SubPatches {
        SubPatches { shader_code, ..Default::default() }
    }

    /// Its shaders, for the map to draw once with its first picture (first_draws.rs)
    pub fn shaders(&mut self) -> [Gd<Shader>; 2] {
        [false, true].map(|clipped| self.shader(clipped))
    }

    /// Level d's unit where the drone is (map units a level unit: the level's share of the faces' size there, `across`)
    /// in a world of `levels` levels and that rho: kept a level
    pub fn unit(&mut self, rule: &Rule, rho: f64, levels: i64, d: i64) -> f64 {
        // (kept in the world of the levels it was first asked in: a world a loop finer has every unit twice that, to
        // the bit, so a loop keeps them all; past a thousand loops they're worked out again)
        let (kept, units) = &mut self.units;
        if (levels - *kept).abs() > 900 {
            (*kept, *units) = (levels, BTreeMap::new());
        }
        let at = *kept;
        let unit = *units.entry(d).or_insert_with(|| rho * rule.shrink_float(d, at));
        self.across.unwrap_or(1.0) * unit * 2f64.powi((levels - at) as i32)
    }

    /// The rungs the levels need (level, window: map units round the foot, today's), each kept if it covers its
    /// window and cut again from the level above if not (the coarsest's parent the kept levels', cut there if it
    /// isn't kept: level 0 from the faces). Every level between the coarsest and the finest wanted has a rung, each as
    /// wide as the next finer one's cut needs too. The levels whose rungs are ready after.
    fn keep_rungs(
        &mut self,
        of: &levels::Map,
        here: &Here,
        below: &Below,
        kept: &Levels,
        today: &Today,
        needs: &BTreeMap<i64, f64>,
        foot: V3,
    ) -> Result<BTreeSet<i64>, Stop> {
        let mut ready = BTreeSet::new();
        self.asked.clear();
        let (Some(&lo), Some(&hi)) = (needs.keys().next(), needs.keys().next_back()) else { return Ok(ready) };
        let rule = of.rule;
        // What a level's cut needs of the one above, past its own window: its children's reach out of their parents
        let within = In { text: here.text, levels: here.levels, rho: here.world.rho };
        let units: BTreeMap<i64, f64> =
            (lo - 1..=hi).map(|d| (d, self.unit(rule, here.world.rho, here.levels, d))).collect();
        let past = past_window(rule, of.chart);
        let past = |d: i64| past * units[&(d - 1)];
        let mut window: BTreeMap<i64, f64> = BTreeMap::new();
        let mut finer = 0.0f64;
        for d in (lo..=hi).rev() {
            let w = needs.get(&d).copied().unwrap_or(0.0).max(finer);
            window.insert(d, w);
            finer = w + past(d);
        }
        let gone: Vec<i64> = self.rungs.keys().copied().filter(|d| !(lo..=hi).contains(d)).collect();
        for d in gone {
            if let Some(kept_rung) = self.rungs.remove(&d) {
                self.face_models.keep(&kept_rung.rung);
            }
            self.fits_owed.remove(&d);
        }
        for d in lo..=hi {
            let w = window[&d];
            let holds = self
                .rungs
                .get(&d)
                .and_then(|k| {
                    placed_in(today, &k.world, k.levels)
                        .map(|(offset, scale)| k.rung.level.covers(offset, scale, foot, w))
                })
                .unwrap_or(false);
            if holds {
                ready.insert(d);
                continue;
            }
            // One cut ahead that covers it, as it would be cut here
            if let Some(((rung, children), world, levels)) = self.waiting.remove(&d) {
                let serves = placed_in(today, &world, levels)
                    .is_some_and(|(offset, scale)| rung.level.covers(offset, scale, foot, w));
                if serves {
                    self.rung_ahead += 1;
                    if let Some(children) = children {
                        self.hold_children(d, PlacedChildren { children, world: Arc::clone(&world), levels });
                    }
                    self.keep_rung(d, rung, world, levels);
                    ready.insert(d);
                    continue;
                }
            }
            // Its parent, today's
            let parent: Option<Arc<Kept>> = if d == 0 {
                None
            } else if d == lo {
                let need = w + past(d);
                match kept.kept(of, here, d - 1, foot, need)? {
                    Some(level) => Some(level),
                    None => {
                        kept.kept_levels(of, here, below, d - 1, foot, &|_| need, Some(d - 1))?;
                        match kept.kept(of, here, d - 1, foot, need)? {
                            Some(level) => Some(level),
                            None => break,
                        }
                    }
                }
            } else {
                let Some(above) = self.rungs.get(&(d - 1)).filter(|_| ready.contains(&(d - 1))) else { break };
                if Arc::ptr_eq(&above.world, today.world) {
                    Some(Arc::clone(&above.rung.level))
                } else {
                    let Some((offset, scale)) = placed_in(today, &above.world, above.levels) else { break };
                    Some(Arc::new(above.rung.level.rebased(rule, &within, offset, scale)))
                }
            };
            // (cut exactly, the point below as each face near it sees it: a cut by the rung above's frames, linear
            // from each face's root, kept too few tiles on a curved map's faces, and the levels cut from those fewer
            // still, till a dive's fine levels had none: the Penrose torus blank, 12 December 2026)
            let began = std::time::Instant::now();
            // (its parent's children placed once, and the cuts from the same tiles after it a filter of them
            // (cut_from_placed()): climbing near the top, level 1 was cut from scratch every loop from the same 270
            // tiles of level 0, all ~28,000 of their children placed to keep ~300, 17 to 33 ms of the headset's main
            // thread a cut)
            let from_whole = here.levels < keep::FLOAT_N && parent.is_some();
            let rung = if from_whole {
                let parent = parent.expect("a parent");
                self.cut_from_placed(of, here, today, &parent, d, w * RUNG_SLACK, foot)?
            } else if d == 0 && here.levels < keep::FLOAT_N {
                // (level 0's tiles placed once, held across loops: sub_ground::cut_zero())
                self.cut_zero(of, here, today, w * RUNG_SLACK, foot)?
            } else {
                // (the level cut once, however often the chart asks for more while its faces are placed: by a corner of
                // three a cut was made five times in one frame, a tenth of a second each)
                let window = w * RUNG_SLACK;
                let same = |half: &(Kept, Arc<World>, f64, V3)| {
                    half.0.d == d && Arc::ptr_eq(&half.1, today.world) && half.2 == window && half.3 == foot
                };
                let level = match self.half_cut.take().filter(same) {
                    Some((level, ..)) => level,
                    None => sub_ground::cut_level(of, here, below, parent, d, window, foot)?,
                };
                match sub_ground::rung_of(of, here, level.clone()) {
                    Ok(rung) => rung,
                    Err(stop) => {
                        self.half_cut = Some((level, today.world.clone(), window, foot));
                        return Err(stop);
                    }
                }
            };
            self.rung_tiles += rung.level.tiles.len();
            self.keep_rung(d, rung, today.world.clone(), today.levels);
            self.rung_cuts = (self.rung_cuts.0 + 1, self.rung_cuts.1 + began.elapsed().as_secs_f64());
            ready.insert(d);
        }
        self.asked = (lo..=hi).rev().map(|d| window[&d] / units[&d]).collect();
        // (a level is asked for widest as it comes in, and less as the drone nears the next: what it was at its widest,
        // let go slowly as levels pass)
        let passed = (hi - self.asks_finest).unsigned_abs().min(64) as f64;
        self.asks_finest = hi;
        self.asks.resize(self.asked.len(), 0.0);
        for (most, &now) in self.asks.iter_mut().zip(&self.asked) {
            *most = now.max(now + (*most - now) * (-passed / ASKS_KEPT).exp());
        }
        self.finest = hi;
        Ok(ready)
    }

    /// Level d's rung kept in place of any before, its faces' models those of the rung before, or of one let go, where
    /// they're the same faces
    fn keep_rung(&mut self, d: i64, mut rung: Rung, world: Arc<World>, levels: i64) {
        if let Some(before) = self.rungs.get(&d) {
            self.face_models.keep(&before.rung);
        }
        self.face_models.carry(&mut rung);
        self.cut += 1;
        self.rungs.insert(d, KeptRung { rung, world, levels, number: self.cut });
    }

    /// The rungs the next levels of a dive will ask for, asked of the thread that cuts them (rungs_ahead.rs), after a
    /// tick: `landing` where the point below comes to if the drone dives on as it does (map units, today's), `descent`
    /// how fast (its height's log a second, under 0). Those landed since taken in first.
    #[allow(clippy::too_many_arguments)]
    pub fn cut_ahead(
        &mut self,
        map: &Arc<Map>,
        here: &Here,
        below: &Below,
        today: &Today,
        foot: V3,
        landing: Option<V3>,
        descent: f64,
    ) {
        while let Some(done) = self.ahead.as_mut().and_then(Ahead::land) {
            match done.rung {
                Ok((d, made)) => {
                    self.waiting.insert(d, (made, done.world, done.levels));
                }
                Err(took) => {
                    self.ahead_took += 0.3 * (took - self.ahead_took);
                }
            }
        }
        let Some(floor) = map.rule_floor.as_ref() else { return };
        let (rule, hi) = (floor.rule, self.finest);
        // (a level passed, or far below where the drone is now since it turned: not waited for)
        self.waiting.retain(|&d, _| (hi - self.asked.len() as i64..=hi + 2 * AHEAD_MOST).contains(&d));
        // (a climb's only near the top, where a level's rung is the map's faces by the hundred: round where the foot is)
        let (dives, climbs) = (descent < 0.0, descent > 0.0 && here.levels < keep::FLOAT_N);
        let landing = if climbs { Some(foot) } else { landing.filter(|_| dives) };
        let landing = landing.filter(|_| !self.ahead_off && !self.asked.is_empty());
        let (Some(landing), false) = (landing, self.ahead.as_ref().is_some_and(|ahead| ahead.busy)) else { return };
        let pace = descent.abs() / rule.log_loop;
        let landing = no_further(foot, landing, self.unit(rule, here.world.rho, here.levels, hi + 1));
        let course = Course { asked: self.asks.clone(), finest: hi, foot, landing, log_loop: rule.log_loop };
        let most = (((AHEAD_TIMES * self.ahead_took + AHEAD_MORE) * pace).ceil() as i64).clamp(1, AHEAD_MOST);
        let lo = hi + 1 - course.asked.len() as i64;
        // (the finest to cut: in a climb no finer one comes)
        let finest = if dives { hi + most } else { hi };
        let units: BTreeMap<i64, f64> =
            (lo - 1..=finest).map(|d| (d, self.unit(rule, here.world.rho, here.levels, d))).collect();
        let chart = map.chart();
        let past = past_window(rule, &chart);
        let past = |d: i64| past * units[&(d - 1)];
        // Each level's kept tiles where they are in today's map
        let holds = |held: &(Arc<Kept>, V3, f64), round: V3, window: f64| held.0.covers(held.1, held.2, round, window);
        let mut have: BTreeMap<i64, Vec<(Arc<Kept>, V3, f64)>> = BTreeMap::new();
        for (&d, kept) in self.rungs.range(lo..) {
            if let Some((offset, scale)) = placed_in(today, &kept.world, kept.levels) {
                have.entry(d).or_default().push((Arc::clone(&kept.rung.level), offset, scale));
            }
        }
        for (&d, ((rung, _), world, levels)) in &self.waiting {
            if let Some((offset, scale)) = placed_in(today, world, *levels) {
                have.entry(d).or_default().push((Arc::clone(&rung.level), offset, scale));
            }
        }
        // Finest first: what a level is asked for within `most` levels, and what the cuts under it need of it
        let mut cuts: Vec<Cut> = Vec::new();
        let mut under: Option<(V3, f64)> = None;
        // (level 0 too, near the top: it's cut again wider for each level that comes in there)
        let tile = rule.radii.iter().copied().fold(0.0, f64::max);
        let whole_tiles = keep::fixes_corners(&chart);
        for d in (if lo == 0 && here.levels < keep::FLOAT_N { 0 } else { lo + 1 }..=finest).rev() {
            let u = units[&d];
            // (the drone is somewhere between a level and the next now, so where it comes to s levels on it asks for
            // from up to a level sooner, its foot further from where it's going)
            let ask = |s: i64| {
                let asked = course.window_at(d, if dives { s } else { -s });
                // (level 0 has no coarser one to tell that it's about to be cut near the foot)
                let near = if dives && d == 0 {
                    near_on(self.sight_last.0 / u, s, rule.log_loop, tile, whole_tiles)
                } else {
                    None
                };
                let window = asked.into_iter().chain(near).reduce(f64::max).map(|w| w * u);
                window.map(|w| [(course.foot_at(s as f64 - 1.0), w), (course.foot_at(s as f64), w)])
            };
            let asks: Vec<(V3, f64)> = (1..=most).filter_map(ask).flatten().collect();
            let held = have.get(&d);
            let covered = |round: V3, window: f64| held.is_some_and(|h| h.iter().any(|k| holds(k, round, window)));
            let own = asks.iter().any(|&(round, window)| !covered(round, window));
            let parent = under.is_some_and(|(round, window)| !covered(round, window));
            if !own && !parent {
                // (kept wide enough for the cut under it: that one's parent)
                if let Some((parent_round, parent_window)) = under.take()
                    && let (Some(cut), Some(held)) = (cuts.last_mut(), held)
                {
                    cut.parent = held.iter().find(|held| holds(held, parent_round, parent_window)).cloned();
                }
                continue;
            }
            // (round the middle of the foot's way while it's asked for, and as wide as each ask from there)
            let later: Vec<(V3, f64)> = (1..=most + AHEAD_HOLDS).filter_map(ask).flatten().collect();
            let (Some(first), Some(last)) = (later.first().or(under.as_ref()), later.last().or(under.as_ref())) else {
                break;
            };
            let round = [0, 1, 2].map(|a| 0.5 * (first.0[a] + last.0[a]));
            let apart = |p: V3| norm([0, 1, 2].map(|a| p[a] - round[a]));
            let window = later.iter().chain(under.as_ref()).map(|&(p, w)| apart(p) + w).fold(0.0, f64::max);
            let window = AHEAD_SLACK * window;
            under = Some((round, window + past(d)));
            cuts.push(Cut { d, round, window, parent: None });
        }
        // (one with no parent wide enough all the way up: left to the tick)
        if under.is_some() && cuts.last().is_some_and(|cut| cut.d > 0) {
            while cuts.last().is_some_and(|cut| cut.parent.is_none()) {
                cuts.pop();
            }
        }
        cuts.reverse();
        if cuts.is_empty() {
            return;
        }
        self.ahead.get_or_insert_with(Ahead::new).ask(Job {
            map: Arc::clone(map),
            world: Arc::clone(today.world),
            text: here.text.to_string(),
            levels: today.levels,
            start: (below.face, below.base.0.clone(), below.base.1.clone()),
            cuts,
        });
    }

    /// Rung 0 cut in a shallow world by the places of level 0's tiles held (sub_ground::cut_zero()), moved into today's
    /// world, those of faces not held placed and held
    fn cut_zero(&mut self, of: &levels::Map, here: &Here, today: &Today, window: f64, foot: V3) -> Result<Rung, Stop> {
        let mut held = match self.zero.take() {
            Some((held, world, _)) if Arc::ptr_eq(&world, today.world) => held,
            Some((mut held, world, levels)) => match placed_in(today, &world, levels) {
                Some((offset, scale)) => {
                    held.moved(offset, scale);
                    held
                }
                None => sub_ground::ZeroPlaces::default(),
            },
            None => sub_ground::ZeroPlaces::default(),
        };
        // (held again also where the cut stopped short, a smooth chart's supplier asked: it's made again)
        let rung = sub_ground::cut_zero(of, here, &mut held, window, foot);
        self.zero = Some((held, today.world.clone(), today.levels));
        rung
    }

    /// Level d's rung cut from its parent rung by its children (sub_ground::Children): those placed before if it's the
    /// same tiles (PlacedChildren, rebased into today's world), else made now; kept for the next cut either way
    #[allow(clippy::too_many_arguments)]
    fn cut_from_placed(
        &mut self,
        of: &levels::Map,
        here: &Here,
        today: &Today,
        parent: &Arc<Kept>,
        d: i64,
        window: f64,
        foot: V3,
    ) -> Result<Rung, Stop> {
        // (the parent tiles the children were kept for: these themselves, a copy of them or they moved into today's
        // world, or as many tiles that are the same by what they are in exact numbers, a rung cut again from the same
        // tiles (rung 0's 270 near the top, every loop). At a dive's bottom on the smooth Darb torus a rung of 18,000
        // parents was cut ten times a second, the drone flying past its slack each time, and what they are, worked out
        // every cut, with their children copied into each new world, was 3 to 13 ms of each cut on the Mac, 20 December
        // 2026)
        let held = self.placed_children.entry(d).or_default();
        let same = held.front().is_some_and(|kept| {
            kept.children.same_parent(parent)
                || (kept.children.parents() == parent.tiles.len()
                    && kept.children.parent_identity(of.rule) == parent.identity(of.rule))
        });
        let kept = if same { held.pop_front() } else { None };
        let children = match kept.and_then(|kept| placed_in(today, &kept.world, kept.levels).map(|moved| (kept, moved)))
        {
            Some((kept, _)) if Arc::ptr_eq(&kept.world, today.world) => {
                self.rung_reused += 1;
                kept.children
            }
            Some((kept, (offset, scale))) => {
                self.rung_reused += 1;
                let within = In { text: here.text, levels: here.levels, rho: here.world.rho };
                kept.children.rebased(of.rule, &within, offset, scale)
            }
            None => {
                // (the rung above's children, if they cut the parent: its tiles' rings carried down from theirs; else
                // the same tiles' from the sets held at this level)
                let above =
                    self.placed_children.get(&(d - 1)).and_then(VecDeque::front).and_then(|held| held.in_today(today));
                let before: Vec<_> = self
                    .placed_children
                    .get(&d)
                    .into_iter()
                    .flatten()
                    .filter_map(|held| held.in_today(today))
                    .collect();
                sub_ground::Children::of(of, here, parent, above, &before)?
            }
        };
        let mut placed = PlacedChildren { children, world: today.world.clone(), levels: today.levels };
        let rung = placed.children.cut(of, here, parent, window, foot)?;
        self.hold_children(d, placed);
        Ok(rung)
    }

    /// Level d's children just cut from, held for its next cuts, here or ahead
    fn hold_children(&mut self, d: i64, placed: PlacedChildren) {
        // (a set most of whose rings came from the rung above is held no longer: a new one takes them from there too,
        // and asks the sets before only where it can't: Children::of())
        let held = self.placed_children.entry(d).or_default();
        held.retain(|older| 2 * older.children.ring_counts()[0] < older.children.parents());
        held.push_front(placed);
        held.truncate(HELD_SETS);
    }

    /// Whether every mesh asked is made, and no cut waits for the rest of its level's
    pub fn settled(&self) -> bool {
        self.meshes.settled() && !self.near.values().any(|cut| cut.waiting)
    }

    /// A supertile's mesh (super_mesh(): its key the kind, mirroring, outlined or the cores alone, and its split) and
    /// the key of the one given. One not made yet is asked of the workers, and till it's there the one of the same
    /// supertile with the nearest split is drawn in its place (its bars' parts a little longer or shorter, a frame or
    /// two); with none of that supertile, made at once. None for a mesh of the cores on a map without them.
    fn mesh(&mut self, map: &Arc<Map>, lane: Option<&Lane>, key: SuperKey) -> Option<(Gd<ArrayMesh>, usize, SuperKey)> {
        if let Some((mesh, triangles)) = self.meshes.get(&key) {
            return Some((mesh, triangles, key));
        }
        let (kind, mirror, outlined, split) = key;
        if !outlined {
            map.rule_floor.as_ref()?.drawing.cores()?;
        }
        let other = self
            .meshes
            .keys()
            .filter(|k| (k.0, k.1, k.2) == (kind, mirror, outlined))
            .min_by_key(|k| (k.3.abs_diff(split), k.3 < split))
            .copied();
        if let Some(other) = other {
            let owned = Arc::clone(map);
            if self.meshes.ask(lane, key, move || super_mesh(&owned, kind, mirror, outlined, split).unwrap_or_default())
                && let Some((mesh, triangles)) = self.meshes.get(&other)
            {
                return Some((mesh, triangles, other));
            }
        }
        let data = super_mesh(map, kind, mirror, outlined, split)?;
        let (mesh, triangles) = self.meshes.make(key, || data);
        Some((mesh, triangles, key))
    }

    /// The tick's levels drawn with no builds (`wanted`: the floor's, finest first, (d, shown, coarse)): the rungs they
    /// need kept, each level as supertiles where its rung's faces' sides leave it room (else it's built as before) or
    /// cut near the foot, and the coarser levels under a bar that holds the view neither drawn nor built. `foot`: the
    /// foot's place (map units, today's); `sight`: map units; `full`: how many tiles out each level is drawn at most;
    /// `outlines`: how far from the drone a level's tiles are outlined (map units; None: nowhere); `built`: whether a
    /// level's build was drawn last tick; `serves`: whether it has one that needn't be made again; `has_build`: whether
    /// it has one that can be drawn, due to be made again or not.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        map: &Map,
        of: &levels::Map,
        here: &Here,
        below: &Below,
        kept: &Levels,
        today: &Today,
        wanted: &[(i64, f64, bool)],
        foot: V3,
        sight: f64,
        height: f64,
        near: f64,
        full: &dyn Fn(i64) -> f64,
        outlines: &dyn Fn(i64) -> Option<f64>,
        built: &dyn Fn(i64) -> bool,
        serves: &dyn Fn(i64) -> bool,
        has_build: &dyn Fn(i64) -> bool,
    ) -> Result<Drawn, Stop> {
        // (what a bar may stray from the surface, of its distance: the map's)
        let flatness = map.constants.measures[0];
        let mut out = Drawn::default();
        self.sight_last = (sight, height);
        self.plan.clear();
        for near in self.near.values_mut() {
            near.used = false;
        }
        let Some(floor) = map.rule_floor.as_ref() else { return Ok(out) };
        let rule = of.rule;
        let (under, shrink) = (levels::under(below), tick::Shrink::Rule(rule));
        self.across = Some(tick::surface_unit(of.mesh, of.corner_edges, &here.world.n, here.levels, &under, &shrink));
        let j = levels_down(rule) as i64;
        let grown = rule.loop_factor.powi(j as i32);
        let tile = rule.radii.iter().copied().fold(0.0, f64::max);
        let (lo, hi) = wanted.iter().fold((i64::MAX, i64::MIN), |(lo, hi), w| (lo.min(w.0), hi.max(w.0)));
        let units: BTreeMap<i64, f64> = if lo <= hi {
            (lo - j..=hi).map(|d| (d, self.unit(rule, here.world.rho, here.levels, d))).collect()
        } else {
            BTreeMap::new()
        };
        let unit =
            |d: i64| units.get(&d).copied().unwrap_or_else(|| here.world.rho * rule.shrink_float(d, here.levels));
        // Each level's way and what it needs: supertiles from the rung j levels up out to its radius, or (None) its bars
        // cut near the foot from its own rung, out to its box's corner
        let mut ways: Vec<(i64, Option<f64>, f64)> = Vec::new();
        let mut needs: BTreeMap<i64, f64> = BTreeMap::new();
        // (a chart with the vertex fix: its rungs keep every tile that comes within their windows with any of what's split
        // from it, keep_near_placing())
        let whole_tiles = keep::fixes_corners(of.chart);
        // (and how many more of them the sight is across where the faces round the foot are squeezed: a torus's toward
        // its inner ring hold a level's tiles closer together than its unit says. Each face's narrowest way across,
        // from the rung kept last tick, 1 where there's none yet, STRETCH_MOST at most)
        let stretch = |r: i64| -> f64 {
            let Some(kept_rung) = self.rungs.get(&r) else { return 1.0 };
            let Some((_, scale)) = placed_in(today, &kept_rung.world, kept_rung.levels) else { return 1.0 };
            let own = unit(r);
            let owed = self.fits_owed.get(&r);
            kept_rung
                .rung
                .faces
                .iter()
                // (one still owed its first fit has its root's frame, which may be far from here: up to STRETCH_MOST
                // times too wide a box)
                .filter(|face| {
                    let taken = face.fit.is_some() || !face.corners.is_empty();
                    taken || owed.is_none_or(|(faces, _)| !faces.contains(&face.face))
                })
                .map(|face| own / (scale * narrowest(&face.frame)))
                .filter(|x| x.is_finite())
                .fold(1.0, f64::max)
                .min(STRETCH_MOST)
        };
        // (and a level due to be cut near whose tiles were drawn last tick: how far out they go, should that be too bent)
        let mut stay: BTreeMap<i64, f64> = BTreeMap::new();
        for &(d, _shown, _coarse) in wanted {
            let u = unit(d);
            if !(u > 0.0 && u.is_finite()) {
                continue;
            }
            let across = sight / u;
            // (a level cut near last frame drawn as supertiles again only past PATCH_BACK times the least, as a cells
            // map's patches: hovering where it's handed over, it went back and forth)
            let least = if self.is_near(d) { crate::patches::PATCH_BACK * SUPER_LEAST } else { SUPER_LEAST };
            let whole = across >= least * tile;
            let stays = !whole && across * HOLD >= SUPER_LEAST * tile && !serves(d) && self.is_whole(d);
            if (whole || stays) && d >= j {
                let (radius, out_to) = supers_reach(across, stretch(d - j), tile, full(d));
                if whole {
                    ways.push((d, Some(radius), u));
                } else {
                    stay.insert(d, radius);
                }
                let need = out_to * u + rule.pad * unit(d - j);
                let at = needs.entry(d - j).or_insert(0.0);
                *at = at.max(need);
            }
            if !whole {
                ways.push((d, None, u));
                let at = needs.entry(d).or_insert(0.0);
                *at = at.max(box_reach(across, tile, whole_tiles) * u);
            }
        }
        let spent_before = self.near_cuts.1;
        let ready = self.keep_rungs(of, here, below, kept, today, &needs, foot)?;
        // How far a rung's faces stray from their models out to `reach` round the foot (level units of the rung's
        // level; the faces whose own part comes that near), in today's map units (`scale`: the rung's world's units
        // in today's): each smooth face's fitted where the floor is (sub_ground::fitted()), and no further off at the
        // foot than a bar may stray at the nearest it's seen from (the drone's height, or the clip start's): the face
        // the drone is over held to the point below (`there`, the foot in the rung's world)
        let foot_off = crate::PATCH_FLAT * flatness * near;
        let over = below.face as i64;
        self.over = over;
        // (where on that face: exactly, by the point below's own place on it, sub_ground::below_at(); a face's model
        // has it only as well as the model is placed)
        let seen = sub_ground::below_seen(of, here, below).ok().flatten();
        // (each level's from one exact anchor and the point's move since: sub_ground::BelowAt)
        self.below_at.update(over, seen.as_ref());
        let below_at = std::cell::RefCell::new(std::mem::take(&mut self.below_at));
        let exact_at = |level: &Kept, face: i64| -> Option<[f64; 2]> {
            below_at.borrow_mut().at(rule, face, level.roots.get(&face)?, level.d)
        };
        // (past `most_allowed` the level isn't drawn from its faces, whatever the rest stray: those are fitted within
        // FIT_BUDGET. Near n 13 of the smooth Darb torus level 1 came to stray thousands of times what it may, and up to
        // 300 of rung 0's faces were fitted in the one tick: 17 to 45 ms in the cloud, 23 December 2026)
        let fitting = std::cell::Cell::new(0.0f64);
        let stray_of = |kept_rung: &mut KeptRung,
                        owed: &mut (BTreeSet<i64>, f64),
                        there: V3,
                        reach: f64,
                        scale: f64,
                        most_allowed: f64|
         -> Result<f64, Stop> {
            let Rung { level, faces } = &mut kept_rung.rung;
            let mut asked: Vec<(f64, usize, [f64; 2], bool)> = Vec::new();
            for (k, face) in faces.iter().enumerate().filter(|(_, face)| !face.exact) {
                let known = exact_at(level, face.face);
                let at = known.unwrap_or_else(|| sub_ground::from_root(face, there));
                let on = face.on_face(at);
                let off = (at[0] - on[0]).hypot(at[1] - on[1]);
                if off <= reach {
                    // (the face the drone is over before any other)
                    asked.push((if face.face == over { -1.0 } else { off }, k, at, known.is_some()));
                }
            }
            asked.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            owed.1 = reach;
            let mut most = 0.0f64;
            for (_, k, at, placed) in asked {
                let face = &mut faces[k];
                let known = most > most_allowed;
                // (one whose tiles aren't cut to it is only asked for its root's bend, never fitted but by an
                // extraordinary corner; and by one not at all then: its model was taken by the foot as the rung was
                // cut, and one the foot is far from, or behind a corner of, had another place for it each tick and was
                // fitted again every one, 7 of them and 0.3 ms a tick hovering over a smooth Penrose monkey)
                if known && (!face.corners.is_empty() || face.sides.is_some() && fitting.get() > FIT_BUDGET) {
                    owed.0.insert(face.face);
                    continue;
                }
                let began = std::time::Instant::now();
                let is_over = face.face == over;
                let fit = sub_ground::fitted_by(of, level, face, at, placed, there, reach, foot_off / scale, is_over)?;
                most = most.max(scale * fit);
                owed.0.remove(&face.face);
                if known {
                    fitting.set(fitting.get() + began.elapsed().as_secs_f64());
                }
            }
            Ok(most)
        };
        // (which faces come as near as a near cut serves, asked once a tick, when one's first cut)
        let mut within: Option<Vec<bool>> = None;
        let mut covered = false;
        let mut ways = VecDeque::from(ways);
        while let Some((d, supers, u)) = ways.pop_front() {
            if covered {
                out.unbuilt.insert(d);
                continue;
            }
            let from = if supers.is_some() { d - j } else { d };
            let Some(kept_rung) = self.rungs.get(&from).filter(|_| ready.contains(&from)) else {
                if out.why.is_empty() {
                    out.why = format!(" ({d}: no rung at {from})");
                }
                continue;
            };
            let Some((offset, scale)) = placed_in(today, &kept_rung.world, kept_rung.levels) else { continue };
            // The foot in the rung's world
            let there = [0, 1, 2].map(|a| (foot[a] - offset[a]) / scale);
            if let Some(radius) = supers {
                // Its pieces under the drone flat enough: the faces within a tile of the foot, a piece as wide as
                // the motif's widest polygon (the level's units: the rung's over LAMBDA^j)
                let by_foot = |face: &&RungFace| {
                    let at = sub_ground::from_root(face, there);
                    let on = face.on_face(at);
                    (at[0] - on[0]).hypot(at[1] - on[1]) * grown <= tile
                };
                let widest = floor.drawing.widest() / grown;
                // ... and its model the surface out to its radius: no further from it than the patches allow a cells
                // map's (a share of what a bar may stray, of that distance)
                let out_to = (radius + tile) / grown;
                // (a face whose model is the surface's own, a flat chart's, is drawn bent as it is: none strays)
                let allowed = crate::PATCH_FLAT * flatness * ((radius + tile) * u).max(near);
                // (one drawn with no build last tick, so or cut near as a climb has it, stays, however bent, till its
                // build is there: patches.rs's decide())
                let whole = self.is_whole(d);
                let stays = (whole || self.is_near(d)) && !built(d) && !has_build(d);
                let held = if whole { HOLD } else { 1.0 };
                let kept_rung = self.rungs.get_mut(&from).expect("kept");
                let stray =
                    stray_of(kept_rung, self.fits_owed.entry(from).or_default(), there, out_to, scale, held * allowed)?;
                let sag = kept_rung
                    .rung
                    .faces
                    .iter()
                    .filter(by_foot)
                    .map(|face| scale * face.piece_sag() * widest * widest)
                    .fold(0.0, f64::max);
                let sag_allowed = PIECE_SAG * crate::PLAIN_BEHIND * near;
                if stray > held * allowed || sag > held * sag_allowed {
                    if out.why.is_empty() {
                        let kept = if stays { " kept" } else { "" };
                        out.why = format!(
                            " ({d}: bent {stray:.2e} of {allowed:.2e}, sags {sag:.2e} of {sag_allowed:.2e}){kept}"
                        );
                    }
                    if !stays {
                        continue;
                    }
                }
                self.plan.insert(d, radius);
                out.supers.push(d);
                if stray <= SPARE * allowed && sag <= SPARE * sag_allowed && !stay.contains_key(&d) {
                    out.unbuilt.insert(d);
                }
                continue;
            }
            // Cut near the foot on each of the rung's faces (kept while it serves: patches.rs's near()), if the surface
            // is flat enough out to the box's corner: by each cut's own model (sub_ground::local(), the surface at the
            // foot to its second order), measured before it's cut (sub_ground::local_stray()) and kept with it. Its box is
            // the sight and a quarter each way in the map (the rung's world's units), however the face's tiles are
            // squeezed or drawn out there, and holds no more of them than one STRETCH_MOST times as wide where neither
            let (reach, most) = (NEAR_REACH * sight / scale, STRETCH_MOST * NEAR_REACH * sight / u);
            let allowed_to =
                |reach: f64| crate::PATCH_FLAT * flatness * (std::f64::consts::SQRT_2 * reach * scale).max(near);
            let allowed = allowed_to(reach);
            // (its cuts drawn last frame: those not used were let go in place())
            let was_near = self.is_near(d);
            // (and one that has no build yet stays as it was cut, however bent, as the supertiles do. So do those, cut
            // near where they'd be too few to be drawn on as they were: `stay`)
            let was_whole = self.is_whole(d) && !stay.contains_key(&d);
            let stays = (was_near || was_whole) && !built(d) && !has_build(d);
            let bent = if was_near { HOLD * allowed } else { allowed };
            let limit = if stays { f64::INFINITY } else { bent };
            let mut stray = 0.0f64;
            let mut fresh: Vec<((usize, i64), RungFace, [f64; 2], f64, Square)> = Vec::new();
            // (each with where it is among the rung's: looked for by its number, a level 0 on all of a mesh's faces took
            // a walk of them all for each one cut)
            let mut faces: Vec<(usize, i64)> =
                self.rungs[&from].rung.faces.iter().enumerate().map(|(k, face)| (k, face.face)).collect();
            // (the face it was too bent by last tick first: it's likely to be again, and then no other is measured. A
            // level that comes to be cut near only as the drone nears the surface was measured on every face before
            // that one every tick till then: 150 faces and 2 ms a tick for a second and more of the smooth Penrose
            // monkey's dive, in the cloud, 25 December 2026)
            if let Some(first) = self.bent_at.remove(&d).and_then(|f| faces.iter().position(|&(_, face)| face == f)) {
                faces[..=first].rotate_right(1);
            }
            for &(k, f) in &faces {
                let key = (d, f);
                // (and while it strays by no more than a level drawn so may, HOLD: what it strays by is of the box it
                // was cut for, what's allowed of the sight now, less every frame of a dive. Kept past that, the level
                // was ruled too bent and drawn by nothing for a frame, then cut again within what's allowed: a level
                // of the near ones every few frames, and where its bar held the view the next coarser one's color
                // over it all (the smooth Penrose monkey's slow dive, 14 December 2026: 10 to 12% of the picture))
                let (mut why, mut inside) = (0, false);
                let serving = self.near.get(&key).and_then(|cut| {
                    placed_in(today, &cut.world, cut.levels).and_then(|(o, s)| {
                        // (how far the foot has gone since it was cut: from the foot then, not the cut's own place, which on a
                        // face the drone isn't over is its model's point carried past the face's side to the foot's
                        // place, off it by the model's reach: those cuts served no frame, and were measured and cut
                        // again every one, 20 to 27 ms of the headset's tick a frame on the Penrose monkey, 14 December
                        // 2026)
                        let apart = norm([0, 1, 2].map(|a| o[a] + s * cut.asked[a] - foot[a]));
                        // (why one's cut again, counted for the stats line: its box outgrown, its finest part, its
                        // model's stray)
                        // (its box as wide as it reached, or, where it couldn't reach the sight it was cut for
                        // (STRETCH_MOST), that sight and a quarter: cut again, it would reach no further)
                        let cover = (s * cut.reach).max(NEAR_REACH * s * cut.sight);
                        inside = apart < cover;
                        let (reach, fine, strays) = (
                            (apart + sight) / cover > 1.0,
                            (s * cut.fine).max(apart) / (NEAR_COARSE * near) > 1.0,
                            !stays && s * cut.stray > HOLD * allowed,
                        );
                        why = if reach {
                            1
                        } else if fine {
                            2
                        } else if strays {
                            3
                        } else {
                            0
                        };
                        (!(reach || fine || strays)).then_some(s * cut.stray)
                    })
                });
                if let Some(kept) = serving {
                    stray = stray.max(kept);
                    continue;
                }
                // (one outgrown and cut again only while this tick's cutting is within NEAR_RECUT_BUDGET: past it, drawn
                // as it is till a later tick, its box a frame or two short of the sight. Climbing fast, every level's
                // cut was outgrown within frames and all of them cut again at once, the ground 55 ms of the headset's
                // frame on the smooth Penrose monkey; a new one, where nothing of the level is drawn yet, is cut all
                // the same)
                // (and only while the foot is still in its box: one left far behind (a reset, a replay's seek) would draw
                // nothing under the drone, and its cover hide every coarser level, the review of 17 December 2026)
                if why != 0
                    && inside
                    && self.near_cuts.1 - spent_before > NEAR_RECUT_BUDGET
                    && let Some(cut) = self.near.get(&key)
                {
                    let held = placed_in(today, &cut.world, cut.levels).map_or(0.0, |(_, s)| s * cut.stray);
                    // (and within the limit, though its stray may be why it's cut again: taken as it is, the level was
                    // ruled too bent below, its cuts let go and nothing of it drawn that frame, and all of them made
                    // anew the next, past any budget: 7 to 10 levels in 20 s of diving and climbing on the Penrose
                    // torus, all with no bar in sight any more. The code review of 25 December 2026)
                    stray = stray.max(held.min(limit));
                    self.recut_put_off += 1;
                    continue;
                }
                self.recut[why] += 1;
                // (a face past the sight and a quarter has nothing of the level in sight, nor will while a cut made now
                // would serve. A rung has them out to three sights and more: a climb over the Darb torus, whose level 0
                // is a handful of tiles to the sight, had 670 of them cut in the one tick a wider rung came, none of
                // them in sight, 29 ms of the Mac's tick, 1 January 2027)
                let within = match &within {
                    Some(within) => within,
                    None => within.insert(sub_ground::faces_within(of, here, foot, NEAR_REACH * sight)?),
                };
                if !within[f as usize] {
                    let cut = NearCut::bare(&self.rungs[&from], there, sight / scale, true);
                    if let Some(was) = self.near.insert(key, cut) {
                        was.free();
                    }
                    continue;
                }
                // (its place on the face is by the face's model: one still owed is fitted first, FIT_BUDGET)
                if let Some((owed, reach)) = self.fits_owed.get_mut(&from)
                    && owed.contains(&f)
                {
                    let Rung { level, faces } = &mut self.rungs.get_mut(&from).expect("kept").rung;
                    let face = &mut faces[k];
                    let known = exact_at(level, f);
                    let at = known.unwrap_or_else(|| sub_ground::from_root(face, there));
                    let (known, off, is_over) = (known.is_some(), foot_off / scale, f == over);
                    sub_ground::fitted_by(of, level, face, at, known, there, *reach, off, is_over)?;
                    owed.remove(&f);
                }
                let KeptRung { rung: Rung { level, faces }, world, .. } = self.rungs.get_mut(&from).expect("kept");
                let face = &mut faces[k];
                let (at, looked_for) = match exact_at(level, f) {
                    Some(at) => (at, false),
                    None => sub_ground::foot_on(of, world, level, face, there, foot_off / scale, reach)?,
                };
                let kept_rung = &self.rungs[&from];
                let face = &kept_rung.rung.faces[k];
                // (the most its box may be: as wide as it's ever cut where the face's tiles are their own size, and by the
                // face's model, twice over for what that may be off. The cut's own model costs more to make than most
                // faces have to cut)
                let by_model = Square::on_map(&face.tangents_at(face.on_face(at)), reach, most).wider(2.0);
                let boxes = [Square::plain(most), by_model];
                // (none of its box on the face, or the face nowhere near the foot, which its model isn't asked where the
                // place was looked for on the surface: nothing of the level there)
                let widest = STRETCH_MOST * std::f64::consts::SQRT_2 * reach;
                if !looked_for && sub_ground::clear_of(face, at, there, widest)
                    || !boxes.iter().any(|square| sub_ground::reaches(face, at, square))
                {
                    if let Some(cut) = self.near.remove(&key) {
                        cut.free();
                    }
                    continue;
                }
                // (none of its tiles near the widest box it may be cut to: nothing of the level there, so nothing to
                // measure, how far the surface strays there being nobody's matter, nor to cut. Where the sight holds
                // hundreds of the map's faces, nearly all are such: of the smooth Penrose monkey's 1,362 of two levels
                // some 1,355, measured and cut in one tick of each dive, 14 of its 20 ms in the cloud, and placed every
                // frame while kept, 25 December 2026)
                if !boxes.iter().any(|square| sub_ground::tiles_near(rule, &kept_rung.rung, face, at, square)) {
                    let cut = NearCut::bare(kept_rung, there, sight / scale, false);
                    if let Some(was) = self.near.insert(key, cut) {
                        was.free();
                    }
                    continue;
                }
                let began = std::time::Instant::now();
                // (each corner on the surface as it is at the foot to its second order, from the foot's place there,
                // its normal the surface's at it: sub_ground::local())
                let model =
                    sub_ground::local(of, &kept_rung.rung.level, face, at, (face.face == over).then_some(there))?;
                // (its box by this cut's own model, the surface at the foot: by the rung's faces' fitted frames it fell
                // short of the sight where the surface at the foot is narrower, served no frame and was cut again every
                // one, 18,000 cuts a second climbing the smooth Penrose monkey, the ground 55 ms of the headset's frame,
                // the user's flight of 14 December 2026. Its stray against what a box that wide may stray by, in this
                // level's terms)
                let square = Square::on_map(&model.frame, reach, most);
                let corners = square.wider(std::f64::consts::SQRT_2);
                let own = sub_ground::local_stray(of, &kept_rung.rung.level, &model, at, &corners)? * allowed
                    / allowed_to(square.reach());
                stray = stray.max(scale * own);
                self.near_cuts.1 += began.elapsed().as_secs_f64();
                fresh.push(((k, f), model, at, own, square));
                // (past what it may stray by, the level isn't drawn so: its other faces neither measured nor cut. Each
                // face cut before it was measured, a level ruled too bent cost every frame what drawing it would: the
                // dive's start on the smooth Penrose monkey, a few coarse levels of 25 faces each ruled so frame after
                // frame, 29 to 35 ms a frame where it had been 18 to 21)
                if stray > limit {
                    self.bent_at.insert(d, f);
                    break;
                }
            }
            if stray > limit {
                if out.why.is_empty() {
                    out.why = format!(" ({d}: bent {stray:.2e} of {allowed:.2e} cut near)");
                }
                // (its tiles, flat till now, had room to spare, so no build stood in: they stay while it's made. A
                // coarse level of 7,000 bars was drawn by nothing for that long, 1.5 s into a dive of the smooth Penrose
                // monkey, and by the builders' pace another: 25 December 2026)
                if let Some(&radius) = stay.get(&d) {
                    ways.push_front((d, Some(radius), u));
                }
                continue;
            }
            if stray > bent && out.why.is_empty() {
                out.why = format!(" ({d}: bent {stray:.2e} of {allowed:.2e} cut near) kept");
            }
            // (a level whose build is drawn (`built`) has its first cuts made within NEAR_RECUT_BUDGET a tick, the
            // build drawn till every face's is there: where the sight holds hundreds of the map's faces, each its own
            // cut and mesh, all were made in the tick the level was first cut near: 200 to 374 on the Darb sphere, its
            // coarsest level on every dive of a yoyo, 26 to 43 ms of the headset's tick, 18 December 2026)
            let mut owed = 0;
            for ((k, f), model, at, own, square) in fresh {
                let key = (d, f);
                if !self.near.contains_key(&key) && self.near_cuts.1 - spent_before > NEAR_RECUT_BUDGET && built(d) {
                    owed += 1;
                    continue;
                }
                let kept_rung = &self.rungs[&from];
                let face = &kept_rung.rung.faces[k];
                let began = std::time::Instant::now();
                // (finer by the level's number, so levels cut in one tick don't wear out in one)
                let fine_units = NEAR_FINE * near / (1u32 << d.rem_euclid(4)) as f64;
                // (outlined where the drone is within its outlines' reach of a tile, as the supertiles and a build)
                let outlined = outlines(d).map_or(-1.0, |w| w / u);
                let found = sub_ground::near(
                    rule,
                    &kept_rung.rung,
                    face,
                    floor.drawing.outlined(),
                    floor.drawing.cores(),
                    outlined,
                    height / u,
                    at,
                    &square,
                    fine_units / (scale * square.unit),
                );
                let Some(found) = found else {
                    // (its box just past the face, which the wider ones it was asked for by weren't)
                    let cut = NearCut::bare(kept_rung, there, sight / scale, true);
                    if let Some(was) = self.near.insert(key, cut) {
                        was.free();
                    }
                    continue;
                };
                let base = model.surface_at(at);
                let mut mesh = MeshBuilder::default();
                let mut c = 0;
                for (&size, &code) in found.sizes.iter().zip(&found.codes) {
                    let mut corners = Vec::with_capacity(size);
                    let mut normals = Vec::with_capacity(size);
                    for p in &found.corners[c..c + size] {
                        let on = [at[0] + p[0], at[1] + p[1]];
                        let point = model.surface_at(on);
                        corners.push([0, 1, 2].map(|a| (point[a] - base[a]) as f32));
                        let [tx, ty] = model.tangents_at(on);
                        normals.push(unit_normal(tx, ty));
                    }
                    c += size;
                    mesh.polygon_shaded(corners, &normals, crate::patches::coded(code as i64));
                }
                let data = mesh.finish();
                let node = self.near.remove(&key).and_then(NearCut::node);
                // (the cut's corners are from the foot's place on the face, in the rung's world)
                let on = [0, 1, 2].map(|a| face.place[a] + base[a]);
                let (world, levels) = (kept_rung.world.clone(), kept_rung.levels);
                let mut cut = NearCut {
                    bars: None,
                    world,
                    levels,
                    asked: there,
                    sight: sight / scale,
                    // (and no further than the rung has every tile)
                    reach: square.reach().min(tiles_out_to(&kept_rung.rung.level, there)),
                    fine: fine_units / scale,
                    stray: own,
                    cover: found.cover,
                    used: false,
                    waiting: false,
                };
                if data.triangles() > 0 {
                    cut.bars = Some(Box::new(NearBars {
                        mesh: data.mesh(),
                        triangles: data.triangles(),
                        foot: on,
                        outlined: outlined >= 0.0,
                        node,
                        fresh: true,
                        model,
                        root: kept_rung.rung.level.roots.get(&f).cloned(),
                        below_at: None,
                    }));
                } else if let Some((mut node, _)) = node {
                    node.queue_free();
                }
                self.near.insert(key, cut);
                // (its mesh's making with it: most of a cut's time in the headset)
                self.near_cuts = (self.near_cuts.0 + 1, self.near_cuts.1 + began.elapsed().as_secs_f64());
            }
            if owed > 0 {
                let own: BTreeSet<i64> = faces.iter().map(|&(_, f)| f).collect();
                for (_, cut) in self.near.iter_mut().filter(|(key, _)| key.0 == d && own.contains(&key.1)) {
                    (cut.used, cut.waiting) = (true, true);
                }
                if out.why.is_empty() {
                    out.why = format!(" ({d}: {owed} faces' cuts to come)");
                }
                continue;
            }
            let (mut held, mut drawn) = (true, false);
            for &(_, f) in &faces {
                let key = (d, f);
                if let Some(cut) = self.near.get_mut(&key) {
                    cut.used = true;
                    cut.waiting = false;
                    if let Some(bars) = cut.bars.as_mut() {
                        bars.below_at = bars.root.as_ref().and_then(|root| below_at.borrow_mut().at(rule, f, root, d));
                    }
                    held &= cut.cover;
                    drawn = true;
                }
            }
            if drawn {
                out.near.push(d);
            }
            covered = drawn && held;
            if drawn && stray <= SPARE * allowed {
                out.unbuilt.insert(d);
            }
        }
        // (the faces still owed a fit, those of levels no longer asked for too: a face's place at the foot is only as
        // good as its model, and all those owed would otherwise be fitted in the tick the level is first cut near)
        'owed: for (d, (owed, reach)) in self.fits_owed.iter_mut().filter(|(_, (owed, _))| !owed.is_empty()) {
            let Some(kept_rung) = self.rungs.get_mut(d) else { continue };
            let Some((offset, scale)) = placed_in(today, &kept_rung.world, kept_rung.levels) else { continue };
            let there = [0, 1, 2].map(|a| (foot[a] - offset[a]) / scale);
            let Rung { level, faces } = &mut kept_rung.rung;
            for face in faces.iter_mut().filter(|face| !face.exact) {
                if fitting.get() > FIT_BUDGET {
                    break 'owed;
                }
                if !owed.contains(&face.face) || !face.corners.is_empty() {
                    continue;
                }
                let began = std::time::Instant::now();
                let known = exact_at(level, face.face);
                let at = known.unwrap_or_else(|| sub_ground::from_root(face, there));
                let (known, off, is_over) = (known.is_some(), foot_off / scale, face.face == over);
                sub_ground::fitted_by(of, level, face, at, known, there, *reach, off, is_over)?;
                owed.remove(&face.face);
                fitting.set(fitting.get() + began.elapsed().as_secs_f64());
            }
        }
        // (kept for the next tick: a tick that stopped early lost it, anchored again then)
        self.below_at = below_at.into_inner();
        Ok(out)
    }

    /// Whether level d was cut near last tick, or drawn as supertiles
    fn is_near(&self, d: i64) -> bool {
        self.near.range((d, i64::MIN)..=(d, i64::MAX)).next().is_some()
    }

    fn is_whole(&self, d: i64) -> bool {
        self.rows.range((d, i64::MIN)..=(d, i64::MAX)).next().is_some()
    }

    /// The levels drawn this tick placed about the camera (map units, today's): each supertile node's instances
    /// written where its rung was cut again or the foot has moved on (`foot`: today's), the node moved; each near
    /// cut's node placed (`material` makes one: the built levels' material); the rest let go.
    #[allow(clippy::too_many_arguments)]
    pub fn place(
        &mut self,
        parent: &mut Node3D,
        map: &Arc<Map>,
        lane: Option<&Lane>,
        today: &Today,
        camera: V3,
        foot: V3,
        height: f64,
        near: f64,
        placed: &[Placed],
        ranks: &Ranks,
        material: &dyn Fn(i64) -> Gd<ShaderMaterial>,
    ) {
        self.triangles = 0;
        self.placed_last.clear();
        (self.sent, self.shown) = (0, (0, 0));
        self.meshes.tick();
        let began = std::time::Instant::now();
        let faded: BTreeMap<i64, f64> = placed
            .iter()
            .map(|level| {
                let was = self.faded.get(&level.d).copied().unwrap_or(0.0);
                let step = 1.0 / FADE_FRAMES;
                (level.d, if level.shown > was { (was + step).min(level.shown) } else { (was - step).max(level.shown) })
            })
            .collect();
        self.faded = faded;
        for row in self.rows.values_mut() {
            row.used = false;
        }
        // Each row's texels this frame (its index, ROW_TEXELS of four floats), and the batches whose instances changed
        let mut texels: Vec<(usize, [f32; 4 * ROW_TEXELS])> = Vec::new();
        let mut dirty: BTreeSet<BatchKey> = BTreeSet::new();
        if let Some(floor) = map.rule_floor.as_ref() {
            let rule = floor.rule;
            let cores = floor.drawing.cores().is_some();
            let j = levels_down(rule) as i64;
            let grown = rule.loop_factor.powi(j as i32);
            let tile = rule.radii.iter().copied().fold(0.0, f64::max);
            for level in placed {
                let d = level.d;
                let Some(&radius) = self.plan.get(&d) else { continue };
                let u = self.unit(rule, map.rho, today.levels, d);
                self.placed_last.insert(d, (level.outline_within.map_or(-1.0, |w| w / u), level.shown));
                let Some(kept_rung) = self.rungs.get(&(d - j)) else { continue };
                let Some((offset, scale)) = placed_in(today, &kept_rung.world, kept_rung.levels) else { continue };
                let number = kept_rung.number;
                let there = [0, 1, 2].map(|a| (foot[a] - offset[a]) / scale);
                let split =
                    (u * tile / (PIECE * near)).log2().ceil().clamp(0.0, crate::patches::PATCH_SPLIT_MOST) as u32;
                let by_foot = if split > 0 { BY_FOOT * tile } else { f64::INFINITY };
                let (tiles, rel) = (Arc::clone(&kept_rung.rung.level.tiles), Arc::clone(&kept_rung.rung.level.rel));
                // The level's material: its share shown and draw order
                let shown = self.faded.get(&d).copied().unwrap_or(level.shown);
                for (_, (ordered, was)) in self.materials.range_mut((d, false)..=(d, true)) {
                    ordered.order(ranks.of(d));
                    if *was != shown {
                        ordered.material.set_shader_parameter("shown", &shown.to_variant());
                        *was = shown;
                    }
                }
                // (the rung's faces read where they are, not copied: a copy a frame of every face's rows, up to 49,000
                // of them, and where the Mac's memory was short that copy's allocating alone was 55 to 63 ms of a
                // frame, 20 December 2026)
                let faces = &self.rungs[&(d - j)].rung.faces;
                for face in faces {
                    // The face's place: at the surface where the foot was when its instances were written (the rung's
                    // level units from the face's root), about the camera, its corners placed by the shader from there:
                    // the face's tangents and curve at that point, in the map's units a supertile unit (the rung's
                    // level unit over LAMBDA^j). (From where the foot was: a root can be far from the drone, and a
                    // corner a float's digits of that distance off: a coarse level a million of the drone's heights
                    // off its root was drawn over the camera, the floor all its color. Each corner by the curve: a
                    // flat chart's face is bilinear, and a torus's quads strayed from their frame across a level's
                    // radius, so its coarse levels were built, and late.)
                    let placed_at = |from: [f64; 2]| {
                        let on = face.surface_at(from);
                        [0, 1, 2].map(|a| (offset[a] + scale * (face.place[a] + on[a]) - camera[a]) as f32)
                    };
                    let bent_at = |from: [f64; 2]| -> [[f32; 3]; 5] {
                        let v = |w: V3, by: f64| [0, 1, 2].map(|a| (scale * w[a] / by) as f32);
                        let [tx, ty] = face.tangents_at(from);
                        let [xx, xy, yy] = face.curve;
                        [v(tx, grown), v(ty, grown), v(xx, grown * grown), v(xy, grown * grown), v(yy, grown * grown)]
                    };
                    let foot_at = sub_ground::from_root(face, there);
                    // (cut at its sides if one comes within the level's radius and a tile of the foot: level units)
                    let room = face
                        .sides
                        .iter()
                        .flatten()
                        .map(|&(a, c)| (c - (a[0] * foot_at[0] + a[1] * foot_at[1])) * grown)
                        .fold(f64::INFINITY, f64::min);
                    let clipped = room < radius + tile;
                    // How far from the foot its bars are drawn, and outlined from the camera, the level's units
                    // (out to its radius from the foot; outlined where the drone is within its outlines' reach, the
                    // level's units)
                    let window = radius;
                    let outline = if cores { level.outline_within.map(|w| w / u) } else { None };
                    let drone = height / u;
                    let q = outline.map(|o| drone * drone - o * o);
                    let key = (d, face.face);
                    if !self.rows.contains_key(&key) {
                        let index = self.free_rows.pop().unwrap_or_else(|| {
                            self.row_count += 1;
                            self.row_count - 1
                        });
                        self.rows.insert(
                            key,
                            Row { index, filled: None, blocks: BTreeMap::new(), used: false, far: f32::INFINITY },
                        );
                    }
                    let row = self.rows.get_mut(&key).expect("just made");
                    row.used = true;
                    // (written again once the foot has moved on, the level's radius grown past what was written or
                    // shrunk to half of it, or the drone come down or gone up past a height where a tile would be
                    // outlined otherwise: in a dive the height changes a share every frame, and most levels' tiles are
                    // all outlined or none; where its instances are from moved only with the foot or the radius, so
                    // the same tiles are the same floats, and aren't sent)
                    let (refill, from) = match row.filled {
                        Some(was)
                            if was.number == number
                                && was.split == split
                                && was.clipped == clipped
                                && was.outline.is_some() == outline.is_some() =>
                        {
                            let moved = (foot_at[0] - was.from[0]).hypot(foot_at[1] - was.from[1]) * grown;
                            let anew = moved > (0.5 * by_foot).min(REFILL * was.window)
                                || moved + window > (1.0 + REFILL) * was.window
                                || 2.0 * window < was.window;
                            let crossed = q.is_some_and(|q| !(was.band.0 < q && q <= was.band.1));
                            (anew || crossed, if anew { foot_at } else { was.from })
                        }
                        _ => (true, foot_at),
                    };
                    if refill {
                        // Its instances, by batch: the rung's tiles on the face whose supertiles reach the level's radius
                        // round the foot, and as far as the foot may go before they're written again; those the drone
                        // is within the outlines' reach of outlined, the rest the cores alone (each supertile one or the
                        // other; the outlined bars alone on a map with no cores); each turned as it is
                        let written =
                            if from == foot_at { window } else { row.filled.map_or(window, |was| was.window) };
                        let reach =
                            (1.0 + REFILL) * written + (foot_at[0] - from[0]).hypot(foot_at[1] - from[1]) * grown;
                        let mut band = (f64::NEG_INFINITY, f64::INFINITY);
                        let mut blocks: BTreeMap<BatchKey, Vec<f32>> = BTreeMap::new();
                        let index = row.index as f32;
                        for &t in &face.rows {
                            let (kind, mirror) = (tiles.kind[t] as usize, tiles.mirror[t]);
                            let m = sub_ground::tile_middle(rule, kind, tiles.rot[t] as u8, mirror);
                            let apart_from = |p: [f64; 2]| {
                                ((rel[t][0] + m[0] - p[0]).hypot(rel[t][1] + m[1] - p[1]) - rule.radii[kind]) * grown
                            };
                            let apart = apart_from(foot_at);
                            if apart > reach {
                                continue;
                            }
                            // (its bars reach out of the tile by the rule's pad at most)
                            let split = if apart_from(from) <= by_foot + rule.pad * grown { split } else { 0 };
                            // (outlined where the drone's height squared less the reach squared is at most minus its
                            // distance squared: the band the height may move in without any changing)
                            let near = match q {
                                Some(q) => {
                                    let at = -apart.max(0.0).powi(2);
                                    if at >= q {
                                        band.1 = band.1.min(at);
                                    } else {
                                        band.0 = band.0.max(at);
                                    }
                                    at >= q
                                }
                                None => false,
                            };
                            // (its place on the face from where its row is from, its turn and its row: the shader puts
                            // its corners on the face)
                            let turn = rule.orient[tiles.rot[t] as usize][0];
                            let (x, y) =
                                ((grown * (rel[t][0] - from[0])) as f32, (grown * (rel[t][1] - from[1])) as f32);
                            let angle = turn[1][0].atan2(turn[0][0]) as f32;
                            blocks.entry((d, kind, mirror, near || !cores, split, clipped)).or_default().extend([
                                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, angle, index,
                            ]);
                        }
                        for key in row.blocks.keys().chain(blocks.keys()) {
                            if row.blocks.get(key) != blocks.get(key) {
                                dirty.insert(*key);
                            }
                        }
                        row.blocks = blocks;
                        let window = if from == foot_at { window } else { written };
                        row.filled = Some(Filled { number, from, split, clipped, window, outline, band });
                    }
                    // Its texels: where it is about the camera and its level's row; its tangents and how many sides it's
                    // cut at (-1: not shown, a face Godot can't place, past a float's range); its curve, where it's
                    // from (the level's units from its root) and its sides in its frame
                    let Some(was) = row.filled else { continue };
                    let (at, bent) = (placed_at(was.from), bent_at(was.from));
                    // (counted when it isn't: a face a frame, so the list made only then)
                    let values = || at.iter().chain(bent.iter().flatten()).copied();
                    let shown = values().all(crate::drawn_within) || crate::placeable(&values().collect::<Vec<f32>>());
                    row.far =
                        if shown { (at[0] * at[0] + at[1] * at[1] + at[2] * at[2]).sqrt() } else { f32::INFINITY };
                    let sides = face.sides.iter().flatten().take(if clipped { 4 } else { 0 });
                    let from_root = [(grown * was.from[0]) as f32, (grown * was.from[1]) as f32];
                    let mut t = [0.0f32; 4 * ROW_TEXELS];
                    let mut put = |texel: usize, xyz: [f32; 3], w: f32| {
                        t[4 * texel..4 * texel + 4].copy_from_slice(&[xyz[0], xyz[1], xyz[2], w])
                    };
                    put(0, at, 0.0);
                    put(1, bent[0], if shown { sides.clone().count() as f32 } else { -1.0 });
                    put(2, bent[1], from_root[0]);
                    put(3, bent[2], from_root[1]);
                    put(4, bent[3], 0.0);
                    put(5, bent[4], 0.0);
                    for (k, &(a, c)) in sides.enumerate() {
                        put(6 + k, [a[0] as f32, a[1] as f32, (c * grown) as f32], 0.0);
                    }
                    texels.push((row.index, t));
                }
            }
        }
        // The rows and levels not drawn let go (their batches written again without them)
        let gone: Vec<(i64, i64)> = self.rows.iter().filter(|(_, row)| !row.used).map(|(key, _)| *key).collect();
        for key in gone {
            if let Some(row) = self.rows.remove(&key) {
                dirty.extend(row.blocks.keys());
                self.free_rows.push(row.index);
            }
        }
        let drawn: BTreeSet<i64> = placed.iter().map(|p| p.d).collect();
        for ((_, clipped), (ordered, _)) in self.materials.extract_if(.., |(d, _), _| !drawn.contains(d)) {
            let kept = &mut self.spares.materials[clipped as usize];
            if kept.len() < SPARE_KEPT {
                kept.push(ordered);
            }
        }
        // (a level no longer drawn its nodes let go with its material: kept, its instances stood drawn as last written,
        // on rows other levels' faces had taken since, and a level drawn again had them still, with the material it
        // had, its share frozen)
        for (_, batch) in self.batches.extract_if(.., |key, _| !drawn.contains(&key.0)) {
            self.spares.keep_batch(batch);
        }
        // (one drawn with another's mesh, its own asked of the workers, given its own once that's made: emptied
        // first and written again whole, as a mesh set where there are instances reads them back from the GPU,
        // frames/layout.rs's remesh())
        for (key, batch) in self.batches.iter_mut() {
            let own = (key.1, key.2, key.3, key.4);
            if batch.mesh != own
                && let Some((mesh, triangles)) = self.meshes.get(&own)
            {
                batch.multimesh.set_instance_count(0);
                batch.multimesh.set_mesh(&mesh);
                (batch.triangles, batch.mesh, batch.capacity) = (triangles, own, 0);
                dirty.insert(*key);
            }
        }
        // The batches whose instances changed: each written again whole, every row's instances of its mesh in turn
        for key in dirty {
            if !drawn.contains(&key.0) {
                continue;
            }
            let Some((mesh, triangles, given)) = self.mesh(map, lane, (key.1, key.2, key.3, key.4)) else { continue };
            let count = blocks(&self.rows, key).map(<[f32]>::len).sum::<usize>() / INSTANCE;
            if count == 0 {
                if let Some(batch) = self.batches.remove(&key) {
                    self.spares.keep_batch(batch);
                }
                continue;
            }
            let supers = self.material(map, key.0, key.5, ranks);
            let batch = self.batches.entry(key).or_insert_with(|| {
                if let Some(mut batch) = self.spares.batches.get_mut(&given).and_then(Vec::pop) {
                    if batch.material != supers {
                        batch.node.set_material_override(&supers);
                        batch.material = supers.clone();
                    }
                    batch.node.set_visible(true);
                    return batch;
                }
                let mut multimesh = MultiMesh::new_gd();
                multimesh.set_transform_format(TransformFormat::TRANSFORM_3D);
                multimesh.set_use_custom_data(true);
                multimesh.set_mesh(&mesh);
                let mut node = MultiMeshInstance3D::new_alloc();
                node.set_multimesh(&multimesh);
                node.set_material_override(&supers);
                // (its corners are placed in the shader, out of its instances' reach: never culled)
                node.set_custom_aabb(Aabb::new(Vector3::splat(-1.0e30), Vector3::splat(2.0e30)));
                parent.add_child(&node);
                let material = supers.clone();
                Batch { node, multimesh, material, triangles, mesh: given, capacity: 0, count: 0 }
            });
            // (room for twice as many, kept till it's four times too big: setting the count makes its buffers anew)
            if count > batch.capacity || 4 * count.max(8) < batch.capacity {
                batch.capacity = (2 * count).max(16);
                batch.multimesh.set_instance_count(batch.capacity as i32);
            }
            batch.multimesh.set_visible_instance_count(count as i32);
            // (every row's written where Godot takes them from)
            let mut sent = PackedFloat32Array::new();
            sent.resize(batch.capacity * INSTANCE);
            let mut to = sent.as_mut_slice();
            for block in blocks(&self.rows, key) {
                let (here, rest) = to.split_at_mut(block.len());
                here.copy_from_slice(block);
                to = rest;
            }
            batch.multimesh.set_buffer(&sent);
            self.sent += sent.len();
            batch.count = count;
        }
        for batch in self.batches.values() {
            self.triangles += batch.triangles * batch.count;
            self.shown = (self.shown.0 + 1, self.shown.1 + batch.count);
        }
        // The rows' texels, sent (a new texture given to every level's material; a level's new material is given it as
        // it's made)
        if send_rows(&mut self.rows_texture, self.row_count.next_power_of_two().max(16), &texels) == Some(true)
            && let Some(texture) = self.rows_texture.as_ref()
        {
            let spares = self.spares.materials.iter_mut().flatten();
            for ordered in self.materials.values_mut().map(|(ordered, _)| ordered).chain(spares) {
                ordered.material.set_shader_parameter("rows", &texture.to_variant());
            }
        }
        // The near cuts placed
        for ((d, _f), cut) in self.near.iter_mut().filter(|(_, cut)| cut.used) {
            let Some(bars) = cut.bars.as_mut() else { continue };
            let (node, material) = bars.node.get_or_insert_with(|| {
                if let Some((node, mut ordered)) = self.spares.near.pop() {
                    ordered.material.set_shader_parameter("table", &crate::patches::color_table(map, *d));
                    return (node, ordered);
                }
                let mut node = MeshInstance3D::new_alloc();
                let material = Ordered::new(material(*d));
                node.set_material_override(&material.material);
                parent.add_child(&node);
                (node, material)
            });
            if bars.fresh {
                node.set_mesh(&bars.mesh);
                bars.fresh = false;
            }
            // (one waiting for the rest of its level's: its node made, not shown)
            if cut.waiting {
                node.set_visible(false);
                continue;
            }
            material.order(ranks.of(*d));
            // (held to the point below where the drone is over its face: moved by what its model is off there. Taken
            // at its own foot, the model's tangents are its chart's to some five digits, and a cut kept while the drone
            // flies NEAR_COARSE heights on was off under it by that tilt times how far: a coarse level drawn over the
            // finer ones round the drone, its color over the view till it was cut again (the smooth Darb torus's slow
            // dive, 13 December 2026: 0.08 to 0.13% of the height in front, at a tilt of 1 to 7 in 100,000). Off
            // that tilt elsewhere, a share of the distance a fifth of the step the levels were pushed apart by then. Moved
            // by the model's point at the point below's exact place (sub_ground::below_at()), so aside as well as
            // up or down: by its own inverse it was held along the normal alone.)
            let placed = placed_in(today, &cut.world, cut.levels);
            let held = match placed {
                Some((o, s)) if bars.model.face == self.over => {
                    let there = [0, 1, 2].map(|a| (foot[a] - o[a]) / s);
                    let at = bars.below_at.unwrap_or_else(|| sub_ground::from_root(&bars.model, there));
                    let on = bars.model.surface_at(at);
                    [0, 1, 2].map(|a| o[a] + s * (bars.model.place[a] + on[a]) - foot[a])
                }
                _ => [0.0; 3],
            };
            let held = if held.iter().all(|x| x.is_finite()) { held } else { [0.0; 3] };
            let at = placed
                .map(|(o, s)| ([0, 1, 2].map(|a| (o[a] + s * bars.foot[a] - held[a] - camera[a]) as f32), s as f32));
            match at.filter(|(at, s)| crate::placeable(&[at[0], at[1], at[2], *s])) {
                Some((at, s)) => {
                    node.set_transform(sized(at, s));
                    node.set_visible(true);
                    self.triangles += bars.triangles;
                }
                None => node.set_visible(false),
            }
        }
        // The rest let go
        for (_, cut) in self.near.extract_if(.., |_, cut| !cut.used) {
            if let Some(node) = cut.node() {
                self.spares.keep_near(node);
            }
        }
        (self.placing, self.meshing, self.meshed) =
            (began.elapsed().as_secs_f64(), self.meshes.spent, self.meshes.at_once);
    }

    /// Each level drawn last (the stats line's with --sub-debug): a supertile level's instances on each face and its
    /// distance from the camera; a cut one's triangles, C if a bar holds its box
    pub fn debug(&self) -> String {
        let supers: Vec<String> = self
            .rows
            .iter()
            .map(|((d, f), row)| {
                format!("{d}/{f}:{}@{:.2e}", row.blocks.values().map(|b| b.len() / INSTANCE).sum::<usize>(), row.far)
            })
            .collect();
        let near: Vec<String> = self
            .near
            .iter()
            .map(|((d, f), cut)| {
                let flag = |on: bool, mark: &'static str| if on { mark } else { "" };
                let (triangles, outlined) =
                    cut.bars.as_ref().map_or((0, false), |bars| (bars.triangles, bars.outlined));
                format!("{d}/{f}:{triangles}{}{}", flag(cut.cover, "C"), flag(outlined, "O"))
            })
            .collect();
        let levels: Vec<String> = self.placed_last.iter().map(|(d, (o, sh))| format!("{d}:o{o:.2}s{sh:.2}")).collect();
        format!(
            " [sight {:.4e} height {:.4e} ratio {:.4} | supers {} | near {} | levels {}]",
            self.sight_last.0,
            self.sight_last.1,
            self.sight_last.0 / self.sight_last.1,
            supers.join(" "),
            near.join(" "),
            levels.join(" ")
        )
    }

    /// Each level drawn: its number, draw order and size (tests/floor_order.gd, as patches.rs's): a supertile level's face as
    /// its row has it (the size 1: its corners placed by the shader), a cut one as its node has it
    pub fn drawn(&self) -> Vec<(i64, f64, f64)> {
        let mut out = Vec::new();
        for ((d, _), row) in &self.rows {
            if row.far.is_finite() && !row.blocks.is_empty() {
                let material = self.materials.range((*d, false)..=(*d, true)).next();
                let order = material.map_or(0, |(_, (ordered, _))| ordered.material.get_render_priority());
                out.push((*d, order as f64, 1.0));
            }
        }
        for ((d, _), cut) in &self.near {
            let node = cut.bars.as_ref().and_then(|bars| bars.node.as_ref());
            if let Some((node, _)) = node.filter(|(node, _)| node.is_visible()) {
                let size = node.get_transform().basis.col_a().x as f64;
                out.push((*d, crate::patches::order_of(node.get_material_override()), size));
            }
        }
        out
    }
}
