//! The frames' giant levels (out of frames.rs: the code review's split of 16 December 2026, moved as they were):
//! levels too big to build whole, drawn as windows round the camera: the window jobs and their worker thread, the
//! builds kept, and Giants (each tick: which are due, the windows asked, the faces written and placed).

use super::*;
use std::sync::Weak;

/// A giant levels' window build asked of their thread: what the frames stand on, the world it's for (its levels and
/// text), the camera (map units) then, the drone's height, the view's window and each level's (level, window, its
/// cells' size: map units)
pub(super) struct GiantJob {
    pub(super) on: GiantOn,
    pub(super) levels: i64,
    pub(super) text: String,
    pub(super) camera: V3,
    pub(super) h: f64,
    pub(super) view: f64,
    pub(super) windows: Vec<(i64, f64, f64)>,
}

/// What a window build's levels stand on: a surface map (its map, the world it's for, a substitution map's kept levels
/// and the point below then), or a sphere of either layout (its frames and the map units a unit)
pub(super) enum GiantOn {
    Surface { map: Arc<Map>, world: Arc<World>, kept: Arc<Levels>, below: Below },
    Sphere { frames: Arc<FramesMap>, rho: f64 },
}

/// A window build finished: what it was asked for (a surface map's world, its levels and text), and its levels (or
/// why it failed), each level's faces laid out as its mesh's surface (on the thread: a giant level is tens of
/// thousands of faces, and laid out on the frame's thread it was a dive's worst frame), and how long it ran (s)
pub(super) struct GiantDone {
    pub(super) world: Option<Arc<World>>,
    pub(super) levels: i64,
    pub(super) text: String,
    pub(super) camera: V3,
    pub(super) view: f64,
    pub(super) built: Result<(Vec<mesh_giants::Level>, BTreeMap<i64, MeshData>), String>,
    pub(super) ran: f64,
}

/// A window build taken in: the world it was built in (a surface map's, its levels and its text), the camera it was for
/// (map units then: every face is from it) and the view's window then; numbered, for what its levels' nodes are placed
/// for. What it made of each level is the level's own (GiantLevel)
pub(super) struct GiantBuild {
    pub(super) world: Option<Arc<World>>,
    pub(super) levels: i64,
    pub(super) text: String,
    pub(super) center: V3,
    pub(super) view: f64,
    pub(super) number: u64,
}

/// A giant level as it stands: the build that last made it, and what that build made of it. A build's levels are
/// each their own, let go as a later build makes them again: kept by the build, the faces of every level it made
/// stayed for as long as one of them was its last, and deep down each coarse level far over the drone held a build
/// of the finer ones it was made with (the Penrose plane 2,348 loops down, 22 December 2026: 708 builds for 1,679
/// levels, 37 million numbers of faces, 0.3% of them a level's that still stood by its build, some 300 MB)
pub(super) struct GiantLevel {
    pub(super) build: Arc<GiantBuild>,
    pub(super) made: mesh_giants::Level,
}

/// Where a build is in today's map, kept while the build stands: today's text it was worked out for, the offset and the
/// scale
pub(super) struct GiantPlace {
    build: Weak<GiantBuild>,
    text: String,
    offset: V3,
    scale: f64,
}

/// The giant levels as drawn: their builds' thread (asked one build at a time), each level's build, a node for each
/// level with faces (under their container, made free when a level has none), where each build is in today's map, and
/// the builds' numbers
pub(super) struct Giants {
    pub(super) host: &'static str,
    pub(super) jobs: mpsc::Sender<GiantJob>,
    pub(super) done: mpsc::Receiver<GiantDone>,
    pub(super) pending: bool,
    pub(super) failures: u32,
    pub(super) exact: BTreeMap<i64, GiantLevel>,
    pub(super) nodes: BTreeMap<i64, Gd<MeshInstance3D>>,
    pub(super) free: Vec<Gd<MeshInstance3D>>,
    pub(super) container: Gd<Node3D>,
    pub(super) material: Gd<ShaderMaterial>,
    pub(super) places: BTreeMap<u64, GiantPlace>,
    pub(super) numbers: u64,
    pub(super) built: u64,
    pub(super) most_ms: f64,
    /// Giant levels hidden for a tick because their place isn't a number in Godot's floats (Frames::unplaced's)
    pub(super) unplaced: u64,
    /// The levels taken in and not yet written: their meshes' surfaces, laid out on the thread
    pub(super) landed: BTreeMap<i64, MeshData>,
    /// The giant levels known to be built, every one with frames (tick()): only those past its ends are looked for
    pub(super) known: std::ops::Range<i64>,
    /// The coarse giant level the next tick's share of them is looked at from (due())
    pub(super) sweep: i64,
    /// The last tick's writes of their meshes (ms)
    pub write_ms: f64,
}

/// The giant levels' builds stop being asked for once this many in a row have failed
pub(super) const GIANT_FAILURES: u32 = 3;

/// A substitution map's window build (sub_giants::build()): the kept levels cut round the foot first (the add-on's
/// tick does that before it queues the job: here it's off the frame's thread too), then each level's pieces in its
/// window worked out for the camera, as a cells map's levels come out
pub(super) fn rule_giants(
    job: &GiantJob,
    map: &Arc<Map>,
    world: &Arc<World>,
    kept: &Arc<Levels>,
    below: &Below,
) -> Result<Vec<mesh_giants::Level>, String> {
    let frames = map.frames.as_ref().ok_or("a map with no frames")?;
    let floor = map.rule_floor.as_ref().ok_or("not a substitution map")?;
    let lattice = floor.lattice.as_ref().ok_or("a substitution map's frames with no lattice")?;
    let chart = map.chart();
    let of = map.levels_map(&chart).ok_or("not a substitution map")?;
    let here = levels::Here { text: &job.text, world, levels: job.levels };
    let ask = sub_giants::Ask { windows: &job.windows, camera: job.camera, h: job.h, view: job.view };
    let giants = map
        .asked(|| sub_giants::build(&of, lattice, kept, &here, below, &frames.giant, &ask))
        .map_err(|e| format!("{e:?}"))?;
    Ok(giants.into_iter().map(|giant| giant.level).collect())
}

/// A sphere's window build (its layout's giants build(), in the thread's own world of the job's text with its placer):
/// a level whose window would be more than GIANT_CELLS_MOST of its cells, by the measure add_levels() takes (the finest
/// level's cells, twice as big each level up: both layouts'), is taken in with no faces
pub(super) fn sphere_giants(
    job: &GiantJob,
    frames: &FramesMap,
    rho: f64,
    worlds: &mut SphereWorlds,
) -> Result<Vec<mesh_giants::Level>, String> {
    let (world, placer) = worlds.get(&job.text, rho, job.h)?;
    let Some(&(finest, _, finest_size)) = job.windows.last() else { return Ok(Vec::new()) };
    let (mut asked, mut empty) = (Vec::new(), Vec::new());
    for &(level, window, size) in &job.windows {
        let cells = window / (finest_size * 2f64.powi((finest - level).clamp(0, 1100) as i32));
        if cells > GIANT_CELLS_MOST {
            empty.push(mesh_giants::Level { level, reach: window, faces: None, size });
        } else {
            asked.push((level, window, size));
        }
    }
    let mut levels = world.giants(placer, &frames.giant, job.camera, job.h, job.view, &asked)?;
    levels.extend(empty);
    Ok(levels)
}

/// The giant levels' thread: each window build asked for (mesh_giants::build(), a substitution map's rule_giants(), a
/// sphere's sphere_giants()), the levels kept whole given their whole lattices (made once here), a sphere's world and
/// placers kept by text
pub(super) fn giant_worker(jobs: mpsc::Receiver<GiantJob>, done: mpsc::Sender<GiantDone>) {
    let mut wholes: BTreeMap<i64, Arc<Whole>> = BTreeMap::new();
    let mut worlds = SphereWorlds::default();
    while let Ok(job) = jobs.recv() {
        let began = Instant::now();
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let frames: &FramesMap = match &job.on {
                GiantOn::Surface { map, .. } => map.frames.as_ref().ok_or("a map with no frames")?,
                GiantOn::Sphere { frames, .. } => frames,
            };
            let meshes = |levels: &[mesh_giants::Level]| -> BTreeMap<i64, MeshData> {
                levels
                    .iter()
                    .filter_map(|l| {
                        let (corners, sizes, index) = l.faces.as_ref()?;
                        Some((l.level, giant_mesh(frames, corners, sizes, index, frames.phase(l.level))))
                    })
                    .collect()
            };
            let (map, world, kept, below) = match &job.on {
                GiantOn::Sphere { rho, .. } => {
                    let levels = sphere_giants(&job, frames, *rho, &mut worlds)?;
                    let laid = meshes(&levels);
                    return Ok((levels, laid));
                }
                GiantOn::Surface { map, world, kept, below } => (map, world, kept, below),
            };
            if map.rule_floor.is_some() {
                let levels = rule_giants(&job, map, world, kept, below)?;
                let laid = meshes(&levels);
                return Ok((levels, laid));
            }
            let chart = map.chart();
            for &(level, ..) in &job.windows {
                let m = dashu::integer::IBig::from(map.k).pow(level.max(0) as usize);
                if !wholes.contains_key(&level) && mesh_pieces::is_whole(&map.mesh, &m, frames.global_points) {
                    let whole = map
                        .asked(|| map.mesh.whole(&chart, &m))
                        .map_err(|e| format!("level {level}'s whole lattice: {e:?}"))?;
                    wholes.insert(level, Arc::new(whole));
                }
            }
            let here = mesh_giants::Here {
                mesh: &map.mesh,
                chart: &chart,
                search: Some(&map.search),
                world,
                levels: job.levels,
                k: map.k,
                below,
                camera: job.camera,
                h: job.h,
                view: job.view,
            };
            let levels = map
                .asked(|| mesh_giants::build(&here, &frames.giant, &job.windows, &|level| wholes.get(&level).cloned()))
                .map_err(|e| format!("{e:?}"))?;
            let laid = meshes(&levels);
            Ok((levels, laid))
        }));
        // (a panic caught, as the level builder's (frames/builder.rs): the build's error answered and what the thread
        // kept let go, the next window built. Uncaught, the thread ended with no answer sent: the giants' `pending`
        // stayed set and no window was asked for again in that map, nothing said. The code review of 17 December 2026)
        let built = match caught {
            Ok(built) => built,
            Err(panic) => {
                (wholes, worlds) = (BTreeMap::new(), SphereWorlds::default());
                Err(format!("the build panicked: {}", crate::panic_message(&*panic)))
            }
        };
        let ran = began.elapsed().as_secs_f64();
        let world = match &job.on {
            GiantOn::Surface { world, .. } => Some(world.clone()),
            GiantOn::Sphere { .. } => None,
        };
        let answer =
            GiantDone { world, levels: job.levels, text: job.text, camera: job.camera, view: job.view, built, ran };
        if done.send(answer).is_err() {
            return;
        }
    }
}

impl Giants {
    /// The window builds finished since the last tick, taken in: the levels they built
    pub(super) fn land(&mut self) -> Vec<i64> {
        let mut landed = Vec::new();
        while let Ok(done) = self.done.try_recv() {
            self.pending = false;
            match done.built {
                Ok((levels, meshes)) => {
                    self.landed.extend(meshes);
                    self.failures = 0;
                    self.built += 1;
                    self.most_ms = self.most_ms.max(1000.0 * done.ran);
                    self.numbers += 1;
                    let build = Arc::new(GiantBuild {
                        world: done.world,
                        levels: done.levels,
                        text: done.text,
                        center: done.camera,
                        view: done.view,
                        number: self.numbers,
                    });
                    // (taken in by their numbers, coarsest first)
                    let made: BTreeMap<i64, mesh_giants::Level> = levels.into_iter().map(|l| (l.level, l)).collect();
                    for (level, made) in made {
                        self.exact.insert(level, GiantLevel { build: build.clone(), made });
                        landed.push(level);
                    }
                }
                Err(error) => {
                    self.failures += 1;
                    godot_warn!("{}: the giant levels' windows ({} failed): {error}", self.host, self.failures);
                }
            }
        }
        landed
    }

    /// Where a build's map is in today's (kept in `places`, by today's text)
    fn place(places: &mut BTreeMap<u64, GiantPlace>, here: &Here, build: &Arc<GiantBuild>) -> Option<(V3, f64)> {
        if let Some(place) = places.get(&build.number)
            && place.text == here.text
        {
            return Some((place.offset, place.scale));
        }
        let (offset, scale) = here.place(build.world.as_ref(), build.levels, &build.text)?;
        let place = GiantPlace { build: Arc::downgrade(build), text: here.text.to_string(), offset, scale };
        places.insert(build.number, place);
        Some((offset, scale))
    }

    /// The giant levels to be built, coarsest first: those never built, and those the view will outgrow or whose faces
    /// are too far from their build's camera, of the ones looked at this tick
    fn due(
        &mut self,
        map: &FramesMap,
        here: &Here,
        giant: &std::ops::Range<i64>,
        window: f64,
        exact_from: f64,
        growth: f64,
    ) -> Vec<i64> {
        let past = (giant.start..self.known.start).chain(self.known.end..giant.end);
        let mut due: Vec<i64> = past.filter(|l| map.drawn(*l) && !self.exact.contains_key(l)).collect();
        if due.is_empty() {
            self.known = giant.clone();
        }
        // (the levels near the giant ones' end and those with faces looked at each tick, the coarser ones a share of
        // them a tick in turn: a level GIANTS_NEAR coarser moves through its own cells 64 levels' growth as slowly
        // (phi^64 on the Penrose plane), and a dive a thousand levels down walked them all, each build placed again in
        // each new world, and compared every place kept with every level: 680,000 comparisons a tick at level 2,247,
        // 16 December 2026)
        let near = giant.end - GIANTS_NEAR;
        let share = self.exact.len().div_ceil(GIANTS_SWEEP);
        let turn = self.exact.range(self.sweep.min(near)..near).take(share).map(|(&level, _)| level);
        let mut looked: Vec<i64> = turn.collect();
        self.sweep = looked.last().filter(|_| looked.len() == share).map_or(i64::MIN, |last| last + 1);
        looked.extend(self.nodes.range(..near).map(|(&level, _)| level));
        looked.extend(self.exact.range(near..).map(|(&level, _)| level));
        // (each build's place and the camera's distance from its middle worked out once: deep down the giant levels are
        // hundreds, most of them of a build or two, and each level worked its build's out again, a share of the
        // headset's frame that grew with the dive's depth)
        let mut builds: std::collections::HashMap<u64, Option<(f64, f64)>> = std::collections::HashMap::new();
        for level in looked {
            let Some(GiantLevel { build, made: entry }) = self.exact.get(&level) else { continue };
            let placed = *builds.entry(build.number).or_insert_with(|| {
                Self::place(&mut self.places, here, build).map(|(offset, scale)| {
                    let c = here.camera;
                    let own = [0, 1, 2].map(|i| (c[i] - offset[i]) / scale - build.center[i]);
                    (scale, (own[0] * own[0] + own[1] * own[1] + own[2] * own[2]).sqrt())
                })
            });
            let Some((scale, distance)) = placed else {
                due.push(level);
                continue;
            };
            // (The view while it stays giant: until its cells are exact_from drone heights)
            let grown = growth.min((entry.size * scale / (exact_from * here.h)).max(1.0));
            // (Not ">": a NaN distance is due, as the add-on's "not <=")
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            let outgrown = !(distance + grown * here.clip_end / scale <= entry.reach);
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            let far =
                entry.faces.is_some() && !(build.view.max(map.shell_step * distance) <= map.overbuilt * window / scale);
            if outgrown || far {
                due.push(level);
            }
        }
        due.sort_unstable();
        due.dedup();
        due
    }

    /// The giant levels this tick: those no longer giant let go; those due (never built, a window the view will outgrow
    /// CLIMB_LEAD s from now while it stays giant, or faces too far from their build's camera for their float32
    /// corners) asked for in one build, if none is under way; the landed levels' faces written; each level with faces
    /// placed about the camera. The levels with frames (FramesMap::drawn()) from first up to boundary are giant; size
    /// is a level's cells where the drone is, window the view's (map units), landed the levels taken in this tick.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tick(
        &mut self,
        map: &FramesMap,
        here: &Here,
        giant: std::ops::Range<i64>,
        size: &dyn Fn(i64) -> f64,
        window: f64,
        exact_from: f64,
        descent: f64,
        landed: Vec<i64>,
    ) {
        let giant = giant.start..giant.end.max(giant.start);
        let mut changed: Vec<i64> = landed;
        // (every level kept has frames: no other is asked for)
        let gone = self.exact.range(..giant.start).chain(self.exact.range(giant.end..));
        for level in gone.map(|(&level, _)| level).collect::<Vec<i64>>() {
            self.exact.remove(&level);
            changed.push(level);
        }
        // (one built stays till it's no longer giant, so what's known to be stays known: 1,750 levels down a dive on the
        // Penrose plane every one of them was asked after three times a tick, 0.5 ms in the cloud, 25 December 2026)
        let known = self.known.start.max(giant.start)..self.known.end.min(giant.end);
        self.known = if known.is_empty() { giant.start..giant.start } else { known };
        let growth = (descent.max(0.0) * map.climb_lead).min(30.0).exp();
        let due = if self.pending || self.failures >= GIANT_FAILURES {
            Vec::new()
        } else {
            self.due(map, here, &giant, window, exact_from, growth)
        };
        if !due.is_empty() {
            // Each level's window: LEVEL_CELLS of its cells or the view's window times views, whichever is less, never
            // less than the view's
            let views = (growth * growth).max(map.views_least).min(map.views_most);
            let windows: Vec<(i64, f64, f64)> = due
                .iter()
                .map(|&level| {
                    let cells = size(level);
                    (level, window.max((map.level_cells * cells).min(views * window)), cells)
                })
                .collect();
            let on = match &here.on {
                Lattice::Surface(s) => GiantOn::Surface {
                    map: s.map.clone(),
                    world: s.world.clone(),
                    kept: s.kept.clone(),
                    below: s.below.clone(),
                },
                Lattice::Sphere(s) => GiantOn::Sphere { frames: s.frames.clone(), rho: s.rho },
            };
            let job = GiantJob {
                on,
                levels: here.levels,
                text: here.text.to_string(),
                camera: here.camera,
                h: here.h,
                view: window,
                windows,
            };
            self.pending = self.jobs.send(job).is_ok();
        }
        // The levels taken in or let go: their faces written (laid out on the thread), or their nodes made free
        let writing = Instant::now();
        for level in changed {
            let faces = self.exact.get(&level).and_then(|giant| giant.made.faces.as_ref());
            let laid = self.landed.remove(&level);
            let Some((corners, sizes, index)) = faces else {
                if let Some(mut node) = self.nodes.remove(&level) {
                    node.set_visible(false);
                    self.free.push(node);
                }
                continue;
            };
            let mesh = laid.unwrap_or_else(|| giant_mesh(map, corners, sizes, index, map.phase(level))).mesh();
            let mut node = match self.nodes.remove(&level).or_else(|| self.free.pop()) {
                Some(node) => node,
                None => {
                    let mut node = MeshInstance3D::new_alloc();
                    node.set_material_override(&self.material);
                    self.container.add_child(&node);
                    node
                }
            };
            node.set_mesh(&mesh);
            self.nodes.insert(level, node);
        }
        self.write_ms = 1000.0 * writing.elapsed().as_secs_f64();
        // Each placed where its build is in today's map, about the camera
        for (level, node) in &mut self.nodes {
            let Some(GiantLevel { build, .. }) = self.exact.get(level) else { continue };
            let placed = Self::place(&mut self.places, here, build);
            // (as Godot's floats: one built many levels up, in a dive faster than its builds, is past their range here)
            let placed = placed.map(|(offset, scale)| {
                let at = [0, 1, 2].map(|i| (offset[i] + scale * build.center[i] - here.camera[i]) as f32);
                (Vector3::new(at[0], at[1], at[2]), scale as f32)
            });
            // (a build with no placing at all is one whose world today's can't be read from; one placed at no number is
            // the count's)
            let unplaced = placed.is_some_and(|(at, scale)| !crate::placeable(&[at.x, at.y, at.z, scale]));
            match placed.filter(|_| !unplaced) {
                Some((at, scale)) => {
                    node.set_position(at);
                    node.set_scale(Vector3::splat(scale));
                    node.set_visible(true);
                }
                None => node.set_visible(false),
            }
            self.unplaced += unplaced as u64;
        }
        self.places.retain(|_, place| place.build.strong_count() > 0);
    }
}

/// The giant levels this near their end looked at every tick, and the coarser ones one in GIANTS_SWEEP a tick
/// (Giants::due())
pub(super) const GIANTS_NEAR: i64 = 64;
pub(super) const GIANTS_SWEEP: usize = 16;

/// A giant level's faces as a mesh's surface: each face (convex: a solid's side or cap triangle, cut to cubes) fanned
/// from its first corner, its normal flat, its piece's color at the level's phase
pub(super) fn giant_mesh(map: &FramesMap, corners: &[f64], sizes: &[i64], index: &[i64], phase: usize) -> MeshData {
    let mut starts = Vec::with_capacity(sizes.len());
    let mut at = 0usize;
    for &count in sizes {
        starts.push(at..at + count as usize);
        at += count as usize;
    }
    let points = |face: usize| -> Vec<V3> {
        starts[face].clone().map(|c| [corners[3 * c], corners[3 * c + 1], corners[3 * c + 2]]).collect()
    };
    let sides = map.lines.then(|| crate::edges::polygon_sides(sizes.len(), &points));
    let mut mesh = if sides.is_some() { MeshBuilder::sided() } else { MeshBuilder::default() };
    for (face, &piece) in index.iter().enumerate().take(sizes.len()) {
        let points = points(face);
        let normal = newell(&points);
        // (the piece it's of, and which side of its ground: cut_at_ground())
        let (piece, pieces) = (piece.max(0) as usize, map.colors.len().max(1));
        let c = map.colors.get(piece % pieces).map_or([0.8, 0.8, 0.8, 1.0], |list| list[phase % list.len()]);
        let color = Color::from_rgba(c[0], c[1], c[2], if piece >= pieces { OVER_ALPHA } else { UNDER_ALPHA });
        let places = points.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]);
        match &sides {
            Some(sides) => mesh.polygon_sided(places, &sides[face], normal, color),
            None => mesh.polygon(places, normal, color),
        }
    }
    mesh.finish()
}
