//! The map's own surfaces under every floor level: the whole one about the camera (every face in reach, SURFACE_REACH
//! clip ends each way) and the near one (NEAR_SURFACE of the drone's heights), each built on a thread of its own,
//! uploaded a surface a tick, placed about the camera and pushed behind the levels; what a click or a step of flight
//! meets (its rays). Out of lib.rs's tick (A1 step 0, 15 December 2026): its own state and its own tick, nothing drawn
//! differently.

use crate::map::{self, Map};
use crate::mesh_data::{self, MeshData, Upload};
use crate::util::{after_levels, looked_floor, material_code};
use crate::{kept_shader, linear_uniform, panic_message, placeable, polygon_normal, rays, user_args};
use eternal_return_engine::below::{self, World, faces_within};
use eternal_return_engine::chart::{Chart, V3};
use eternal_return_engine::seams;
use godot::classes::{ArrayMesh, MeshInstance3D, Shader, ShaderMaterial};
use godot::prelude::*;
use std::sync::Arc;

/// The map's own surface is built about a base point out to this many clip ends each way (World::face_about()), and
/// built again once the camera is a clip end from it, or the clip end has outgrown it or shrunk to a tenth of it: its
/// floats are never more than a few clip ends, however big the map is or how deep the drone flies
pub(crate) const SURFACE_REACH: f64 = 4.0;
/// ... and near the drone, out to this many of its heights each way, built again at every loop on a thread of its own
/// (a few faces' cells: some milliseconds) and drawn in front of the whole one (NEAR_OVER). The whole surface is
/// every face in reach: near a smooth map's start its whole body, 0.4 to 1 s a build, the smooth Darb torus's 1,980
/// faces (a smooth chart's point is a walk down its tree); in a fast dive it landed some loops late, its cells sized
/// for a drone that much higher, and in a hollow they stood above the drone, the sky showing through the floor till the
/// next came in (the smooth maps' start pop, 13 December 2026: 16 to 48% of the picture in a frame, 2 or 3 s in).
/// Further off than this the old one's cells are as fine as a new one's would be. Not built where it would reach the
/// whole one's (high over a small body, where the whole one is a few faces' cells too)
const NEAR_SURFACE: f64 = 64.0;
/// The near surface is built again once the camera is this share of its reach from where it was built
const NEAR_MOVE: f64 = 0.25;
/// Where the near surface is drawn, the whole one is pushed this share of its distance further back: both are flat to
/// the engine's FLAT of the distance, so the near one is in front where both are
const NEAR_OVER: f64 = 0.005;
/// ... and by as much as its floats may be off, over the drone's height: its corners are floats out to its reach
/// (SURFACE_REACH clip ends), a polygon of it that holds the view has its depth under the drone from corners that
/// far, and the renderer's own sums are floats of that size too, so it's drawn off its place by some two floats'
/// steps there. In the world it was built in that's a hundredth of the drone's height and PLAIN_BEHIND covers it.
/// In a dive faster than its builds (a smooth map's take longer than a level at the user's 16 levels a second) the
/// one drawn is some levels old, its units that many times k bigger: eight levels back it stood several heights
/// off, in front of every level, and the floor was its one color for a frame or a few (the knot and the monkey,
/// 14 levels a second, 11 December 2026: 12 and 34 of some 690 frames; the flat plane's is built in no time).
/// Pushed by that share it's behind them however old it is.
///
/// Each polygon by its own share (floats_pushed(), 22 December 2026): what its corners may be off by is two floats'
/// steps at the farthest of them from the base (and at the base's own distance from the camera), not at the
/// surface's reach, and only a polygon with a corner that far is off by that much (deep in a dive a surface is a
/// lattice of cells a thirteenth of its reach wide: those at its rim, not those under the drone; at a dive's top the
/// body is small in the reach and none is). Pushed by the reach's share, every point of it, the whole surface of a dive at 3 heights a second with the builders 4
/// times slow (8 to 11 loops old there) stood 1 to 7.5 times its distance further back and hid nothing: the bars of
/// the body's far side, past its edge and its folds, showed through it, 5.5% of the picture at the triangles
/// monkey's 10th loop, and were hidden again the frame a new surface came in, 2 to 4% of the picture in a frame
/// (TODO.md, "Pops where builds land late").
const PLAIN_FLOATS: f64 = 2.0 * f32::EPSILON as f64;

/// A push rounded up to the next eighth of a power of 2 (a twelfth more at most): the same over some frames of a
/// dive, where the push itself changes with every frame's height
fn stepped_up(push: f64) -> f64 {
    if push > 0.0 && push.is_finite() { 2f64.powf((8.0 * push.log2()).ceil() / 8.0) } else { push }
}

/// The surfaces' shaders' pushes (floats_pushed()), as place() gives them
const PUSHES: [&str; 5] = ["push", "push_over", "push_floats", "push_base", "push_most"];

/// A polygon's corners' color for the surface's shaders (floats_pushed()): the floor's code, and in its alpha how far
/// its farthest corner is from the surface's base, as a power of 2 (the next one up, 128 more: 2^-127 to 2^127 units)
fn far_coded(polygon: &[V3]) -> Color {
    let far = polygon.iter().map(|p| p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).fold(0.0, f64::max).sqrt();
    let power = if far > 0.0 { far.log2().ceil() } else { -127.0 };
    let byte = (power + 128.0).clamp(1.0, 255.0);
    Color { a: (byte as f32 + 0.5) / 255.0, ..crate::patches::coded(0) }
}

/// A floor shader's code (lib.rs's SHADER or PLAIN_DEPTH) for the map's own surfaces: each corner pushed behind the
/// levels by `push` of its distance at least (place()'s `behind`), or by what its polygon's floats may be off, over
/// the drone's height, if that's more (`push_floats` a unit of the corner's far_coded() distance, `push_base` for
/// the base's own distance from the camera; `push_most` what the surface's reach would be off by, which no polygon
/// of it is past), and `push_over` more (the whole one where the near one is drawn). A polygon's corners all have
/// the same share, so it stays flat in depth.
pub(crate) fn floats_pushed(code: &str) -> String {
    let (uniform, pushed) = ("uniform float push = 0.0;\n", "    POSITION.z /= 1.0 + push;\n");
    assert!(code.contains(uniform) && code.contains(pushed), "a floor shader with its push");
    code.replacen(
        uniform,
        "uniform float push = 0.0;\nuniform float push_over = 0.0;\nuniform float push_floats = 0.0;\n\
         uniform float push_base = 0.0;\nuniform float push_most = 0.0;\n",
        1,
    )
    .replacen(
        pushed,
        "    float far = exp2(floor(COLOR.a * 255.0 + 0.5) - 128.0);\n    \
         POSITION.z /= 1.0 + push_over + max(push, min(push_most, push_base + push_floats * far));\n",
        1,
    )
}

/// floats_pushed()'s code for a view that begins past the ground under the drone (the lens clip pushed out): what's
/// nearer than the view begins thrown away, by each pixel's depth before its push. The renderer cuts by the depth
/// pushed, so 1 + push times nearer: the surface went on under the ground's near edge, where the levels are cut, a dark
/// strip as tall as its push is big (an old one's in a dive is 2: from a third of the way), and dropped back the frame
/// a new one came in.
///
/// Only where some of the ground is that near (place()): a shader that throws pixels away tests no depth before it
/// runs, which the headset's GPU pays for on every pixel (frames/solids.rs's 2.3 ms).
fn near_cut(code: &str) -> String {
    let (vertex, pushed, fragment) = ("void vertex() {\n", "    POSITION.z /= ", "void fragment() {\n");
    assert!([vertex, pushed, fragment].iter().all(|part| code.contains(part)), "a pushed floor shader");
    code.replacen(vertex, &format!("varying flat float pushed;\n{vertex}"), 1)
        .replacen(pushed, "    pushed = ", 1)
        .replacen("\n}\nvoid fragment", "\n    POSITION.z /= pushed;\n}\nvoid fragment", 1)
        .replacen(fragment, &format!("{fragment}    if (FRAGCOORD.z * pushed > 1.0) {{ discard; }}\n"), 1)
}

/// The shaders a surface is drawn with, first for its depth and then after the levels (lib.rs's surface_node()), each
/// polygon pushed by what its own floats may be off (floats_pushed()); with `cut`, near_cut()'s
pub(crate) fn shaders(cut: bool) -> [Gd<Shader>; 2] {
    let pushed = |code: &str| if cut { near_cut(&floats_pushed(code)) } else { floats_pushed(code) };
    [
        kept_shader(&pushed(crate::PLAIN_DEPTH)),
        kept_shader(&after_levels(&material_code(&looked_floor(&pushed(crate::SHADER))))),
    ]
}

/// A step of flight stops this share of the surface's distance from where it was built about short of it as it's
/// drawn (MapAround's crossing()): twice the share its cells may be off the chart's own surface by (the engine's FLAT)
/// and a half more
pub(crate) const SURFACE_OFF: f64 = 0.005;
/// A surface isn't asked for again sooner than this after the last ask (s): some three frames, two halvings of a dive at
/// 32 heights a second and under one at the speeds flown for the view. A build is done within a frame since its cells
/// are told in floats (World::face_about(), 26 December 2026), and asked for at every level each was a new mesh to
/// upload and swap in: 120 a second for the two surfaces of the Penrose plane, 0.13 ms of the frame's thread each here.
/// (Worked out exactly, a build deep down that plane took 17 ms here, and the headset takes some 4 times as long: what it
/// draws is no older than before.)
const SURFACE_REST: f64 = 0.04;
/// The map's own surface is uploaded this many corners a tick (some 0.3 ms of one on this Mac)
const SURFACE_CHUNK: usize = 8192;

/// The world as one tick of the map has it, for the surfaces' own: the map, the world and its text, where the camera
/// is (map units), the lens's clip end and the drone's height
pub(crate) struct Around<'a> {
    pub map: &'a Arc<Map>,
    pub world: &'a Arc<World>,
    pub text: &'a String,
    pub today: &'a str,
    pub levels: i64,
    pub camera: V3,
    pub clip_end: f64,
    pub height: f64,
}

/// The two surfaces (the whole one and the near one), the whole one's rays, and the whole one's builds so far (how
/// many, their time in all and the longest, s, and of that the smooth chart's supplier giving, which every other build
/// waits for)
#[derive(Default)]
pub(crate) struct PlainSurfaces {
    pub whole: PlainSurface,
    pub near: PlainSurface,
    pub rays: Option<RaysShown>,
    pub builds: (u64, f64, f64, f64),
}

/// One of the map's own surfaces: its node, what it was last built for placed in the world now (None: none built yet,
/// or lost), its builder and its build on its way to the renderer, when it was last asked for, how many times it
/// has been swapped for a new build (the stats line: a picture's change in the frame one lands), and what its materials
/// were last given, whether they cut what's nearer than the view begins (near_cut()), their push and their color, with
/// the node whose they are (another node's are given them again)
#[derive(Default)]
pub(crate) struct PlainSurface {
    pub node: Option<Gd<MeshInstance3D>>,
    pub shown: Option<SurfaceShown>,
    builder: Option<SurfaceBuilder>,
    pending: Option<(SurfaceDone, Option<Upload>)>,
    asked: Option<std::time::Instant>,
    /// Out of date where the drone is now, as the last tick found it (tick()'s `stale`)
    stale: bool,
    pub swaps: u64,
    given: Option<(InstanceId, bool, [f64; 5], [f32; 4])>,
}

impl PlainSurfaces {
    /// One tick: what each builder finished taken (the whole one's rays at once, its mesh to be uploaded), a surface of
    /// each upload a tick, one fully in drawn in the old one's place, and each asked for again where it's out of date
    pub fn tick(&mut self, a: &Around) {
        // The map's own surface, built about the camera (again once it's left where it was built, or in another world),
        // pushed under every level: built on its own thread, the last one drawn till the next is in
        if let Some(done) = self.whole.take() {
            self.builds.0 += 1;
            self.builds.1 += done.ran;
            self.builds.2 = self.builds.2.max(done.ran);
            self.builds.3 += done.asked.given;
            // Its polygons for rays at once (a click, a step of flight: they don't wait for the renderer)
            if let Some((offset, scale)) = placed_now(a, done) {
                let base = [0, 1, 2].map(|a| offset[a] + scale * done.base[a]);
                self.rays = Some(RaysShown { rays: done.rays.clone(), base, scale });
            }
        }
        self.whole.upload(a);
        let clip_end = a.clip_end;
        let stale = self.whole.shown.as_ref().is_none_or(|shown| {
            let moved = shown.away(a.camera);
            shown.built != a.today
                || moved > clip_end
                || moved.is_nan()
                || 2.0 * clip_end > shown.reach
                || shown.reach > 10.0 * SURFACE_REACH * clip_end
        });
        self.whole.ask(a, stale, SURFACE_REACH * clip_end);
        // ... and near the drone (NEAR_SURFACE), its mesh a few faces' cells, drawn whole as it comes in
        // (uploaded a surface a tick as the whole one is, then drawn: made whole as it came in, 34,000 triangles were
        // 6 ms of a Mac's frame and several times that of the headset's, and since its builds came quicker (15 December
        // 2026) the Darb sphere's climbs had three times the long frames)
        self.near.take();
        self.near.upload(a);
        let near_reach = NEAR_SURFACE * a.height;
        if near_reach < SURFACE_REACH * clip_end {
            let stale = self.near.shown.as_ref().is_none_or(|shown| {
                let moved = shown.away(a.camera);
                shown.built != a.today
                    || moved.is_nan()
                    || moved > NEAR_MOVE * shown.reach
                    || shown.reach.is_nan()
                    || shown.reach > 2.0 * near_reach
                    || 2.0 * shown.reach < near_reach
            });
            self.near.ask(a, stale, near_reach);
        } else {
            self.near.shown = None;
            self.near.stale = false;
        }
    }

    /// Whether neither has a build under way, or one done and still to be drawn
    pub fn settled(&self) -> bool {
        [&self.whole, &self.near]
            .iter()
            .all(|surface| surface.pending.is_none() && surface.builder.as_ref().is_none_or(|builder| !builder.busy))
    }

    /// Whether both are built for where the drone is now
    pub fn up_to_date(&self) -> bool {
        !self.whole.stale && !self.near.stale
    }

    /// Each placed about the camera (map units) and pushed behind the levels (`behind`: that share of its
    /// distance at least), in the giant level's color the drone is in (`tint`), or hidden where its
    /// place is past a float's range. The view begins at `clip_start` (map units), the drone's `height` over the
    /// surface or nearer, or further with the lens clip pushed out.
    pub fn place(&mut self, camera: V3, height: f64, clip_start: f64, behind: f64, tint: [f32; 4]) {
        let cut = clip_start > height;
        // (each behind every level, and by as much as its floats may be off: see PLAIN_FLOATS; the whole one behind the
        // near one where that's drawn, NEAR_OVER)
        let (whole_at, near_at) = (self.whole.placed(camera), self.near.placed(camera));
        let over = if near_at.is_some() { NEAR_OVER } else { 0.0 };
        for (surface, placed, over) in [(&mut self.whole, whole_at, over), (&mut self.near, near_at, 0.0)] {
            let Some(node) = surface.node.as_mut() else { continue };
            node.set_visible(placed.is_some());
            let Some((at, scale)) = placed else { continue };
            node.set_position(at);
            node.set_scale(Vector3::splat(scale));
            // (what a corner a unit from the base, the base itself and a corner at the reach may be off by, over the
            // drone's height: stepped_up(), or every frame of a dive gave both materials all of them again)
            let floats = [scale as f64, at.length() as f64, surface.shown.as_ref().map_or(0.0, |shown| shown.reach)]
                .map(|far| stepped_up(PLAIN_FLOATS * far / height));
            let pushes = [behind, over, floats[0], floats[1], floats[2]];
            let give = Some((node.instance_id(), cut, pushes, tint));
            if surface.given == give {
                continue;
            }
            // (a node's materials are made uncut: surface_node())
            let was_cut = surface.given.is_some_and(|(whose, was, ..)| whose == node.instance_id() && was);
            surface.given = give;
            if let Some(material) = node.get_material_override() {
                let material = material.cast::<ShaderMaterial>();
                // (its second drawing's too, after the levels: lib.rs's surface_node())
                let after = material.get_next_pass().and_then(|next| next.try_cast::<ShaderMaterial>().ok());
                let recut = (cut != was_cut).then(|| shaders(cut));
                for (pass, mut material) in std::iter::once(material).chain(after).enumerate() {
                    if let Some(shaders) = recut.as_ref() {
                        material.set_shader(&shaders[pass]);
                    }
                    for (name, push) in PUSHES.into_iter().zip(pushes) {
                        material.set_shader_parameter(name, &push.to_variant());
                    }
                    material.set_shader_parameter("floor_color", &linear_uniform(tint));
                }
            }
        }
    }
}

impl PlainSurface {
    /// The build its builder finished since the last tick, if one has, its mesh to be uploaded (none finishes while one
    /// is on its way: none is asked for then)
    fn take(&mut self) -> Option<&SurfaceDone> {
        if self.pending.is_some() {
            return None;
        }
        let mut done = self.builder.as_mut()?.finished()?;
        let upload = done.mesh.take().map(Upload::new);
        self.pending = Some((done, upload));
        self.pending.as_ref().map(|(done, _)| done)
    }

    /// The build on its way uploaded a surface a tick (a smooth map's is tens of thousands of triangles: whole, 13 to 15
    /// ms of a frame on this Mac), then drawn in the one before's place, placed in the world now
    fn upload(&mut self, a: &Around) {
        if let Some(upload) = self.pending.as_mut().and_then(|(_, upload)| upload.as_mut())
            && upload.finished().is_none()
        {
            upload.step();
        }
        if !self.pending.as_ref().is_some_and(|(_, upload)| upload.as_ref().is_none_or(|u| u.finished().is_some())) {
            return;
        }
        let (done, upload) = self.pending.take().expect("a pending surface");
        if let (Some((offset, scale)), Some(node)) = (placed_now(a, &done), self.node.as_mut()) {
            node.set_mesh(&upload.and_then(|u| u.finished().flatten()).unwrap_or_else(ArrayMesh::new_gd));
            self.swaps += 1;
            let base = [0, 1, 2].map(|a| offset[a] + scale * done.base[a]);
            self.shown = Some(SurfaceShown { built: done.text, base, reach: scale * done.reach, scale });
        }
    }

    /// Asked for again about the camera out to `reach` (map units) if it's `stale`: not while the last build is still
    /// being uploaded (it would be asked for again), nor sooner than surface_every() after the last ask
    fn ask(&mut self, a: &Around, stale: bool, reach: f64) {
        self.stale = stale;
        let rested = self.asked.is_none_or(|at| at.elapsed().as_secs_f64() >= surface_every());
        if !(stale && rested && self.pending.is_none()) {
            return;
        }
        self.asked = Some(std::time::Instant::now());
        self.builder.get_or_insert_with(SurfaceBuilder::new).ask(SurfaceJob {
            map: Arc::clone(a.map),
            world: Arc::clone(a.world),
            text: a.text.clone(),
            levels: a.levels,
            base: a.camera,
            reach,
        });
    }

    /// Where it's drawn about the camera (map units): its place and scale, None with none built or past a float's range
    /// (the last one built, in a dive faster than its builds a hundred levels up, scaled past one: not drawn till the
    /// next is in, as Godot can't place it)
    fn placed(&self, camera: V3) -> Option<(Vector3, f32)> {
        let shown = self.shown.as_ref()?;
        let place = [0, 1, 2].map(|a| (shown.base[a] - camera[a]) as f32);
        let scale = shown.scale as f32;
        placeable(&[place[0], place[1], place[2], scale]).then(|| (Vector3::new(place[0], place[1], place[2]), scale))
    }
}

/// A build's world placed in the world now: (offset, scale) of its units, None where it can't be
fn placed_now(a: &Around, done: &SurfaceDone) -> Option<(V3, f64)> {
    if done.text == a.today {
        Some(([0.0; 3], 1.0))
    } else {
        a.map.place(a.world, a.levels, &done.world, done.levels).ok()
    }
}

/// Where a builder last built a surface, and the cells of each face its walk reached there: what its next build
/// starts from when that build's cube holds its own (a dive: each build's cube is smaller, about a point nearer the
/// surface), in place of each face's walk from its top (World::face_about_from()). (The map by a weak hold: a builder
/// with no build to do doesn't keep a map that was let go.)
struct Reached {
    map: std::sync::Weak<Map>,
    world: Arc<World>,
    levels: i64,
    base: V3,
    reach: f64,
    faces: Vec<(usize, below::Reached)>,
}

impl Reached {
    /// Whether a build can start from it: of the same map, its cube (placed in the build's world) holding the build's
    fn holds(&self, map: &Arc<Map>, world: &Arc<World>, levels: i64, base: V3, reach: f64) -> bool {
        if !std::ptr::eq(self.map.as_ptr(), Arc::as_ptr(map)) {
            return false;
        }
        let Ok((offset, scale)) = map.place(world, levels, &self.world, self.levels) else {
            return false;
        };
        held(offset, scale, self.base, self.reach, base, reach)
    }
}

/// Whether the cube reach each way about base lies inside the cube `was_reach` about `was`, another world's, placed in
/// this one by offset and scale (not where its place is past a float's range)
fn held(offset: V3, scale: f64, was: V3, was_reach: f64, base: V3, reach: f64) -> bool {
    (0..3).all(|a| {
        let off = (base[a] - offset[a] - scale * was[a]).abs();
        off.is_finite() && scale.is_finite() && off + reach <= scale * was_reach
    })
}

/// The map's own surface about base: each face within the cube reach map units each way, as its lattice's cells about
/// the camera (World::face_about(): flat however deep, a bent face too), in map units from base; None if none of it is
/// there. Started from the cells the builder's last build reached where that one's cube holds this one's (last, left
/// as this build's for the next)
fn surface_about(
    map: &Arc<Map>,
    chart: &Chart,
    world: &Arc<World>,
    levels: i64,
    base: V3,
    reach: f64,
    last: &mut Option<Reached>,
) -> (Option<MeshData>, Vec<Vec<V3>>) {
    let (mut all, mut all_normals, mut open) = (Vec::new(), Vec::new(), Vec::<Vec<bool>>::new());
    let from = last.take().filter(|last| last.holds(map, world, levels, base, reach));
    // Only the faces that may reach the cube: the ones that reached the last build's, or below::faces_within()
    let faces: Vec<usize> = match &from {
        Some(from) => from.faces.iter().map(|(f, _)| *f).collect(),
        None => map
            .asked(|| faces_within(&map.search, world, chart, base, reach))
            .unwrap_or_else(|_| (0..map.corners.len()).collect()),
    };
    // (kept for the next build unless a face's walk fails or isn't one to start from)
    let mut reached = Some(Vec::new());
    for (at, f) in faces.into_iter().enumerate() {
        let start = from.as_ref().map(|from| &from.faces[at].1);
        let Ok(found) =
            map.asked(|| world.face_about_from(chart, f, map.mesh.sides(f), base, reach, map.k as u32, start))
        else {
            reached = None;
            continue;
        };
        match (found.reached, &mut reached) {
            (Some(cells), Some(all)) if !cells.is_empty() => all.push((f, cells)),
            (Some(_), _) => {}
            (None, _) => reached = None,
        }
        let on_open = |side: &Option<usize>| side.is_some_and(|side| map.mesh.across(f, side).is_none());
        open.extend(found.sides.iter().map(|sides| sides.iter().map(on_open).collect()));
        all.extend(found.cells);
        all_normals.extend(found.normals);
    }
    *last = reached.map(|faces| Reached { map: Arc::downgrade(map), world: world.clone(), levels, base, reach, faces });
    // (drawn with no seams between the cells; the rays go by the cells themselves)
    let mut drawn = all.clone();
    seams::closed(&mut drawn, &mut all_normals, &open);
    let mut mesh = mesh_data::MeshBuilder::chunked(SURFACE_CHUNK);
    for (p, corner_normals) in drawn.iter().zip(&all_normals) {
        // (lit by the surface's own normals, smooth across the cells and the same however finely the face is cut;
        // each turned to the side its cell faces, as its facet's was)
        let facet = polygon_normal(p);
        let turned: Vec<Vector3> = corner_normals
            .iter()
            .map(|n| {
                let n = Vector3::new(n[0] as f32, n[1] as f32, n[2] as f32);
                if !n.is_finite() || n.length_squared() < 0.5 {
                    facet
                } else if n.dot(facet) < 0.0 {
                    -n
                } else {
                    n
                }
            })
            .collect();
        mesh.polygon_shaded(p.iter().map(|q| [q[0] as f32, q[1] as f32, q[2] as f32]), &turned, far_coded(p));
    }
    if mesh.triangles() == 0 {
        return (None, all);
    }
    (Some(mesh.finish()), all)
}

/// The map's own surface as drawn: the world it was built in (its text), and its base point and reach placed in the
/// world now, and how many times bigger its mesh's units are here (1 in the world it was built in)
pub(crate) struct SurfaceShown {
    pub built: String,
    pub base: V3,
    pub reach: f64,
    pub scale: f64,
}

impl SurfaceShown {
    /// How far a point (the camera) is from its base (map units)
    fn away(&self, at: V3) -> f64 {
        ((self.base[0] - at[0]).powi(2) + (self.base[1] - at[1]).powi(2) + (self.base[2] - at[2]).powi(2)).sqrt()
    }
}

/// The map's own surface for rays (the last one built, drawn yet or not): its polygons as built (its own units, from
/// its base), and where its base is and how many times bigger its units are in the world now. What a click selects
/// (meets()) and what a step of flight would pass through (MapAround's crossing()).
pub(crate) struct RaysShown {
    pub rays: Arc<rays::Rays>,
    pub base: V3,
    pub scale: f64,
}

/// A surface build asked for: the map, the world (its text and levels), the base point and the reach (map units)
struct SurfaceJob {
    map: Arc<Map>,
    world: Arc<World>,
    text: String,
    levels: i64,
    base: V3,
    reach: f64,
}

/// A surface built: what it was asked for, and its mesh's surface (None: none of it is there)
struct SurfaceDone {
    world: Arc<World>,
    text: String,
    levels: i64,
    base: V3,
    reach: f64,
    mesh: Option<MeshData>,
    rays: Arc<rays::Rays>,
    /// How long the build ran (s), and of that how long it waited for the smooth chart's supplier and was given by it
    ran: f64,
    asked: map::AskedTally,
}

/// The map's own surface built on a thread of its own, one build at a time: on a smooth map its faces' cells about the
/// camera follow its curve (World::face_about(), every face's: tens of thousands of them), 70 to 420 ms a build on this
/// Mac in a dive
/// and asked again at every loop; built on the frame's thread, they were a dive's worst frames by far
struct SurfaceBuilder {
    jobs: std::sync::mpsc::Sender<SurfaceJob>,
    done: std::sync::mpsc::Receiver<SurfaceDone>,
    busy: bool,
}

impl SurfaceBuilder {
    fn new() -> SurfaceBuilder {
        let (jobs, asked) = std::sync::mpsc::channel::<SurfaceJob>();
        let (finished, done) = std::sync::mpsc::channel();
        let building = std::thread::spawn(move || {
            // (what the last build reached: a panicked build leaves none)
            let mut last = None;
            while let Ok(job) = asked.recv() {
                let chart = job.map.chart();
                let began = std::time::Instant::now();
                map::asked_tally();
                // (a panic caught: no surface this time, the builder going on, or it was never asked again)
                let (mesh, cells) = crate::workers::slowed(|| {
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        surface_about(&job.map, &chart, &job.world, job.levels, job.base, job.reach, &mut last)
                    }))
                })
                .unwrap_or_else(|panic| {
                    // (said on stdout: Godot's own print is the frame's thread's)
                    println!("the surface's build panicked: {}", panic_message(&*panic));
                    (None, Vec::new())
                });
                job.map.surface_built_in(&job.world);
                let SurfaceJob { world, text, levels, base, reach, .. } = job;
                let rays = Arc::new(rays::Rays::new(&cells));
                let (ran, asked) = (began.elapsed().as_secs_f64(), map::asked_tally());
                if finished.send(SurfaceDone { world, text, levels, base, reach, mesh, rays, ran, asked }).is_err() {
                    return;
                }
            }
        });
        // (it ends as jobs goes, after the build it's at)
        crate::threads::let_go(building);
        SurfaceBuilder { jobs, done, busy: false }
    }

    /// A build asked for, unless one is under way (the next tick asks again if it's still wanted)
    fn ask(&mut self, job: SurfaceJob) {
        if !self.busy {
            self.busy = self.jobs.send(job).is_ok();
        }
    }

    /// The build finished since the last look, if one has
    fn finished(&mut self) -> Option<SurfaceDone> {
        let done = self.done.try_recv().ok()?;
        self.busy = false;
        Some(done)
    }
}

/// The least time between two asks of a plain surface's builder: SURFACE_REST, or --surface-every=<s> (a test's: what the
/// builders' cores and the swaps cost the rest)
fn surface_every() -> f64 {
    static EVERY: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *EVERY.get_or_init(|| {
        let given = user_args().iter().find_map(|a| a.strip_prefix("--surface-every=").and_then(|v| v.parse().ok()));
        given.unwrap_or(SURFACE_REST)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_starts_from_the_last_only_inside_its_cube() {
        // The last build 2 units each way about (10, 0, 0) of a world whose units are 4 of this one's, its origin at
        // (100, 0, 0) here: the cube 8 each way about (140, 0, 0)
        let last = |base, reach| held([100.0, 0.0, 0.0], 4.0, [10.0, 0.0, 0.0], 2.0, base, reach);
        assert!(last([140.0, 0.0, 0.0], 8.0), "the same cube");
        assert!(last([143.0, -2.0, 1.0], 5.0), "a smaller one inside");
        assert!(!last([144.0, 0.0, 0.0], 5.0), "one past a side");
        assert!(!last([140.0, 0.0, 0.0], 9.0), "a bigger one (a climb)");
        // ... and never where the last one's place is past a float's range
        assert!(!held([0.0; 3], f64::INFINITY, [1.0, 0.0, 0.0], 2.0, [0.0; 3], 1.0));
        assert!(!held([f64::NAN; 3], 2.0, [1.0, 0.0, 0.0], 2.0, [0.0; 3], 1.0));
    }

    /// A polygon's corners hold how far its farthest one is from the base, as the shaders read it back from the
    /// color's byte: no less than it is and under twice it, the floor's code beside it as it was
    #[test]
    fn a_polygons_color_holds_its_farthest_corners_distance_rounded_up() {
        for far in [3.0e-30, 0.7, 1.0, 1.5, 247.1, 4096.0, 4.4e5, 9.9e29] {
            let polygon = [[0.1 * far, 0.0, 0.0], [0.0, -0.6 * far, 0.8 * far], [0.2 * far, 0.2 * far, 0.0]];
            let color = far_coded(&polygon);
            let byte = (color.a as f64 * 255.0) as u8;
            let read = 2f64.powi(((byte as f32 / 255.0 * 255.0 + 0.5).floor() - 128.0) as i32);
            assert!(read >= far * (1.0 - 1e-12) && read < 2.0 * far * (1.0 + 1e-12), "{far}: read back as {read}");
            assert_eq!((color.r, color.g, color.b), {
                let coded = crate::patches::coded(0);
                (coded.r, coded.g, coded.b)
            });
        }
        // (nothing to a polygon at the base itself, and none read as 0 or past a float)
        assert_eq!((far_coded(&[[0.0; 3]; 3]).a as f64 * 255.0) as u8, 1);
        assert_eq!((far_coded(&[[1e300, 0.0, 0.0]]).a as f64 * 255.0) as u8, 255);
    }

    /// A push given to the materials is the push or up to a twelfth more, the same for pushes within a step
    #[test]
    fn a_push_is_stepped_up_by_a_twelfth_at_most() {
        for push in [1.3e-9, 0.004, 0.02, 0.9999, 1.0, 5.48, 7.5e3] {
            let stepped = stepped_up(push);
            assert!(stepped >= push && stepped < 1.0906 * push, "{push}: stepped up to {stepped}");
            assert_eq!(stepped_up(1.04 * stepped), stepped_up(1.08 * stepped), "{push}: a step is a twelfth");
        }
        assert_eq!((stepped_up(0.0), stepped_up(f64::INFINITY)), (0.0, f64::INFINITY));
    }

    /// The surface's two drawings are pushed by the same line (their depths the same to the bit: lib.rs's
    /// surface_node()), and with nothing given but `push` it's the push a level's shader has
    #[test]
    fn the_surfaces_two_shaders_are_pushed_alike() {
        let placing = |code: &str| {
            let from = code.find("void vertex()").expect("a vertex()");
            code[from..code[from..].find("\n}").map_or(code.len(), |to| from + to)].to_string()
        };
        let (seen, depth) = (floats_pushed(crate::SHADER), floats_pushed(crate::PLAIN_DEPTH));
        assert_eq!(placing(&seen), placing(&depth));
        assert!(placing(&seen).contains("max(push, min(push_most, push_base + push_floats * far))"));
        for name in PUSHES {
            assert!(seen.contains(&format!("uniform float {name} = 0.0;")), "{name}");
            assert!(depth.contains(&format!("uniform float {name} = 0.0;")), "{name}");
        }
        // ... and so they are for a view that begins past the ground, by as much as before, with what's nearer than the
        // view thrown away in both; otherwise neither throws any pixel away (what that costs: near_cut())
        let (seen_cut, depth_cut) = (near_cut(&seen), near_cut(&depth));
        assert_eq!(placing(&seen_cut), placing(&depth_cut));
        assert!(placing(&seen_cut).ends_with("push_base + push_floats * far));\n    POSITION.z /= pushed;"));
        for (cut, whole) in [(&seen_cut, &seen), (&depth_cut, &depth)] {
            assert!(cut.contains("void fragment() {\n    if (FRAGCOORD.z * pushed > 1.0) { discard; }\n"));
            assert!(cut.contains("varying flat float pushed;") && !whole.contains("discard"));
        }
    }
}
