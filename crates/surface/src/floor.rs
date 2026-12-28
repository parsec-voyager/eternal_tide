//! A map's levels of design round the drone, for a host that draws each as a mesh of its own (Blender's
//! add-on): the engine's floor kept from tick to tick ([`SubFloor`]), its builds on the pool's
//! workers ([`crate::pool`]), and what each tick changes of what's drawn ([`Drawn`]) for the host to carry out: meshes
//! to write, colors to change, meshes to empty, where each level is now, the tint and the order they're pushed apart
//! in.
//!
//! At a flight's start with nothing drawn, or with no workers (a host with no window: a render, the tests), every
//! build is made here and now ([`Levels::here`]); in flight none is, but one whose last build on a worker failed.

use crate::laid::Laid;
use crate::pool::{Asked, Key, pool};
use crate::{Surface, Today};
use eternal_return_engine::bars::Tables;
use eternal_return_engine::below::Places;
use eternal_return_engine::cell_floor::{self, BuildAsk, BuildMap, Finished, Job, Ticked};
use eternal_return_engine::cells::Floor as Bars;
use eternal_return_engine::chart::V3;
use eternal_return_engine::giants::Tint;
use eternal_return_engine::levels::{Here, Levels as Kept};
use eternal_return_engine::motion::Motion;
use eternal_return_engine::records::Built;
use eternal_return_engine::settle::{self, Action, Decided};
use eternal_return_engine::smooth::Stop;
use eternal_return_engine::sub_floor;
use eternal_return_engine::sub_tick::{SubFloor, SubMap};
use eternal_return_engine::tick;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

/// The pool's name for these builds
pub const ENGINE: &str = "floor";

/// How a map's levels are drawn, its settings as the host has them now (the add-on's surface_substitution.py has their
/// defaults): pixels a unit across at a unit's distance, half a bar's width and its outline's share of it, how many of
/// a level's tiles it's drawn out to, how wide the finest level's bars are (px) and the band they fade in over
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub focal: f64,
    pub half_width: f64,
    pub outline: f64,
    pub radius: f64,
    pub min_bar_px: f64,
    pub fade: Vec<f64>,
}

/// A tick asked for: the world and the point below, the camera (map units), how far the levels are drawn at most and how
/// near anything is (map units: the camera's clip start; 0: from the drone's height on), the time, whether it's a
/// flight's start, whether builds go to the workers, and how long the builds made here may take (s) before those that
/// only better a level drawn already wait for the next tick
pub struct Ask<'a> {
    pub today: &'a Today,
    pub camera: V3,
    pub sight: f64,
    pub near: f64,
    pub look: &'a Look,
    pub now: f64,
    pub start: bool,
    pub workers: bool,
    pub budget: f64,
}

/// How many times lower than the drone will be a cells map's level is built for at most (the engine's
/// BuildAsk::held()), in the game (its --build-held=<n> asks for another) and in Blender.
///
/// A level's bars are in parts as fine as their distance from the camera asks, flat between their corners. Cut for
/// the drone where it is, the part under it is as far off the surface as a bar may be (the map's bar_flatness of the
/// height) and a bigger share of the height the lower the drone comes: 1 to 7% of it 64 times lower (the engine's
/// tests/held_builds.rs), past the map's own surface's PLAIN_BEHIND, where the bar is hidden by it or stands clear of
/// it. So a level is due again every 3 times lower, all of it built again for the little by the foot that changed,
/// and a dive at three heights a second is 3 times lower every third of a second: the triangles monkey's slow dive,
/// its builders 4 times slow, has all four at work and builds waiting from half a second in to its 15th loop, the
/// levels it draws at loops 6 to 12 from builds 8 to 14 loops old. One of those swapped for a newer is a jump, 1 to
/// 6% of the picture held still (TODO.md, "Pops where builds land late").
///
/// A build's camera is put down the drone's course instead, to where its point below comes to if it dives on as it
/// does, HELD times nearer the surface: the parts the drone comes near on its way are as fine as it wants them
/// there and the rest the same, outlined all along the way. Its record is due again by height only once the part
/// under the drone is cut for one much higher: on its course, HELD times lower; off it, when a build not held
/// would be. The first two tries (22 December 2026) put the camera over where the drone was half a second on: the
/// dive glides forward a quarter of its height for each height down, ten loops lower the drone was 40 of its
/// heights from that point, and the Mac's dives jumped no less for them.
///
/// Measured in the cloud, the same dive: 34 builds for 47, held still at eight moments of loops 8 to 13 the largest
/// change from one build swapped 0.2 to 1.8% of the picture for 0.6 to 6%, the floor's triangles the same within a
/// tenth either way. Where the course comes down is guessed straight from the point below's speed and the descent:
/// over a body the drone is higher over than it's round (the dive's first loops) the guess is 6 to 9% of the height
/// off, and such a build serves 5 loops, not 10. Not flown on the Mac yet.
pub const HELD: f64 = 1024.0;

/// What a tick changed of what's drawn, by level: the levels no longer drawn, let go first; the meshes to write (None:
/// nothing of the level is in sight, so nothing's drawn), each showing so much of its colors, the levels whose colors
/// alone change; where each one drawn is now (its middle, how many times bigger map units are than when it was built),
/// the giant level's bar the drone is in, and the levels finest first, as they're pushed apart
#[derive(Debug, Default)]
pub struct Drawn {
    pub written: Vec<(i64, f64, Option<Laid>)>,
    pub recolored: Vec<(i64, f64)>,
    pub freed: Vec<i64>,
    pub places: Vec<(i64, V3, f64)>,
    pub tint: Tint,
    pub pushed: Vec<i64>,
}

impl Drawn {
    /// A level let go, what this tick wrote of it too (a build that lands in the tick the drone leaves its level
    /// behind)
    fn free(&mut self, d: i64) {
        self.written.retain(|(e, ..)| *e != d);
        self.recolored.retain(|(e, _)| *e != d);
        self.freed.push(d);
    }
}

/// A map's levels from tick to tick
#[derive(Default)]
pub struct Levels {
    floor: SubFloor,
    /// The builds finished and not written yet, by level (their records are the floor's)
    ready: BTreeMap<i64, Laid>,
    /// The levels whose last build on a worker failed: the next is made in the tick
    failed: BTreeSet<i64>,
}

/// The time on the host's clock while a build is made on a worker: what the tick's was, and the time since
#[derive(Debug, Clone, Copy)]
pub struct Clock {
    now: f64,
    then: Instant,
}

impl Clock {
    pub fn at(now: f64) -> Clock {
        Clock { now, then: Instant::now() }
    }

    pub fn now(&self) -> f64 {
        self.now + self.then.elapsed().as_secs_f64()
    }
}

/// A level built: its bars laid out as a mesh, and its record
fn build(map: &Surface, kept: &Kept, today: &Today, ask: &BuildAsk, clock: Clock) -> Result<(Laid, Built), String> {
    let chart = map.chart();
    let (bars, built): (Bars, Built) = if let Some(floor) = &map.rule_floor {
        let of = map.levels_map(&chart).ok_or("a rule's floor with no levels")?;
        let at =
            sub_floor::BuildMap { levels: &of, twist: &map.twist, drawing: &floor.drawing, constants: &map.constants };
        let here = Here { text: &today.text, world: &today.world, levels: today.levels };
        map.asked(|| sub_floor::build(&at, kept, &here, &today.below, ask, clock.now()))
    } else {
        let outlined: Vec<_> = map.outlined.iter().map(|bars| bars.borrowed()).collect();
        let cores: Option<Vec<_>> = map.cores.as_ref().map(|cores| cores.iter().map(|b| b.borrowed()).collect());
        let tables = Tables {
            kinds: &map.kinds,
            rots: map.orient.len() / 8,
            orient: &map.orient,
            middles: &map.middles,
            radii: &map.radii,
        };
        let at = BuildMap {
            mesh: &map.mesh,
            chart: &chart,
            search: &map.search,
            sigma: &map.sigma,
            sigma_hi: &map.sigma_hi,
            twist: &map.twist,
            tables: &tables,
            outlined: &outlined,
            cores: cores.as_deref(),
            constants: &map.constants,
        };
        map.asked(|| cell_floor::build(&at, &today.world, today.levels, map.k, ask))
    }
    .map_err(|e| format!("{e:?}"))?;
    let looks: Vec<u32> = bars.codes.iter().map(|&code| code as u32).collect();
    Ok((Laid::new(bars.corners, &bars.sizes, &looks, true)?, built))
}

/// What a tick's question needs of the map and the world, a cells map's or a rule's
enum View<'a> {
    Cells(cell_floor::Map<'a>),
    Rule(SubMap<'a>),
}

impl Levels {
    /// How many levels are drawn and how many builds wait to be written
    pub fn counts(&self) -> (usize, usize) {
        self.floor.floor.records.counts()
    }

    /// How far a level drawn says it holds what's to be seen of it, round its middle, in the units it was built in
    /// ([`Drawn::places`] has both)
    pub fn window(&self, d: i64) -> Option<f64> {
        self.floor.floor.records.window(d)
    }

    /// A tick: what's finished taken in, the levels wanted where the drone is now, those due asked of the workers (or
    /// built here), and what's to change of what's drawn. `owner`: the map's number in the pool. The motion is the
    /// map's, shared with its 3D frames.
    pub fn tick(
        &mut self,
        map: &Arc<Surface>,
        kept: &Arc<Kept>,
        motion: &mut Motion,
        owner: u64,
        ask: &Ask,
    ) -> Result<Drawn, String> {
        let chart = map.chart();
        let of = map.levels_map(&chart);
        let (today, below, look) = (ask.today, &ask.today.below, ask.look);
        let view = match map.rule_floor.as_ref().zip(of.as_ref()) {
            Some((floor, of)) => View::Rule(SubMap {
                map: of,
                rule: floor.rule,
                here: Here { text: &today.text, world: &today.world, levels: today.levels },
                below,
                bars: &floor.inside,
                box_corner: map.constants.box_corner,
            }),
            None => View::Cells(cell_floor::Map {
                text: &today.text,
                world: &today.world,
                levels: today.levels,
                k: map.k,
                mesh: &map.mesh,
                chart: &chart,
                corner_edges: &map.corner_edges,
                motif: &map.motif,
                face: below.face,
                sides: map.mesh.sides(below.face),
                sigma: map.sigma[below.face],
                base: (&below.base.0, &below.base.1),
                d: below.d,
                height: below.height,
                foot: below.foot,
            }),
        };
        let settings = tick::Settings {
            focal: look.focal,
            bar: 2.0 * look.half_width,
            outline: look.outline,
            radius: look.radius,
            min_bar_px: look.min_bar_px,
            sight: ask.sight,
            near: ask.near,
            fade: look.fade.clone(),
            fade_grain: map.fade_grain,
            fade_steps: map.fade_steps,
        };
        let finished = self.take_finished(owner);
        let ticked = {
            let floor = &mut self.floor;
            // (asked again if a smooth chart's trees lacked something: nothing has changed then)
            map.asked(|| {
                let (settings, finished) = (settings.clone(), finished.clone());
                match &view {
                    View::Rule(at) => floor.tick(
                        motion,
                        at,
                        kept,
                        ask.camera,
                        settings,
                        &map.tunables,
                        ask.now,
                        ask.now,
                        ask.start,
                        ask.workers,
                        finished,
                    ),
                    View::Cells(at) => floor.floor.tick(
                        motion,
                        at,
                        ask.camera,
                        settings,
                        &map.tunables,
                        ask.now,
                        ask.now,
                        ask.start,
                        ask.workers,
                        finished,
                    ),
                }
            })
            .map_err(|e| format!("{e:?}"))?
        };
        let mut drawn = Drawn::default();
        let (wanted, covered) = match ticked {
            Ticked::Flight(decided) => self.carry_out(map, kept, &view, owner, ask, decided, &mut drawn)?,
            Ticked::Start => self.here(map, kept, &view, owner, ask, &settings, &mut drawn)?,
        };
        let floor = &mut self.floor;
        let done = map
            .asked(|| match &view {
                View::Rule(at) => floor.finish(at, kept, &wanted, covered),
                View::Cells(at) => floor.floor.finish(at, &wanted, covered),
            })
            .map_err(|e| format!("{e:?}"))?;
        (drawn.places, drawn.tint, drawn.pushed) = (done.places, done.tint, done.pushed);
        Ok(drawn)
    }

    /// The workers' builds finished since the last tick, as the floor takes them in
    fn take_finished(&mut self, owner: u64) -> Vec<Finished> {
        let mut out = Vec::new();
        for done in pool().finished(owner, ENGINE) {
            let d = done.key.2;
            match done.result.and_then(|b| b.downcast::<(String, Laid, Built)>().map_err(|_| "not a level".into())) {
                Ok(found) => {
                    let (world, laid, built) = *found;
                    self.ready.insert(d, laid);
                    out.push(Finished::Built { d, world: world.into(), built: Box::new(built), ran: Some(done.ran) });
                }
                Err(error) => {
                    eprintln!("Eternal Tide: level {d}'s build failed on a worker: {error}");
                    self.failed.insert(d);
                    out.push(Finished::Failed { d });
                }
            }
        }
        out
    }

    /// A level's build written: what's drawn of it from now on
    fn write(&mut self, d: i64, shown: f64, drawn: &mut Drawn) {
        if let Some(laid) = self.ready.remove(&d) {
            drawn.recolored.retain(|(e, _)| *e != d);
            drawn.written.retain(|(e, _, _)| *e != d);
            drawn.written.push((d, shown, (!laid.looks.is_empty()).then_some(laid)));
        }
    }

    /// The tick's decisions in flight carried out, in their order
    #[allow(clippy::too_many_arguments)]
    fn carry_out(
        &mut self,
        map: &Arc<Surface>,
        kept: &Arc<Kept>,
        view: &View,
        owner: u64,
        ask: &Ask,
        decided: Decided,
        drawn: &mut Drawn,
    ) -> Result<(Vec<(i64, f64, bool)>, bool), String> {
        for action in &decided.actions {
            match *action {
                Action::Write { d, shown } => self.write(d, shown, drawn),
                Action::Drop { d } => {
                    self.ready.remove(&d);
                }
                Action::Recolor { d, shown } => {
                    drawn.recolored.retain(|(e, _)| *e != d);
                    drawn.recolored.push((d, shown));
                }
                Action::Free { d } => drawn.free(d),
                Action::Cancel { d } => pool().cancel((owner, ENGINE, d)),
                Action::Ask { d, shown, .. } if self.failed.contains(&d) => {
                    if let Some(at) = self.floor.floor.build_ask(action) {
                        self.build_here(map, kept, view, owner, ask, &at, shown, drawn)?;
                    }
                }
                Action::Ask { .. } => self.ask_workers(map, kept, owner, ask, action),
            }
        }
        Ok((decided.wanted, decided.covered))
    }

    /// A build asked of the workers. One of the level's still waiting is only rated again while it's about the same
    /// build: in the same world, coarse if this one is, its middle within `fresh` of its reach of the new one. Handed
    /// in anew otherwise: waiting behind others in a fast glide, builds asked round where the drone had been were short
    /// of it when drawn.
    fn ask_workers(&mut self, map: &Arc<Surface>, kept: &Arc<Kept>, owner: u64, ask: &Ask, action: &Action) {
        let floor = &mut self.floor.floor;
        // (a cells map's level is built to hold as the drone dives on; a substitution map's isn't, as in the game: not
        // measured yet)
        let held = if map.rule_floor.is_some() { 1.0 } else { HELD };
        let (Action::Ask { d, coarse, priority, urgent, center, reach, .. }, Some(at)) =
            (action, floor.build_ask_held(action, held))
        else {
            return;
        };
        let (d, key): (i64, Key) = (*d, (owner, ENGINE, *d));
        let same = floor.jobs.iter().any(|(e, job)| {
            let apart = (0..3).map(|a| (job.center[a] - center[a]).powi(2)).sum::<f64>().sqrt();
            *e == d && job.world == ask.today.text && (job.coarse || !coarse) && apart < map.fresh * reach
        });
        if same && pool().rate(key, *priority) {
            floor.rerated(d, *priority, *urgent);
            return;
        }
        let (its_map, its_kept, today, clock) = (map.clone(), kept.clone(), ask.today.clone(), Clock::at(ask.now));
        let work = Box::new(move || {
            let (laid, built) = build(&its_map, &its_kept, &today, &at, clock)?;
            Ok(Box::new((today.text, laid, built)) as Box<dyn std::any::Any + Send>)
        });
        match pool().submit(key, *priority, work) {
            Asked::Submitted => floor.submitted(
                d,
                Job {
                    asked: ask.now,
                    priority: *priority,
                    center: *center,
                    world: ask.today.text.clone(),
                    coarse: *coarse,
                    urgent: *urgent,
                },
            ),
            // (left to finish: the level is asked for again once it's in, if it won't do)
            Asked::Running => {}
        }
    }

    /// A level built here and now, and drawn
    #[allow(clippy::too_many_arguments)]
    fn build_here(
        &mut self,
        map: &Arc<Surface>,
        kept: &Arc<Kept>,
        view: &View,
        owner: u64,
        ask: &Ask,
        at: &BuildAsk,
        shown: f64,
        drawn: &mut Drawn,
    ) -> Result<(), String> {
        let d = at.d;
        pool().cancel((owner, ENGINE, d));
        self.failed.remove(&d);
        self.floor.floor.forget_job(d);
        if let View::Rule(of) = view {
            self.floor.want(of, kept, d, at.coarse, at.center, at.reach, ask.now);
        }
        let (laid, built) = build(map, kept, ask.today, at, Clock::at(ask.now))?;
        self.ready.insert(d, laid);
        self.floor.floor.records.set_ready(d, ask.today.text.as_str(), built);
        self.floor.floor.records.write(d, shown);
        self.write(d, shown, drawn);
        Ok(())
    }

    /// The tick's writes and builds all here and now, by the rules of one in flight (settle::decide()): asked again
    /// after each round of builds until none is due. The coarse levels first and one at a time, finest first: whether
    /// one's bar holds the whole view, so that no coarser one is wanted, is only known once it's built. Then the rest.
    #[allow(clippy::too_many_arguments)]
    fn here(
        &mut self,
        map: &Arc<Surface>,
        kept: &Arc<Kept>,
        view: &View,
        owner: u64,
        ask: &Ask,
        settings: &tick::Settings,
        drawn: &mut Drawn,
    ) -> Result<(Vec<(i64, f64, bool)>, bool), String> {
        let (Some(m), Some(drawable)) = (self.floor.measured().cloned(), self.floor.drawable()) else {
            return Err("a tick not measured".into());
        };
        let levels = drawable..=m.finest;
        let tick = settle::Tick {
            height: m.height,
            foot: m.foot,
            foot_soon: m.foot,
            camera_soon: m.camera_soon,
            // (a build made here lands where the drone is: nothing flown, nothing waited for, no climb to build ahead
            // of)
            velocity: [0.0; 3],
            speed: 0.0,
            flown: 0.0,
            floor_wait: 0.0,
            descent: 0.0,
            sight: m.sight,
            sight_ahead: m.sight,
            px0: m.px0,
            finest: m.finest,
            plain: m.plain,
            drawable,
            first_level: drawable,
            shrink: levels.clone().map(|d| m.shrink(d)).collect(),
            across: levels.clone().map(|d| m.across(d)).collect(),
            outline_within: levels.map(|d| m.outline_within(d)).collect(),
            fade: settings.fade.clone(),
            min_bar_px: settings.min_bar_px,
            cost_coarse: 1.0,
            cost_plain: 1.0,
        };
        let (chart, today) = (map.chart(), ask.today);
        let tunables = settle::Tunables { write_faces: i64::MAX, ..map.tunables };
        let began = Instant::now();
        let mut built = BTreeSet::new();
        // Each world placed once, whatever the rounds
        let mut places = Places::default();
        loop {
            let jobs: Vec<i64> = self.floor.floor.jobs.iter().map(|(d, _)| *d).collect();
            let records = &self.floor.floor.records;
            let decided = map
                .asked(|| {
                    let k = if map.rule_floor.is_some() { 2 } else { map.k };
                    records.decide(
                        &mut places,
                        &map.mesh,
                        &chart,
                        k,
                        &today.text,
                        &today.world,
                        &tick,
                        &tunables,
                        &jobs,
                    )
                })
                .map_err(|e| format!("{e:?}"))?;
            let asks = |coarse: bool| {
                let (built, late) = (&built, began.elapsed().as_secs_f64() > ask.budget);
                decided.actions.iter().filter_map(move |action| match *action {
                    // (the finest level's build ahead of its fade is the workers')
                    Action::Ask { d, shown, coarse: c, center, reach, .. }
                        if c == coarse
                            && shown > 0.0
                            && !built.contains(&d)
                            && !(late && !coarse && records.is_drawn(d)) =>
                    {
                        Some((d, shown, coarse, center, reach))
                    }
                    _ => None,
                })
            };
            let next = asks(true).next().or_else(|| asks(false).next());
            for action in &decided.actions {
                match *action {
                    Action::Write { d, shown } => {
                        self.floor.floor.records.write(d, shown);
                        self.write(d, shown, drawn);
                    }
                    Action::Drop { d } => {
                        self.floor.floor.records.forget_ready(d);
                        self.ready.remove(&d);
                    }
                    Action::Recolor { d, shown } => {
                        self.floor.floor.records.recolor(d, shown);
                        match drawn.written.iter_mut().find(|(e, _, _)| *e == d) {
                            Some(written) => written.1 = shown,
                            None => {
                                drawn.recolored.retain(|(e, _)| *e != d);
                                drawn.recolored.push((d, shown));
                            }
                        }
                    }
                    // (which levels go is known once the last is built)
                    Action::Free { d } if next.is_none() => {
                        self.floor.floor.records.forget_drawn(d);
                        drawn.free(d);
                    }
                    Action::Cancel { d } if next.is_none() => {
                        self.floor.floor.forget_job(d);
                        pool().cancel((owner, ENGINE, d));
                    }
                    _ => {}
                }
            }
            let Some((d, shown, coarse, center, reach)) = next else {
                return Ok((decided.wanted, decided.covered));
            };
            built.insert(d);
            let at = BuildAsk {
                d,
                coarse,
                center,
                reach,
                height: m.height,
                foot: m.foot,
                camera: m.camera_soon,
                outline_within: m.outline_within(d),
                seen: m.seen(),
                held: None,
            };
            self.build_here(map, kept, view, owner, ask, &at, shown, drawn)?;
        }
    }
}

/// (what a map's worker threads and its host's own both read)
const _: fn() = || {
    fn shared<T: Send + Sync>() {}
    shared::<Surface>();
    shared::<Today>();
    shared::<Stop>();
};
