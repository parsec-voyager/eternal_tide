//! What a surface map's 3D frames stand on ([`Ground`]): its cells' lattice, or a
//! substitution rule's tiles' corners and edges, where the drone is now.

use crate::floor::Clock;
use crate::frames::{Ground, Stand, Work};
use crate::{Surface, Today};
use dashu::integer::IBig;
use eternal_return_engine::below::{World, below_from};
use eternal_return_engine::chart::V3;
use eternal_return_engine::levels::{Here, Levels as Kept};
use eternal_return_engine::mesh::Whole;
use eternal_return_engine::mesh_giants::{self, GiantShape};
use eternal_return_engine::mesh_pieces::{self, Pieces};
use eternal_return_engine::own_reach::Seen;
use eternal_return_engine::sphere_pieces::GLOBAL_POINTS;
use eternal_return_engine::tick::Pinched;
use eternal_return_engine::{sub_giants, sub_pieces};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// How far the coarsest level of frames is built at most, in its cells, when it isn't kept whole: its pieces grow as
/// the square of this
pub(crate) const FIRST_REACH: f64 = 32.0;

/// The whole lattices of a map's coarse levels, small enough to be kept whole, each made once
#[derive(Default)]
pub struct Wholes(Mutex<BTreeMap<i64, Arc<Whole>>>);

impl Wholes {
    /// A level's (None: it's too big to be kept whole)
    fn of(&self, map: &Surface, level: i64) -> Result<Option<Arc<Whole>>, String> {
        let m = IBig::from(map.k).pow(level.max(0) as usize);
        if !mesh_pieces::is_whole(&map.mesh, &m, GLOBAL_POINTS) {
            return Ok(None);
        }
        let kept = || self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(found) = kept().get(&level) {
            return Ok(Some(found.clone()));
        }
        // (made unlocked: two that want it at once each make it)
        let chart = map.chart();
        let made =
            map.asked(|| map.mesh.whole(&chart, &m)).map_err(|e| format!("level {level}'s whole lattice: {e:?}"))?;
        Ok(Some(kept().entry(level).or_insert(Arc::new(made)).clone()))
    }
}

/// A surface map's ground: the map, what's kept of it between builds, the world and the point below today, the camera,
/// and the time
pub struct OnSurface {
    map: Arc<Surface>,
    kept: Arc<Kept>,
    wholes: Arc<Wholes>,
    today: Today,
    camera: V3,
    clock: Clock,
    stand: Stand,
    /// The size (map units) of the cells of the world's own level where the drone is (a rule's: of the edge of the face
    /// it's over), and of the edge of the anchor's face
    unit: f64,
    anchor: f64,
    /// How pinched the surface is there
    pinched: Pinched,
}

impl OnSurface {
    pub fn new(
        map: &Arc<Surface>,
        kept: &Arc<Kept>,
        wholes: &Arc<Wholes>,
        today: &Today,
        camera: V3,
        now: f64,
    ) -> Result<OnSurface, String> {
        let (chart, world) = (map.chart(), &today.world);
        let edge = |face: usize| map.asked(|| chart.edge_size(face)).map_err(|e| format!("a face's size: {e:?}"));
        let (unit, anchor) = if map.rule_floor.is_some() {
            (edge(today.below.face)?, edge(world.face)?)
        } else {
            // Not at the anchor, but where a face folds flat under the drone: a mesh's faces differ in size, and next
            // to an extraordinary corner a level's cells shrink by the corner's own ratio. On a Suzanne map the
            // anchor's cells were 5 times the size of those under the drone, and a recenter, moving it, changed the
            // finest levels by up to three.
            let here = map.level_cell(today)?;
            let sized = |cell: f64| cell > 0.0 && cell.is_finite();
            (if sized(here) { here } else { map.cell_at(world, world.face, &world.u, &world.v)? }, f64::NAN)
        };
        Ok(OnSurface {
            stand: Stand { text: today.text.clone(), levels: today.levels, world: Some(world.clone()) },
            map: map.clone(),
            kept: kept.clone(),
            wholes: wholes.clone(),
            today: today.clone(),
            camera,
            clock: Clock::at(now),
            unit,
            anchor,
            pinched: map.pinched(world, today.levels, &today.below),
        })
    }

    /// The world and the point below it was made for
    pub fn today(&self) -> &Today {
        &self.today
    }

    /// A level's cells (map units), those of the world's own level (or a rule's face's edge) unit across
    fn size(&self, unit: f64, level: i64) -> f64 {
        match &self.map.rule_floor {
            Some(floor) => {
                let (rho, levels) = (self.today.world.rho, self.today.levels);
                self.map.rule_cell(floor.rule, &self.pinched, rho, unit, levels, level)
            }
            None => unit * (self.map.k as f64).powf((self.today.levels - level) as f64),
        }
    }
}

impl Ground for OnSurface {
    fn stand(&self) -> &Stand {
        &self.stand
    }

    fn camera(&self) -> V3 {
        self.camera
    }

    fn over(&self) -> V3 {
        self.camera
    }

    /// The point of the surface below the camera, not the camera itself: the faces turn by up to 33 degrees at their
    /// folds, and over a fold the camera's offset from a level's middle along the surface there was a share of its
    /// height, many of a fine level's cells, so those levels were built again every tick
    fn foot(&self) -> V3 {
        self.today.below.foot.map(|x| self.today.world.rho * x)
    }

    fn height(&self) -> f64 {
        (self.today.below.height.abs() * self.today.world.rho).max(1e-300)
    }

    fn ratio(&self) -> f64 {
        self.map.rule_floor.as_ref().map_or(self.map.k as f64, |floor| floor.rule.loop_factor)
    }

    /// A cells map's every level; a rule's, those at least so many times finer than the last (Penrose's every other
    /// one: on every level they were dense)
    fn step(&self) -> i64 {
        self.map.rule_floor.as_ref().map_or(1, |floor| sub_pieces::level_step(floor.rule))
    }

    fn unit(&self) -> i64 {
        match &self.map.rule_floor {
            Some(floor) => {
                let octaves = self.today.levels as f64 * std::f64::consts::LN_2;
                let level = ((self.today.world.rho * self.anchor).ln() + octaves) / floor.rule.log_loop;
                (level.floor() as i64).max(0)
            }
            None => self.today.levels,
        }
    }

    fn sizes(&self, levels: &[i64]) -> Vec<f64> {
        levels.iter().map(|&level| self.size(self.unit, level)).collect()
    }

    /// Whole while its points are few (it's built once, and stays as the drone moves); else out to the next power of 2
    /// of the cells wanted (so it's rarely built again for a new radius), at most FIRST_REACH
    fn first_radius(&self, level: i64, build: f64, wanted: f64) -> f64 {
        let (map, levels) = (&self.map, self.today.levels);
        if let Some(floor) = &map.rule_floor {
            return sub_pieces::first_radius(floor.rule, levels, map.mesh.len(), level, build, wanted, FIRST_REACH);
        }
        if mesh_pieces::is_whole(&map.mesh, &IBig::from(map.k).pow(level.max(0) as usize), GLOBAL_POINTS) {
            return f64::INFINITY;
        }
        if !(wanted > build) {
            return build;
        }
        2f64.powf(wanted.min(2f64.powi(30)).log2().ceil()).min(FIRST_REACH.max(build))
    }

    fn place(&self, then: &Stand) -> Option<(V3, f64)> {
        let (levels, world) = match &then.world {
            Some(world) => (then.levels, world.clone()),
            None => {
                let (levels, world) = World::from_text(&then.text, self.map.rho, self.map.k, &self.map.mesh)?;
                (levels, Arc::new(world))
            }
        };
        self.map.place(&self.today.world, self.today.levels, &world, levels).ok()
    }

    /// A smooth map's, or a rule's: tens of ms a level there. A flat-faced cells map's are a ms or two, and in a dive
    /// at a plane, some 46 a second, waiting on the workers beside the giant levels' left the finest level missing in
    /// 31% of the frames, against 3.5% built in the tick.
    fn levels_apart(&self) -> bool {
        self.map.rule_floor.is_some() || self.map.smooth.is_some()
    }

    fn giants_apart(&self) -> bool {
        true
    }

    fn level(&self, shape: &Arc<GiantShape>, level: i64, ahead: V3, radius: f64, seen: Seen) -> Work<Pieces> {
        let (map, kept, wholes) = (self.map.clone(), self.kept.clone(), self.wholes.clone());
        let (today, camera, clock, shape) = (self.today.clone(), self.camera, self.clock, shape.clone());
        let moved = ahead.iter().any(|&x| x != 0.0);
        let cell = sub_pieces::window_cell(self.size(self.anchor, level), self.size(self.unit, level));
        if map.rule_floor.is_some() {
            // (the kept levels told of the need before the build is queued: a cut of the level is as wide as the builds
            // lately asking for it want. Round the foot moved as far: the point below there is the build's to find)
            let foot = self.foot();
            let here = Here { text: &today.text, world: &today.world, levels: today.levels };
            let near = [0, 1, 2].map(|k| foot[k] + ahead[k]);
            sub_pieces::want(&kept, &here, level, near, radius, cell, clock.now());
        }
        Box::new(move || {
            let (chart, world) = (map.chart(), &today.world);
            let told = |e| format!("{e:?}");
            // The point below where the level is built round, walked to from the drone's
            let found = if moved {
                let at = [0, 1, 2].map(|k| camera[k] + ahead[k]);
                let from = (today.below.face, today.below.base.0.clone(), today.below.base.1.clone());
                let walk = || below_from(&map.mesh, &chart, &map.search, world, at, from.clone());
                map.asked(walk).map_err(told)?
            } else {
                today.below.clone()
            };
            if let Some(floor) = &map.rule_floor {
                let of = map.levels_map(&chart).ok_or("a rule's frames with no levels")?;
                let lattice = floor.lattice.as_ref().ok_or("a rule's frames with no lattice")?;
                let here = Here { text: &today.text, world, levels: today.levels };
                let foot = found.foot.map(|x| world.rho * x);
                let (solids, posts, beams) = (&shape.solids, shape.posts, shape.beams);
                let side = map.tile_side(world, today.levels, &found, level).map_err(told)?.unwrap_or(cell);
                let build = || {
                    let now = clock.now();
                    sub_pieces::build(
                        &of, lattice, &kept, &here, solids, posts, beams, level, foot, radius, cell, side, now,
                    )
                };
                return map.asked(build).map(|built| built.pieces).map_err(told);
            }
            let round = mesh_pieces::lattice_point(&map.mesh, &found, today.levels, map.k, level)
                .ok_or("no lattice point below the drone")?;
            let whole = wholes.of(&map, level)?;
            let build = || {
                mesh_pieces::build(
                    &map.mesh,
                    &chart,
                    Some(&map.search),
                    world,
                    today.levels,
                    map.k,
                    level,
                    &round,
                    radius,
                    &shape.solids,
                    shape.posts,
                    shape.beams,
                    whole.as_deref(),
                    Some(&seen),
                )
            };
            map.asked(build).map_err(told)
        })
    }

    fn giants(
        &self,
        shape: &Arc<GiantShape>,
        windows: Vec<(i64, f64, f64)>,
        view: f64,
    ) -> Work<Vec<mesh_giants::Level>> {
        let (map, kept, wholes) = (self.map.clone(), self.kept.clone(), self.wholes.clone());
        let (today, camera, h, shape) = (self.today.clone(), self.camera, self.height(), shape.clone());
        Box::new(move || {
            let (chart, world) = (map.chart(), &today.world);
            let told = |e| format!("{e:?}");
            if let Some(floor) = &map.rule_floor {
                let of = map.levels_map(&chart).ok_or("a rule's frames with no levels")?;
                let lattice = floor.lattice.as_ref().ok_or("a rule's frames with no lattice")?;
                let here = Here { text: &today.text, world, levels: today.levels };
                let ask = sub_giants::Ask { windows: &windows, camera, h, view };
                let found = map
                    .asked(|| sub_giants::build(&of, lattice, &kept, &here, &today.below, &shape, &ask))
                    .map_err(told)?;
                return Ok(found.into_iter().map(|giant| giant.level).collect());
            }
            let here = mesh_giants::Here {
                mesh: &map.mesh,
                chart: &chart,
                search: Some(&map.search),
                world,
                levels: today.levels,
                k: map.k,
                below: &today.below,
                camera,
                h,
                view,
            };
            // (a level at a time: a smooth chart's asking for more of itself makes the call again, and with every level
            // in one, those done were worked out again each time, half of the triangle monkey's builds' time)
            let mut found = Vec::with_capacity(windows.len());
            for window in windows {
                let whole = wholes.of(&map, window.0)?;
                let kept_whole = |_level: i64| whole.clone();
                found.extend(map.asked(|| mesh_giants::build(&here, &shape, &[window], &kept_whole)).map_err(told)?);
            }
            Ok(found)
        })
    }
}
