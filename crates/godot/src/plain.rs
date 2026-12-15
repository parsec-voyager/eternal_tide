//! The map's own surfaces under every floor level: the whole one about the camera (every face in reach, SURFACE_REACH
//! clip ends each way) and the near one (NEAR_SURFACE of the drone's heights), each built on a thread of its own,
//! uploaded a surface a tick, placed about the camera and pushed behind the levels; what a click or a step of flight
//! meets (its rays). Out of lib.rs's tick (A1 step 0, 15 December 2026): its own state and its own tick, nothing drawn
//! differently.

use crate::map::{self, Map};
use crate::mesh_data::{self, MeshData, Upload};
use crate::{linear_uniform, panic_message, placeable, polygon_normal, rays, user_args};
use eternal_return_engine::below::{World, faces_within};
use eternal_return_engine::chart::{Chart, V3};
use godot::classes::{ArrayMesh, MeshInstance3D, ShaderMaterial};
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
const PLAIN_FLOATS: f64 = 2.0 * f32::EPSILON as f64;
/// A step of flight stops this share of the surface's distance from where it was built about short of it as it's
/// drawn (MapAround's crossing()): twice the share its cells may be off the chart's own surface by (the engine's FLAT)
/// and a half more
pub(crate) const SURFACE_OFF: f64 = 0.005;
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

/// The two surfaces: each one's node, what it was last built for placed in the world now (None: none built yet, or
/// lost), its builder and its build on its way to the renderer; the whole one's rays, how many times each has been
/// swapped for a new build (the stats line: a picture's change in the frame one lands), when each was last asked for,
/// and the whole one's builds so far (how many, their time in all and the longest, s, and of that the smooth chart's
/// supplier giving, which every other build waits for)
#[derive(Default)]
pub(crate) struct PlainSurfaces {
    pub whole: Option<Gd<MeshInstance3D>>,
    pub whole_base: Option<SurfaceShown>,
    whole_builder: Option<SurfaceBuilder>,
    whole_pending: Option<(SurfaceDone, Option<Upload>)>,
    pub rays: Option<RaysShown>,
    pub near: Option<Gd<MeshInstance3D>>,
    pub near_base: Option<SurfaceShown>,
    near_builder: Option<SurfaceBuilder>,
    near_pending: Option<(SurfaceDone, Option<Upload>)>,
    pub swaps: [u64; 2],
    whole_asked: Option<std::time::Instant>,
    near_asked: Option<std::time::Instant>,
    pub builds: (u64, f64, f64, f64),
}

impl PlainSurfaces {
    /// One tick: what each builder finished taken (the whole one's rays at once, its mesh to be uploaded), a surface of
    /// each upload a tick, one fully in drawn in the old one's place, and each asked for again where it's out of date
    pub fn tick(&mut self, a: &Around) {
        // The map's own surface, built about the camera (again once it's left where it was built, or in another world),
        // pushed under every level: built on its own thread, the last one drawn till the next is in
        if let Some(mut done) = self.whole_builder.as_mut().and_then(|b| b.finished()) {
            self.builds.0 += 1;
            self.builds.1 += done.ran;
            self.builds.2 = self.builds.2.max(done.ran);
            self.builds.3 += done.asked.given;
            // Its polygons for rays at once (a click, a step of flight: they don't wait for the renderer)
            let placed = if done.text == a.today {
                Some(([0.0; 3], 1.0))
            } else {
                a.map.place(a.world, a.levels, &done.world, done.levels).ok()
            };
            if let Some((offset, scale)) = placed {
                let base = [0, 1, 2].map(|a| offset[a] + scale * done.base[a]);
                self.rays = Some(RaysShown { rays: done.rays.clone(), base, scale });
            }
            let upload = done.mesh.take().map(Upload::new);
            self.whole_pending = Some((done, upload));
        }
        // The one built last is uploaded a surface a tick (a smooth map's is tens of thousands of triangles: whole, 13
        // to 15 ms of a frame on this Mac), then drawn in the one before's place
        if let Some(upload) = self.whole_pending.as_mut().and_then(|(_, upload)| upload.as_mut())
            && upload.finished().is_none()
        {
            upload.step();
        }
        if self.whole_pending.as_ref().is_some_and(|(_, upload)| upload.as_ref().is_none_or(|u| u.finished().is_some())) {
            let (done, upload) = self.whole_pending.take().expect("a pending surface");
            let placed = if done.text == a.today {
                Some(([0.0; 3], 1.0))
            } else {
                a.map.place(a.world, a.levels, &done.world, done.levels).ok()
            };
            if let (Some((offset, scale)), Some(surface)) = (placed, self.whole.as_mut()) {
                surface.set_mesh(&upload.and_then(|u| u.finished().flatten()).unwrap_or_else(ArrayMesh::new_gd));
                self.swaps[0] += 1;
                let base = [0, 1, 2].map(|a| offset[a] + scale * done.base[a]);
                self.whole_base =
                    Some(SurfaceShown { built: done.text, base, reach: scale * done.reach, scale });
            }
        }
        let clip_end = a.clip_end;
        let stale = self.whole_base.as_ref().is_none_or(|shown| {
            let (base, reach) = (shown.base, shown.reach);
            let moved =
                ((base[0] - a.camera[0]).powi(2) + (base[1] - a.camera[1]).powi(2) + (base[2] - a.camera[2]).powi(2)).sqrt();
            shown.built != a.today
                || moved > clip_end
                || moved.is_nan()
                || 2.0 * clip_end > reach
                || reach > 10.0 * SURFACE_REACH * clip_end
        });
        // (not while the last build is still being uploaded: it would be asked for again; nor sooner than
        // --surface-every=<s> after the last ask, a test's: what the builders' cores cost the rest)
        let every = surface_every();
        let rested = self.whole_asked.is_none_or(|at| at.elapsed().as_secs_f64() >= every);
        if stale && self.whole_pending.is_none() && rested {
            self.whole_asked = Some(std::time::Instant::now());
            let builder = self.whole_builder.get_or_insert_with(SurfaceBuilder::new);
            builder.ask(SurfaceJob {
                map: Arc::clone(a.map),
                world: Arc::clone(a.world),
                text: a.text.clone(),
                levels: a.levels,
                base: a.camera,
                reach: SURFACE_REACH * clip_end,
            });
        }
        // ... and near the drone (NEAR_SURFACE), its mesh a few faces' cells, drawn whole as it comes in
        // (uploaded a surface a tick as the whole one is, then drawn: made whole as it came in, 34,000 triangles were
        // 6 ms of a Mac's frame and several times that of the headset's, and since its builds came quicker (15 December
        // 2026) the Darb sphere's climbs had three times the long frames)
        if self.near_pending.is_none()
            && let Some(mut done) = self.near_builder.as_mut().and_then(|b| b.finished())
        {
            let upload = done.mesh.take().map(Upload::new);
            self.near_pending = Some((done, upload));
        }
        if let Some(upload) = self.near_pending.as_mut().and_then(|(_, upload)| upload.as_mut())
            && upload.finished().is_none()
        {
            upload.step();
        }
        if self.near_pending.as_ref().is_some_and(|(_, upload)| upload.as_ref().is_none_or(|u| u.finished().is_some())) {
            let (done, upload) = self.near_pending.take().expect("a pending near surface");
            let placed = if done.text == a.today {
                Some(([0.0; 3], 1.0))
            } else {
                a.map.place(a.world, a.levels, &done.world, done.levels).ok()
            };
            if let (Some((offset, scale)), Some(near)) = (placed, self.near.as_mut()) {
                near.set_mesh(&upload.and_then(|u| u.finished().flatten()).unwrap_or_else(ArrayMesh::new_gd));
                self.swaps[1] += 1;
                let base = [0, 1, 2].map(|a| offset[a] + scale * done.base[a]);
                self.near_base = Some(SurfaceShown { built: done.text, base, reach: scale * done.reach, scale });
            }
        }
        let near_reach = NEAR_SURFACE * a.height;
        if near_reach < SURFACE_REACH * clip_end {
            let stale = self.near_base.as_ref().is_none_or(|shown| {
                let (base, reach) = (shown.base, shown.reach);
                let moved =
                    ((base[0] - a.camera[0]).powi(2) + (base[1] - a.camera[1]).powi(2) + (base[2] - a.camera[2]).powi(2)).sqrt();
                shown.built != a.today
                    || moved.is_nan()
                    || moved > NEAR_MOVE * reach
                    || reach.is_nan()
                    || reach > 2.0 * near_reach
                    || 2.0 * reach < near_reach
            });
            let rested = self.near_asked.is_none_or(|at| at.elapsed().as_secs_f64() >= surface_every());
            // (not while the last one is still being uploaded, as the whole one)
            if stale && rested && self.near_pending.is_none() {
                self.near_asked = Some(std::time::Instant::now());
                self.near_builder.get_or_insert_with(SurfaceBuilder::new).ask(SurfaceJob {
                    map: Arc::clone(a.map),
                    world: Arc::clone(a.world),
                    text: a.text.clone(),
                    levels: a.levels,
                    base: a.camera,
                    reach: near_reach,
                });
            }
        } else {
            self.near_base = None;
        }
    }

    /// Each placed about the camera (map units) and pushed behind every level (`deepest`: the finest level's share
    /// and the levels' pushes below it), in the giant level's color the drone is in (`tint`), or hidden where its
    /// place is past a float's range
    pub fn place(&mut self, camera: V3, height: f64, deepest: f64, tint: [f32; 4]) {
        // (the last surface built, in a dive faster than its builds a hundred levels up, scaled here past a float's
        // range: not drawn till the next is in, as Godot can't place it)
        let placed = self.whole_base.as_ref().map(|shown| {
            let place = [0, 1, 2].map(|a| (shown.base[a] - camera[a]) as f32);
            (Vector3::new(place[0], place[1], place[2]), shown.scale as f32)
        });
        let placed = placed.filter(|(at, scale)| placeable(&[at.x, at.y, at.z, *scale]));
        if let Some(surface) = self.whole.as_mut() {
            surface.set_visible(placed.is_some());
        }
        let near_placed = self.near_base.as_ref().map(|shown| {
            let place = [0, 1, 2].map(|a| (shown.base[a] - camera[a]) as f32);
            (Vector3::new(place[0], place[1], place[2]), shown.scale as f32)
        });
        let near_placed = near_placed.filter(|(at, scale)| placeable(&[at.x, at.y, at.z, *scale]));
        if let Some(near) = self.near.as_mut() {
            near.set_visible(near_placed.is_some());
        }
        // (each behind every level, and by as much as its floats may be off: see PLAIN_FLOATS; the whole one behind the
        // near one where that's drawn, NEAR_OVER)
        let push_of = |shown: Option<&SurfaceShown>| deepest.max(shown.map_or(0.0, |shown| PLAIN_FLOATS * shown.reach / height));
        let over = if near_placed.is_some() { NEAR_OVER } else { 0.0 };
        let pushes = [push_of(self.whole_base.as_ref()) + over, push_of(self.near_base.as_ref())];
        for ((node, placed), push) in [(self.whole.as_mut(), placed), (self.near.as_mut(), near_placed)].into_iter().zip(pushes) {
            let (Some(node), Some((at, scale))) = (node, placed) else { continue };
            node.set_position(at);
            node.set_scale(Vector3::splat(scale));
            if let Some(material) = node.get_material_override() {
                let mut material = material.cast::<ShaderMaterial>();
                material.set_shader_parameter("push", &push.to_variant());
                material.set_shader_parameter("floor_color", &linear_uniform(tint));
            }
        }
    }
}

/// The map's own surface about base: each face within the cube reach map units each way, as its lattice's cells about
/// the camera (World::face_about(): flat however deep, a bent face too), in map units from base; None if none of it is
/// there
fn surface_about(map: &Map, chart: &Chart, world: &World, base: V3, reach: f64) -> (Option<MeshData>, Vec<Vec<V3>>) {
    let mut mesh = mesh_data::MeshBuilder::chunked(SURFACE_CHUNK);
    let mut all = Vec::new();
    // (only the faces that may reach the cube: below::faces_within())
    let faces = map.asked(|| faces_within(&map.search, world, chart, base, reach)).unwrap_or_else(|_| (0..map.corners.len()).collect());
    for f in faces {
        let Ok((cells, normals)) = map.asked(|| world.face_about_shaded(chart, f, map.mesh.sides(f), base, reach, map.k as u32)) else {
            continue;
        };
        for (p, corner_normals) in cells.iter().zip(&normals) {
            // (lit by the surface's own normals, smooth across the cells and the same however finely the face is cut;
            // each turned to the side its cell faces, as its facet's was)
            let facet = polygon_normal(p);
            let turned: Vec<Vector3> = corner_normals
                .iter()
                .map(|n| {
                    let n = Vector3::new(n[0] as f32, n[1] as f32, n[2] as f32);
                    if !n.is_finite() || n.length_squared() < 0.5 { facet } else if n.dot(facet) < 0.0 { -n } else { n }
                })
                .collect();
            mesh.polygon_shaded(p.iter().map(|q| [q[0] as f32, q[1] as f32, q[2] as f32]), &turned, Color::WHITE);
        }
        all.extend(cells);
    }
    if mesh.triangles() == 0 {
        return (None, all);
    }
    (Some(mesh.finish()), all)
}

/// The nearest point of the surface as it's drawn (its polygons, its base and its units' size in the world now) to
/// p, if it's clearly nearer than far, the point below's distance: by more than twice what the drawn surface may be
/// off the chart's own there (SURFACE_OFF of its distance from where it was built about) and a tenth of far. Auto
/// scale measures to the point below the part of the body the drone is over (the add-on's way); beside another part,
/// a knot's next strand a hair away, it left the drone a hundred times too big for where it was, and when the search
/// came round to the nearer part the drone shrank 128 times in a frame (6 December 2026).
pub(crate) fn nearer_part(rays: &rays::Rays, base: V3, scale: f64, p: V3, far: f64) -> Option<V3> {
    let from = [0, 1, 2].map(|a| (p[a] - base[a]) / scale);
    let (near, at) = rays.nearest(from, 0.9 * far / scale)?;
    let band = SURFACE_OFF * at.iter().map(|x| x * x).sum::<f64>().sqrt();
    (near + 2.0 * band < 0.9 * far / scale).then(|| [0, 1, 2].map(|a| base[a] + scale * at[a]))
}

/// The map's own surface as drawn: the world it was built in (its text), and its base point and reach placed in the
/// world now, and how many times bigger its mesh's units are here (1 in the world it was built in)
pub(crate) struct SurfaceShown {
    pub built: String,
    pub base: V3,
    pub reach: f64,
    pub scale: f64,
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
        std::thread::spawn(move || {
            while let Ok(job) = asked.recv() {
                let chart = job.map.chart();
                let began = std::time::Instant::now();
                map::asked_tally();
                // (a panic caught: no surface this time, the builder going on, or it was never asked again)
                let (mesh, cells) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| surface_about(&job.map, &chart, &job.world, job.base, job.reach)))
                    .unwrap_or_else(|panic| {
                        // (said on stdout: Godot's own print is the frame's thread's)
                        println!("the surface's build panicked: {}", panic_message(&*panic));
                        (None, Vec::new())
                    });
                let SurfaceJob { world, text, levels, base, reach, .. } = job;
                let rays = Arc::new(rays::Rays::new(&cells));
                let (ran, asked) = (began.elapsed().as_secs_f64(), map::asked_tally());
                if finished.send(SurfaceDone { world, text, levels, base, reach, mesh, rays, ran, asked }).is_err() {
                    return;
                }
            }
        });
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
/// The least time between two asks of a plain surface's builder (--surface-every=<s>, a test's; 0 by default)
fn surface_every() -> f64 {
    static EVERY: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *EVERY.get_or_init(|| user_args().iter().find_map(|a| a.strip_prefix("--surface-every=").and_then(|v| v.parse().ok())).unwrap_or(0.0))
}
