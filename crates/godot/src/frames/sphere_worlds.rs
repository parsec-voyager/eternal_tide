//! The sphere maps' worlds for the frames (out of frames.rs: the code review's split of 16 December 2026, moved as
//! they were): the cube's and the icosahedron's layouts, a sphere world and its placer, the kept builds, and the worlds
//! kept by their text (SphereWorlds: its own caches).

use super::*;

/// How much further than asked an icosahedron's level is walked (its cells): the flat icosahedron's places are
/// irrational floats, so a lattice point exactly a whole radius from the point a level is built round (on an edge
/// through it, or at a corner) is in or out by the rounding of the walk's sums, which the add-on makes in another
/// order. Half a cell further no point is at the radius, and a level's pieces are the add-on's walked as far
/// (tools/sphere_frames_compare.py walks them so). The pieces keep the radius asked: frames::due builds a level again
/// whose radius isn't the one it wants, and told the walk's, it asked for every level again every tick.
pub(super) const ICO_TIE: f64 = 0.5;

/// The cube a cube sphere map's frames stand on, one for the process (it keeps the whole lattices of its coarse levels)
pub(super) fn cube() -> &'static Cube {
    static CUBE: OnceLock<Cube> = OnceLock::new();
    CUBE.get_or_init(Cube::new)
}

/// The icosahedron an icosahedron sphere map's frames stand on, one for the process (as the cube)
pub(super) fn ico() -> &'static Icosahedron {
    static ICO: OnceLock<Icosahedron> = OnceLock::new();
    ICO.get_or_init(Icosahedron::new)
}

/// A sphere map's layout, told by its world's text (the icosahedron's starts with its name, as the add-on's): what the
/// frames' tick asks of it that needs no world
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
    Cube,
    Ico,
}

impl Layout {
    pub(super) fn of(text: &str) -> Layout {
        if text.split_whitespace().next() == Some(sphere_ico::LAYOUT) { Layout::Ico } else { Layout::Cube }
    }

    /// The level whose cells are about a unit at the anchor of a world of n (SphereLattice.unit_level(): the cube's
    /// cells are 2N / 2^level units, the icosahedron's N / 2^level)
    pub(super) fn unit_level(self, n: i64) -> i64 {
        n + match self {
            Layout::Cube => cube_world::LEVEL_SHIFT,
            Layout::Ico => sphere_ico::LEVEL_SHIFT,
        }
    }

    /// The first level's radius in cells (SphereLattice.first_radius()): every point if it's kept whole, else build
    pub(super) fn first_radius(self, level: i64, build: f64) -> f64 {
        match self {
            Layout::Cube => cube().first_radius(level, build),
            Layout::Ico => ico().first_radius(level, build),
        }
    }
}

/// The engine's error as the frames' warnings say it
pub(super) fn stop_text(stop: Stop) -> String {
    match stop {
        Stop::Bad(why) => why,
        other => format!("{other:?}"),
    }
}

/// A sphere map's world of either layout, made from its text: the cube's (sphere_world) or the icosahedron's
/// (sphere_ico), and the engine's calls the frames make in it, each layout's function of the same name (sphere_pieces
/// and sphere_giants on the cube, sphere_ico_pieces and sphere_ico_giants on the icosahedron), as the add-on's
/// SphereLattice calls its chart's
pub(super) enum SphereWorld {
    Cube(CubeWorld),
    Ico(IcoWorld),
}

/// A world's decimal placer, of its layout (made the first time a point is put with it). A thread keeps a few, one for
/// each digits asked: their size doesn't matter.
#[allow(clippy::large_enum_variant)]
pub(super) enum Placer {
    Cube(LazyPlacer),
    Ico(IcoLazyPlacer),
}

impl Placer {
    pub(super) fn digits(&self) -> usize {
        match self {
            Placer::Cube(placer) => placer.digits,
            Placer::Ico(placer) => placer.digits,
        }
    }
}

impl SphereWorld {
    /// The world a text holds, or None if it isn't a sphere's world
    pub(super) fn from_text(text: &str, rho: f64) -> Option<SphereWorld> {
        match Layout::of(text) {
            Layout::Cube => CubeWorld::from_text(text, rho).map(SphereWorld::Cube),
            Layout::Ico => IcoWorld::from_text(text, rho).map(SphereWorld::Ico),
        }
    }

    /// Levels' cells at the anchor (map units), measured together (cell_sizes()), or None where they can't be placed
    pub(super) fn cell_sizes(&mut self, levels: &[i64]) -> Option<Vec<f64>> {
        match self {
            SphereWorld::Cube(world) => sphere_pieces::cell_sizes(world, levels),
            SphereWorld::Ico(world) => sphere_ico_pieces::cell_sizes(world, levels),
        }
    }

    /// Where the map of the world of text `then` is in this one's: its origin and how much bigger map units are now
    /// (transform())
    pub(super) fn transform(&mut self, then: &str) -> Option<(V3, f64)> {
        match self {
            SphereWorld::Cube(world) => sphere_pieces::transform(world, then),
            SphereWorld::Ico(world) => sphere_ico_pieces::transform(world, then),
        }
    }

    /// A placer for the drone h map units over the sphere (its digits for the world's depth and that height)
    pub(super) fn placer(&self, h: f64) -> Placer {
        match self {
            SphereWorld::Cube(world) => Placer::Cube(LazyPlacer::new(world.n, world.rho, h)),
            SphereWorld::Ico(world) => Placer::Ico(IcoLazyPlacer::new(world.n, world.rho, h)),
        }
    }

    /// A level's pieces round the lattice point nearest the point below the camera q (map units), out to radius of its
    /// cells (the icosahedron's walked ICO_TIE further), and that point's key (center() then build())
    pub(super) fn build(
        &mut self,
        placer: &mut Placer,
        frames: &FramesMap,
        q: V3,
        level: i64,
        radius: f64,
    ) -> Result<(Pieces, Key), String> {
        let (solids, posts, beams) = (&frames.solids, frames.posts, frames.beams);
        match (self, placer) {
            (SphereWorld::Cube(world), Placer::Cube(placer)) => {
                let below = CubeBelow::new(world, q).ok_or("no point below the drone")?;
                let center = cube().center(world, &below, level).ok_or("no lattice point below the drone")?;
                let pieces = sphere_pieces::build(cube(), world, level, &center, radius, solids, posts, beams, placer)
                    .map_err(stop_text)?;
                Ok((pieces.built, center))
            }
            (SphereWorld::Ico(world), Placer::Ico(placer)) => {
                let below = sphere_ico_pieces::Below::new(world, q).ok_or("no point below the drone")?;
                let center = ico().center(world, &below, level).ok_or("no lattice point below the drone")?;
                let reach = radius + ICO_TIE;
                let mut built =
                    sphere_ico_pieces::build(ico(), world, level, &center, reach, solids, posts, beams, placer)
                        .map_err(stop_text)?
                        .built;
                built.radius = radius;
                Ok((built, center))
            }
            _ => Err("a placer of the other layout".into()),
        }
    }

    /// The giant levels' faces in their windows round the camera (map units; levels: (level, window, its cells' size),
    /// coarsest first), as the add-on's add_levels() and exact_build() work them out
    pub(super) fn giants(
        &mut self,
        placer: &mut Placer,
        giant: &GiantShape,
        camera: V3,
        h: f64,
        view: f64,
        levels: &[(i64, f64, f64)],
    ) -> Result<Vec<mesh_giants::Level>, String> {
        match (self, placer) {
            (SphereWorld::Cube(world), Placer::Cube(placer)) => {
                sphere_giants::build(cube(), world, camera, camera, h, view, levels, giant, placer)
            }
            (SphereWorld::Ico(world), Placer::Ico(placer)) => {
                sphere_ico_giants::build(ico(), world, camera, camera, h, view, levels, giant, placer)
            }
            _ => return Err("a placer of the other layout".into()),
        }
        .map_err(stop_text)
    }
}

/// A lattice point's key as the add-on's recorders write it: its kind (0 a mesh corner, 1 on an edge, 2 inside a
/// face) and its numbers
pub(super) fn key_text(key: &Key) -> Vec<String> {
    match key {
        Key::Vertex(v) => vec!["0".into(), v.to_string(), "0".into(), "0".into()],
        Key::Edge(e, t) => vec!["1".into(), e.to_string(), t.to_string(), "0".into()],
        Key::Face(f, i, j) => vec!["2".into(), f.to_string(), i.to_string(), j.to_string()],
    }
}

/// What a sphere map's frames keep on the frame's thread between ticks (the add-on's module-level caches): the world of
/// the last text asked in (made from the text; its charts filled as they're asked), each level's cells measured in it
/// (kept as measured: measured again in another batch, a size differs in the last bits), and the clock the drone's
/// motion over the sphere is timed by. Its own world, not the sphere node's: what it fills is the frames' only.
pub struct SphereKept {
    pub(super) world: RefCell<Option<(String, SphereWorld)>>,
    pub(super) sizes: RefCell<(String, BTreeMap<i64, f64>)>,
    pub(super) clock: Instant,
}

impl Default for SphereKept {
    fn default() -> SphereKept {
        SphereKept {
            world: RefCell::new(None),
            sizes: RefCell::new((String::new(), BTreeMap::new())),
            clock: Instant::now(),
        }
    }
}

impl SphereKept {
    /// f of the world of text (made if it's another's than the last), or None if the text isn't a sphere's world
    pub(super) fn with_world<T>(&self, text: &str, rho: f64, f: impl FnOnce(&mut SphereWorld) -> T) -> Option<T> {
        let mut kept = self.world.borrow_mut();
        if kept.as_ref().is_none_or(|(t, _)| t != text) {
            *kept = Some((text.to_string(), SphereWorld::from_text(text, rho)?));
        }
        kept.as_mut().map(|(_, world)| f(world))
    }

    /// Levels' cells in the world of text measured together, those not yet (cell_sizes(); a level past a float's range
    /// infinite, unmeasured; a batch that can't be placed, each level again alone, NaN if it can't be)
    pub(super) fn measure(&self, text: &str, rho: f64, n: i64, levels: &[i64]) {
        let mut sizes = self.sizes.borrow_mut();
        if sizes.0 != text {
            *sizes = (text.to_string(), BTreeMap::new());
        }
        let mut batch: Vec<i64> = levels.iter().copied().filter(|l| !sizes.1.contains_key(l)).collect();
        batch.sort();
        batch.dedup();
        for &level in &batch {
            if n - level > FLOAT_LEVELS || level < 0 {
                sizes.1.insert(level, f64::INFINITY);
            }
        }
        batch.retain(|l| !sizes.1.contains_key(l));
        if batch.is_empty() {
            return;
        }
        match self.with_world(text, rho, |world| world.cell_sizes(&batch)).flatten() {
            Some(measured) => sizes.1.extend(batch.iter().copied().zip(measured)),
            None => {
                for level in batch {
                    let alone = self.with_world(text, rho, |world| world.cell_sizes(&[level])).flatten();
                    sizes.1.insert(level, alone.and_then(|s| s.first().copied()).unwrap_or(f64::NAN));
                }
            }
        }
    }

    /// A level's cells where the drone is (map units), measured if it isn't yet with the LEVEL_BATCH levels from it
    /// (parts.wanted_levels()'s batches, going finer)
    pub(super) fn size(&self, text: &str, rho: f64, n: i64, level: i64) -> f64 {
        let known = {
            let sizes = self.sizes.borrow();
            if sizes.0 == text { sizes.1.get(&level).copied() } else { None }
        };
        known.unwrap_or_else(|| {
            self.measure(text, rho, n, &(level..level + LEVEL_BATCH).collect::<Vec<_>>());
            self.sizes.borrow().1.get(&level).copied().unwrap_or(f64::NAN)
        })
    }

    /// Where the map of the world of text `then` is in today's (text): its origin then and how much bigger map units are
    /// now (its layout's transform())
    pub fn transform(&self, text: &str, rho: f64, then: &str) -> Option<(V3, f64)> {
        self.with_world(text, rho, |world| world.transform(then)).flatten()
    }
}

/// A builder thread's sphere world and its placers: the world of the last text asked in (made from it, its charts
/// filled as they're asked: a thread's own) and its placers by digits (a placer works its directions out once, so
/// one made for every build would work them out again)
#[derive(Default)]
pub(super) struct SphereWorlds {
    pub(super) world: Option<(String, SphereWorld)>,
    pub(super) placers: Vec<(usize, Placer)>,
}

impl SphereWorlds {
    /// The world of text and its placer for the drone h map units over the sphere
    pub(super) fn get(&mut self, text: &str, rho: f64, h: f64) -> Result<(&mut SphereWorld, &mut Placer), String> {
        let SphereWorlds { world, placers } = self;
        if world.as_ref().is_none_or(|(t, _)| t != text) {
            let made = SphereWorld::from_text(text, rho).ok_or_else(|| format!("no sphere's world in {text:?}"))?;
            *world = Some((text.to_string(), made));
            placers.clear();
        }
        let (_, world) = world.as_mut().expect("made above");
        let placer = world.placer(h);
        let at = match placers.iter().position(|(digits, _)| *digits == placer.digits()) {
            Some(at) => at,
            None => {
                placers.push((placer.digits(), placer));
                placers.len() - 1
            }
        };
        Ok((world, &mut placers[at].1))
    }
}
