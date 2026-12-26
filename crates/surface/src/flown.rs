//! A surface map flown by a host that draws everything as meshes of its own (Blender's add-on), kept from tick to tick:
//! the map's data ([`Surface`]), its drone's motion, the kept levels of a substitution map, and what's drawn of its own
//! surface ([`plain`]), of its levels of design ([`floor`]) and of its 3D frames ([`frames`]). The host says where the
//! drone is and carries out what a tick answers; every build is made on the pool's workers, or here where there are
//! none.

use crate::floor::{self, Drawn, Levels, Look};
use crate::frames;
use crate::frames_ground::{OnSurface, Wholes};
use crate::laid::Laid;
use crate::plain;
use crate::pool::{self, Asked, pool};
use crate::{Surface, Today};
use eternal_return_engine::below::World;
use eternal_return_engine::chart::V3;
use eternal_return_engine::levels::Levels as Kept;
use eternal_return_engine::mesh_giants::GiantShape;
use eternal_return_engine::motion::Motion;
use std::sync::Arc;

/// The pool's name for the plain surface's builds, and their place in line: before every other
const PLAIN: &str = "plain";
const PLAIN_PRIORITY: f64 = -1e30;
/// The least height over the surface that anything's worked out for, as a share of how far the drone sees: a tenth of the
/// add-on's clip start (its clip end is always 100,000 times that), so a level finer than those wanted there has bars
/// under a tenth of its least width on the screen wherever it's drawn
const LEAST_HEIGHT: f64 = 1e-6;

/// A tick asked for: the world's text, the camera (map units from the anchor's point), how far the drone sees (map
/// units), the share of it the floor is drawn out to, how many of its cells the plain surface is to that, how the
/// levels are drawn (None: the map has none), the time, whether it's a flight's start, whether builds go to the
/// workers, and how long those made here may take (s) before what only betters a level waits
pub struct Ask<'a> {
    pub text: &'a str,
    pub camera: V3,
    pub view: f64,
    pub window: f64,
    pub cells: f64,
    pub look: Option<&'a Look>,
    pub now: f64,
    pub first: bool,
    pub workers: bool,
    pub budget: f64,
}

/// What a tick changes of what's drawn: the plain surface's mesh if it was built again, where it is now (its middle,
/// how many times bigger map units are than its own), and the levels'
#[derive(Debug, Default)]
pub struct Tick {
    pub plain: Option<Laid>,
    pub plain_place: (V3, f64),
    pub levels: Option<Drawn>,
}

/// Today as what's drawn is worked out from it, for a drone that sees so far (map units): no lower over the surface than
/// LEAST_HEIGHT. At height 0, a drone put exactly on a flat face (a new Blender file's Add Drone, Add Plane, Tile
/// Selected Object), the finest level wanted was some thousand levels down, a flight's start built every one of them,
/// the bars round the camera were cut ever smaller, and the memory ran out (found by the whole repo's review, 24 December
/// 2026).
fn seen(mut today: Today, sees: f64) -> Today {
    let (least, height) = (LEAST_HEIGHT * sees / today.world.rho, today.below.height);
    if height.abs() < least {
        today.below.height = least.copysign(height);
    }
    today
}

/// A map flown (see the module's notes)
pub struct Flown {
    pub map: Arc<Surface>,
    /// The map's number in the pool
    owner: u64,
    pub motion: Motion,
    kept: Arc<Kept>,
    pub levels: Levels,
    plain: Option<plain::Built>,
    /// The plain surface's last build on a worker failed: the next is made in the tick
    plain_failed: bool,
    world: Option<(String, i64, Arc<World>)>,
    /// The points the point below was asked for last, newest first, and what was found ([`crate::place`])
    pub(crate) kept_below: Vec<(V3, Today)>,
    wholes: Arc<Wholes>,
    frames: Option<frames::Levels>,
    /// How near the host's camera draws anything (map units: its clip start; 0 until the host says): the floor has no
    /// level finer than shows there ([`floor::Ask`]'s `near`)
    pub near: f64,
}

impl Flown {
    pub fn new(map: Arc<Surface>) -> Flown {
        Flown {
            map,
            owner: pool::owner(),
            motion: Motion::default(),
            kept: Arc::default(),
            levels: Levels::default(),
            plain: None,
            plain_failed: false,
            world: None,
            kept_below: Vec::new(),
            wholes: Arc::default(),
            frames: None,
            near: 0.0,
        }
    }

    /// The world of a text, the last one asked for kept (with its anchor's exact point and what the walks found of it)
    pub fn world(&mut self, text: &str) -> Result<(i64, Arc<World>), String> {
        if let Some((_, levels, world)) = self.world.as_ref().filter(|(kept, ..)| kept == text) {
            return Ok((*levels, world.clone()));
        }
        let (levels, world) = World::from_text(text, self.map.rho, self.map.k, &self.map.mesh)
            .ok_or_else(|| format!("a world the mesh can't make: {text}"))?;
        let world = Arc::new(world);
        self.world = Some((text.to_owned(), levels, world.clone()));
        Ok((levels, world))
    }

    /// The map's 3D frames' pieces, or none: what was drawn of others is gone, their builds dropped
    pub fn set_frames(&mut self, shape: Option<GiantShape>) {
        pool().forget_engine(self.owner, frames::LEVELS);
        pool().forget_engine(self.owner, frames::GIANTS);
        self.frames = shape.map(|shape| frames::Levels::new(Arc::new(shape)));
    }

    /// The frames' tick, after the map's own ([`Flown::tick`]), at the same camera
    pub fn frames_tick(
        &mut self,
        text: &str,
        camera: V3,
        look: &frames::Look,
        ask: &frames::Ask,
    ) -> Result<frames::Drawn, String> {
        let today = seen(self.today(text, camera)?, ask.sees);
        let Some(levels) = self.frames.as_mut() else { return Ok(frames::Drawn::default()) };
        let ground = OnSurface::new(&self.map, &self.kept, &self.wholes, &today, camera, ask.now)?;
        levels.tick(&ground, look, &mut self.motion, self.owner, ask)
    }

    pub fn tick(&mut self, ask: &Ask) -> Result<Tick, String> {
        let today = seen(self.today(ask.text, ask.camera)?, ask.view);
        let mut out = self.plain_tick(&today, ask)?;
        if let Some(look) = ask.look {
            let asked = floor::Ask {
                today: &today,
                camera: ask.camera,
                sight: ask.window * ask.view,
                near: self.near,
                look,
                now: ask.now,
                start: ask.first,
                workers: ask.workers,
                budget: ask.budget,
            };
            out.levels = Some(self.levels.tick(&self.map, &self.kept, &mut self.motion, self.owner, &asked)?);
        }
        Ok(out)
    }

    /// The plain surface: a build the workers finished taken in, another asked of them (made here with none, or none
    /// drawn yet) where it's due, and its place
    fn plain_tick(&mut self, today: &Today, ask: &Ask) -> Result<Tick, String> {
        let mut out = Tick::default();
        for done in pool().finished(self.owner, PLAIN) {
            let found =
                done.result.and_then(|b| b.downcast::<(Laid, plain::Built)>().map_err(|_| "not a surface".into()));
            match found {
                Ok(found) => (out.plain, self.plain) = (Some(found.0), Some(found.1)),
                Err(error) => {
                    eprintln!("Eternal Tide: the plain surface's build failed on a worker: {error}");
                    self.plain_failed = true;
                }
            }
        }
        let asked =
            plain::Ask { today: today.clone(), camera: ask.camera, window: ask.window * ask.view, cells: ask.cells };
        let shown = match &self.plain {
            Some(built) => Some(plain::due(&self.map, built, &asked, ask.view)?),
            None => None,
        };
        let key = (self.owner, PLAIN, 0);
        match shown {
            Some((false, middle, scale)) => out.plain_place = (middle, scale),
            Some((true, middle, scale)) if ask.workers && !self.plain_failed => {
                out.plain_place = (middle, scale);
                // (handed in again round the newest camera while it waits, left alone once it's under way)
                if !pool().running(key) {
                    let map = self.map.clone();
                    let work =
                        Box::new(move || Ok(Box::new(plain::build(&map, &asked)?) as Box<dyn std::any::Any + Send>));
                    let (Asked::Submitted | Asked::Running) = pool().submit(key, PLAIN_PRIORITY, work);
                }
            }
            _ => {
                pool().cancel(key);
                self.plain_failed = false;
                let (laid, built) = plain::build(&self.map, &asked)?;
                // (just built in this world: where it is, as is)
                out.plain_place = (built.center, 1.0);
                (out.plain, self.plain) = (Some(laid), Some(built));
            }
        }
        Ok(out)
    }

    /// The builds under way or waiting dropped (the map is gone, or starts over)
    pub fn forget(&self) {
        pool().forget(self.owner);
    }
}

impl Drop for Flown {
    fn drop(&mut self) {
        self.forget();
    }
}
