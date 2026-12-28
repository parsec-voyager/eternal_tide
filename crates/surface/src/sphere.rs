//! A sphere map as a host flies it: its world in either layout, the cube's or the icosahedron's, what's kept of it
//! between ticks, and what its 3D frames stand on ([`Ground`]).
//!
//! The engine has each layout's functions twice, by the same names (sphere_world, sphere_pieces and sphere_giants on
//! the cube; sphere_ico, sphere_ico_pieces and sphere_ico_giants on the icosahedron): told apart here, once.

use crate::frames::{Ask, Drawn, Ground, Levels, Look, Stand, Work};
use crate::pool;
use eternal_return_engine::chart::V3;
use eternal_return_engine::mesh_giants::{self, GiantShape};
use eternal_return_engine::mesh_pieces::Pieces;
use eternal_return_engine::motion::Motion;
use eternal_return_engine::own_reach::Seen;
use eternal_return_engine::smooth::Stop;
use eternal_return_engine::{
    sphere_giants, sphere_ico, sphere_ico_giants, sphere_ico_pieces, sphere_pieces, sphere_plan, sphere_world,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

/// A level's cells are measured as differences of its points placed in floats: those more than so many octaves over the
/// map unit are past what floats hold
const FLOAT_LEVELS: i64 = 1000;

/// The cube every cube sphere's frames stand on, and the icosahedron: one each, since they keep their coarse levels'
/// whole lattices
fn cube() -> &'static sphere_pieces::Cube {
    static CUBE: OnceLock<sphere_pieces::Cube> = OnceLock::new();
    CUBE.get_or_init(sphere_pieces::Cube::new)
}

fn ico() -> &'static sphere_ico_pieces::Icosahedron {
    static ICO: OnceLock<sphere_ico_pieces::Icosahedron> = OnceLock::new();
    ICO.get_or_init(sphere_ico_pieces::Icosahedron::new)
}

/// A world of either layout
pub enum Globe {
    Cube(sphere_world::World),
    Ico(sphere_ico::IcoWorld),
}

/// `on_globe!(globe, w, world, pieces => ...)`: the expression on whichever layout this is, `w` its world, `world` and
/// `pieces` its layout's modules
#[macro_export]
macro_rules! on_globe {
    ($globe:expr, $w:ident, $world:ident, $pieces:ident => $body:expr) => {
        match $globe {
            $crate::sphere::Globe::Cube($w) => {
                #[allow(unused_imports)]
                use eternal_return_engine::{sphere_pieces as $pieces, sphere_world as $world};
                $body
            }
            $crate::sphere::Globe::Ico($w) => {
                #[allow(unused_imports)]
                use eternal_return_engine::{sphere_ico as $world, sphere_ico_pieces as $pieces};
                $body
            }
        }
    };
}

impl Globe {
    /// The world of a text, rho map units a unit, the layout told by its name in front (the cube's has none); None if
    /// it isn't a sphere's
    pub fn from_text(text: &str, rho: f64) -> Option<Globe> {
        if text.split_whitespace().next() == Some(sphere_ico::LAYOUT) {
            sphere_ico::IcoWorld::from_text(text, rho).map(Globe::Ico)
        } else {
            sphere_world::World::from_text(text, rho).map(Globe::Cube)
        }
    }

    pub fn text(&self) -> String {
        on_globe!(self, w, world, pieces => w.text())
    }

    pub fn n(&self) -> i64 {
        on_globe!(self, w, world, pieces => w.n)
    }
}

/// The placers made for a world, one for each number of digits asked for: a placer keeps the directions it has worked
/// out
#[derive(Default)]
struct Placers {
    cube: Vec<sphere_pieces::LazyPlacer>,
    ico: Vec<sphere_ico_pieces::IcoLazyPlacer>,
}

/// The placer among those kept with as many digits as a new one, or that new one, kept
fn kept<T>(placers: &mut Vec<T>, new: T, digits: impl Fn(&T) -> usize) -> &mut T {
    let at = placers.iter().position(|p| digits(p) == digits(&new)).unwrap_or_else(|| {
        placers.push(new);
        placers.len() - 1
    });
    &mut placers[at]
}

/// A sphere's world and what's kept for the anchor it has
pub struct Sphere {
    pub globe: Globe,
    /// Each level's cells at the anchor (map units), measured once: measured in another batch, the last bits differ
    sizes: BTreeMap<i64, f64>,
    /// Where other worlds' maps are in today's, by their texts
    places: BTreeMap<String, (V3, f64)>,
    placers: Placers,
}

impl Sphere {
    pub fn new(globe: Globe) -> Sphere {
        Sphere { globe, sizes: BTreeMap::new(), places: BTreeMap::new(), placers: Placers::default() }
    }

    /// What was kept for the anchor it had, let go once the world has moved
    pub fn moved(&mut self) {
        self.sizes.clear();
        self.places.clear();
        self.placers = Placers::default();
    }

    /// Levels' cells at the anchor (map units), those not measured yet measured together. The drone is never far from
    /// the anchor in cells it sees, and the chart changes their size smoothly and little between. Infinite past what
    /// floats hold; not a number where a level can't be placed.
    pub fn cell_sizes(&mut self, levels: &[i64]) -> Vec<f64> {
        let mut new: Vec<i64> = levels.iter().copied().filter(|level| !self.sizes.contains_key(level)).collect();
        new.sort_unstable();
        new.dedup();
        let n = self.globe.n();
        for &level in new.iter().filter(|&&level| level < 0 || n - level > FLOAT_LEVELS) {
            self.sizes.insert(level, f64::INFINITY);
        }
        new.retain(|level| !self.sizes.contains_key(level));
        let mut measure = |new: &[i64]| on_globe!(&mut self.globe, w, world, pieces => pieces::cell_sizes(w, new));
        if !new.is_empty() {
            let measured = match measure(&new) {
                Some(measured) => measured,
                // (one of them can't be placed: each by itself)
                None => new.iter().map(|&k| measure(&[k]).map_or(f64::NAN, |found| found[0])).collect(),
            };
            self.sizes.extend(new.into_iter().zip(measured));
        }
        levels.iter().map(|level| self.sizes[level]).collect()
    }

    /// Every level's cells measured at this anchor so far
    pub fn sizes(&self) -> &BTreeMap<i64, f64> {
        &self.sizes
    }

    /// Where the map of the world of text `then` (this one's before loops and recenters) is in today's: its origin, and
    /// how much bigger map units are now
    pub fn transform(&mut self, then: &str) -> Option<(V3, f64)> {
        if let Some(&found) = self.places.get(then) {
            return Some(found);
        }
        let found = on_globe!(&mut self.globe, w, world, pieces => pieces::transform(w, then))?;
        self.places.insert(then.to_owned(), found);
        Some(found)
    }

    /// A level whose cells are about a map unit at the anchor
    pub fn unit_level(&self) -> i64 {
        on_globe!(&self.globe, w, world, pieces => pieces::unit_level(w))
    }

    /// Whether a level is kept whole, its points being few
    pub fn is_whole(&self, level: i64) -> bool {
        match &self.globe {
            Globe::Cube(_) => cube().is_whole(level),
            Globe::Ico(_) => ico().is_whole(level),
        }
    }

    /// A level's pieces round its lattice point nearest the point below q (map units), out to radius of its cells
    /// (infinite: the whole level)
    pub fn frames(&mut self, shape: &GiantShape, q: V3, level: i64, radius: f64) -> Result<Pieces, Stop> {
        let lost = |what: &str| Stop::Bad(format!("a sphere's {what} that floats can't hold"));
        let (solids, posts, beams) = (&shape.solids, shape.posts, shape.beams);
        let Sphere { globe, placers, .. } = self;
        match globe {
            Globe::Cube(w) => {
                let below = sphere_plan::Below::new(w, q).ok_or_else(|| lost("point below"))?;
                let center = cube().center(w, &below, level).ok_or_else(|| lost("lattice point below"))?;
                let new = sphere_pieces::LazyPlacer::new(w.n, w.rho, sphere_world::height(w, q).abs());
                let placer = kept(&mut placers.cube, new, |p| p.digits);
                sphere_pieces::build(cube(), w, level, &center, radius, solids, posts, beams, placer).map(|l| l.built)
            }
            Globe::Ico(w) => {
                let below = sphere_ico_pieces::Below::new(w, q).ok_or_else(|| lost("point below"))?;
                let center = ico().center(w, &below, level).ok_or_else(|| lost("lattice point below"))?;
                let new = sphere_ico_pieces::IcoLazyPlacer::new(w.n, w.rho, sphere_ico::height(w, q).abs());
                let placer = kept(&mut placers.ico, new, |p| p.digits);
                sphere_ico_pieces::build(ico(), w, level, &center, radius, solids, posts, beams, placer)
                    .map(|l| l.built)
            }
        }
    }

    /// The giant levels' pieces, exactly, each of `levels` ((level, window, its cells' size)) cut to a cube of its
    /// window's half side round the camera, coarsest first: q the camera as the sphere sees it (lifted, with 3D tiles)
    /// and h its height, their faces split from `view` up
    pub fn giants(
        &mut self,
        shape: &GiantShape,
        (camera, q, h): (V3, V3, f64),
        view: f64,
        levels: &[(i64, f64, f64)],
    ) -> Result<Vec<mesh_giants::Level>, Stop> {
        let Sphere { globe, placers, .. } = self;
        match globe {
            Globe::Cube(w) => {
                let placer = kept(&mut placers.cube, sphere_pieces::LazyPlacer::new(w.n, w.rho, h), |p| p.digits);
                sphere_giants::build(cube(), w, camera, q, h, view, levels, shape, placer)
            }
            Globe::Ico(w) => {
                let placer = kept(&mut placers.ico, sphere_ico_pieces::IcoLazyPlacer::new(w.n, w.rho, h), |p| p.digits);
                sphere_ico_giants::build(ico(), w, camera, q, h, view, levels, shape, placer)
            }
        }
    }
}

/// What a sphere map's frames stand on: its world today, the camera, and the camera as the sphere sees it (lifted, with
/// 3D tiles) with its height
pub struct OnSphere {
    sphere: Arc<Mutex<Sphere>>,
    stand: Stand,
    camera: V3,
    lifted: V3,
    h: f64,
}

fn locked(sphere: &Mutex<Sphere>) -> MutexGuard<'_, Sphere> {
    sphere.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn told(stop: Stop) -> String {
    match stop {
        Stop::Bad(why) => why,
        other => format!("{other:?}"),
    }
}

impl OnSphere {
    pub fn new(sphere: &Arc<Mutex<Sphere>>, camera: V3, lifted: V3) -> OnSphere {
        let (stand, h) = {
            let globe = &locked(sphere).globe;
            let h = on_globe!(globe, w, world, pieces => world::height(w, lifted));
            (Stand { text: globe.text(), levels: globe.n(), world: None }, h.abs().max(1e-300))
        };
        OnSphere { sphere: sphere.clone(), stand, camera, lifted, h }
    }
}

impl Ground for OnSphere {
    fn stand(&self) -> &Stand {
        &self.stand
    }

    fn camera(&self) -> V3 {
        self.camera
    }

    fn over(&self) -> V3 {
        self.lifted
    }

    /// The camera itself: the sphere's normals turn smoothly, so its offset along the surface is the point below's
    fn foot(&self) -> V3 {
        self.camera
    }

    fn height(&self) -> f64 {
        self.h
    }

    fn ratio(&self) -> f64 {
        2.0
    }

    fn step(&self) -> i64 {
        1
    }

    fn unit(&self) -> i64 {
        locked(&self.sphere).unit_level()
    }

    fn sizes(&self, levels: &[i64]) -> Vec<f64> {
        locked(&self.sphere).cell_sizes(levels)
    }

    /// Every point of it if they're few, once, else out to `build` of its cells
    fn first_radius(&self, level: i64, build: f64, _wanted: f64) -> f64 {
        if locked(&self.sphere).is_whole(level) { f64::INFINITY } else { build }
    }

    fn place(&self, then: &Stand) -> Option<(V3, f64)> {
        locked(&self.sphere).transform(&then.text)
    }

    /// All built in the tick: a level is about a ms
    fn levels_apart(&self) -> bool {
        false
    }

    fn giants_apart(&self) -> bool {
        false
    }

    /// (a sphere's cells are much alike: all of them are built)
    fn level(&self, shape: &Arc<GiantShape>, level: i64, ahead: V3, radius: f64, _seen: Seen) -> Work<Pieces> {
        let (sphere, shape) = (self.sphere.clone(), shape.clone());
        let q = [0, 1, 2].map(|k| self.lifted[k] + ahead[k]);
        Box::new(move || locked(&sphere).frames(&shape, q, level, radius).map_err(told))
    }

    fn giants(
        &self,
        shape: &Arc<GiantShape>,
        windows: Vec<(i64, f64, f64)>,
        view: f64,
    ) -> Work<Vec<mesh_giants::Level>> {
        let (sphere, shape, seen) = (self.sphere.clone(), shape.clone(), (self.camera, self.lifted, self.h));
        Box::new(move || locked(&sphere).giants(&shape, seen, view, &windows).map_err(told))
    }
}

/// A sphere map's 3D frames flown: their levels, how the drone moves over the sphere, and the map's number in the pool
pub struct Frames {
    owner: u64,
    motion: Motion,
    levels: Levels,
}

impl Frames {
    pub fn new(shape: GiantShape) -> Frames {
        Frames { owner: pool::owner(), motion: Motion::default(), levels: Levels::new(Arc::new(shape)) }
    }

    /// A tick of them ([`Levels::tick`]) for the camera, `lifted` as the sphere sees it (over 3D tiles)
    pub fn tick(
        &mut self,
        sphere: &Arc<Mutex<Sphere>>,
        camera: V3,
        lifted: V3,
        look: &Look,
        ask: &Ask,
    ) -> Result<Drawn, String> {
        self.levels.tick(&OnSphere::new(sphere, camera, lifted), look, &mut self.motion, self.owner, ask)
    }
}
