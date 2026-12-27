//! A cells map's floor kept by the engine from tick to tick, for maps whose levels are cells. It keeps the drone's
//! motion, the levels drawn and the finished builds still to write (Records), the giant levels' answers and tint
//! (Giants), and the builds asked of the host's workers (Job). A tick (tick()): the point below's velocity, the builds
//! finished since (collected), the tick measured (tick::measure()), the giant levels' edge, and in flight the decisions
//! (settle::decide()), which it carries out on its own records and hands the host to carry out on its objects and
//! workers. At a start, or with no workers, the host builds here and now and tells the records what it wrote. Then
//! finish(): where each level wanted is placed, the tint, and the order the levels are pushed apart in.

use crate::below::{Places, World, WorldText};
use crate::chart::{Chart, V3};
use crate::giants::{Giants, Here, Tint};
use crate::inside::CellMotif;
use crate::mesh::Mesh;
use crate::motion::Motion;
use crate::numbers::Small;
use crate::own_reach::Seen;
use crate::records::{Built, Records};
use crate::settle::{self, Action, Tunables};
use crate::smooth::Stop;
use crate::tick::{Measured, Settings, Shrink, Under, drone, measure};
use dashu::integer::IBig;
use std::collections::BTreeMap;

/// A floor build's cost guessed before one is measured (s): the floor's own, not the motion's for every engine
pub const COST_FIRST: f64 = 0.02;

/// A build asked of the host's workers: when (s), at what priority, round where (map units then), for which world
/// (its text), coarse or not, and whether it's wanted by the time it can land
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub asked: f64,
    pub priority: f64,
    pub center: V3,
    pub world: String,
    pub coarse: bool,
    pub urgent: bool,
}

/// A build the host's workers finished since the last tick: built (its world's text, its record, and how long it ran,
/// if known), or failed
#[derive(Debug, Clone)]
pub enum Finished {
    Built { d: i64, world: WorldText, built: Box<Built>, ran: Option<f64> },
    Failed { d: i64 },
}

/// The map's world today and the point below: its text, World, levels (k x k a level), mesh and chart, each mesh
/// vertex's tile edge (the host's, a map's constant) and motif; the face below (its sides and sigma), the base (I, J)
/// and d there, the drone's height and foot (the mesh's units)
pub struct Map<'a> {
    pub text: &'a str,
    pub world: &'a World,
    pub levels: i64,
    pub k: i64,
    pub mesh: &'a Mesh,
    pub chart: &'a Chart<'a>,
    pub corner_edges: &'a [f64],
    pub motif: &'a CellMotif,
    pub face: usize,
    pub sides: usize,
    pub sigma: f64,
    pub base: (&'a IBig, &'a IBig),
    pub d: [f64; 2],
    pub height: f64,
    pub foot: V3,
}

impl Map<'_> {
    fn under(&self) -> Under<'_> {
        Under { face: self.face, base: self.base, d: self.d, height: self.height, foot: self.foot }
    }

    fn here<'b>(&'b self, foot: V3, sight: f64) -> Here<'b> {
        Here {
            text: self.text,
            world: self.world,
            levels: self.levels,
            k: self.k,
            mesh: self.mesh,
            chart: self.chart,
            face: self.face,
            sides: self.sides,
            sigma: self.sigma,
            base: self.base,
            d: self.d,
            foot,
            sight,
            motif: self.motif,
        }
    }
}

/// What a tick did: at a start (or with no workers: start), nothing decided, the host builds here and now; else the
/// decisions (the host carries out the actions on its objects and workers: they're already done to the records)
#[derive(Debug, Clone)]
pub enum Ticked {
    Start,
    Flight(settle::Decided),
}

/// What finish() hands the host: each level wanted that has an object, placed (its middle in today's map, how much
/// bigger map units are than when it was built), the tint (the giant level and piece the drone is in, or None), and
/// the levels with objects, finest first (pushed apart in that order)
#[derive(Debug, Clone)]
pub struct Finish {
    pub places: Vec<(i64, V3, f64)>,
    pub tint: Tint,
    pub pushed: Vec<i64>,
}

/// A cells map's floor, kept from tick to tick (its motion is the map's, shared with its 3D frames: passed to each
/// tick)
#[derive(Debug, Default)]
pub struct CellFloor {
    pub records: Records,
    /// The builds under way, in the order they were first asked for (settle::decide() cancels in that order)
    pub jobs: Vec<(i64, Job)>,
    pub(crate) giants: Giants,
    pub(crate) places: Places,
    /// The last tick's foot, sight and coarsest level drawn (finish() works from them)
    pub(crate) last: Option<(V3, f64, i64)>,
    /// The last tick's measures (a host's builds are asked from them: build_ask())
    pub(crate) measured: Option<Measured<'static>>,
    /// How far down the drone dives in a build's wait, as the last tick had it (settle::Levels::sinking(): build_ask())
    pub(crate) sinking: f64,
    /// The levels drawn whose build doesn't reach the point below, as the last tick had it (settle::Levels::absent())
    absent: Vec<i64>,
}

/// What a tick hands settle::decide(): the tick measured, the drone's velocity and how far it flies in a build's wait,
/// the map's descent and what a build costs (learned: Motion), over the levels from `drawable` to the finest. The same
/// for a cells map's floor and a substitution map's ([`crate::sub_tick`]).
pub(crate) fn settle_tick(
    m: &Measured,
    settings: &Settings,
    motion: &Motion,
    velocity: V3,
    flown: f64,
    floor_wait: f64,
    drawable: i64,
) -> settle::Tick {
    let levels = drawable..=m.finest + settle::AHEAD_LEVELS;
    let cost = |kind: &str| motion.costs.guess(kind, 1.0, COST_FIRST);
    settle::Tick {
        height: m.height,
        foot: m.foot,
        foot_soon: m.foot_soon,
        camera_soon: m.camera_soon,
        velocity,
        speed: m.speed,
        flown,
        descent: motion.descent,
        floor_wait,
        sight: m.sight,
        sight_ahead: m.sight_ahead,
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
        cost_coarse: cost("floor coarse"),
        cost_plain: cost("floor plain"),
    }
}

impl CellFloor {
    /// A tick (see the module's doc): the map today, the camera (map units), the settings (the sight in map units),
    /// the time now and when the finished builds were collected, whether it's a start and whether the host has
    /// workers, and the builds finished since the last tick
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        motion: &mut Motion,
        map: &Map,
        camera: V3,
        settings: Settings,
        tunables: &Tunables,
        now: f64,
        collected_at: f64,
        start: bool,
        workers: bool,
        finished: Vec<Finished>,
    ) -> Result<Ticked, Stop> {
        let first = self.records.coarsest_drawn().is_none() && start;
        let (height, foot) = drone(&map.under(), map.world.rho);
        // Every world placed in today's first: placing one, a smooth chart may need something of the host, and the
        // host asks the tick again; by then nothing's changed (no build taken in twice)
        // (their texts as they stand, none copied: sub_tick.rs's note)
        let built = finished.iter().filter_map(|done| match done {
            Finished::Built { world, .. } => Some(world),
            Finished::Failed { .. } => None,
        });
        let last = motion.last.iter().map(|last| &last.world);
        let worlds = self.records.worlds().chain(self.giants.worlds()).chain(last).chain(built);
        self.places.place_all(map.mesh, map.chart, map.k, map.text, map.world, worlds)?;
        let last_place = match motion.last.as_ref() {
            Some(last) if *last.world != *map.text => {
                Some(self.places.place(map.mesh, map.chart, map.k, map.text, map.world, &last.world)?)
            }
            _ => None,
        };
        let velocity = motion
            .velocity(map.text, foot, Some(camera), height, now, workers, |_last| last_place.expect("placed above"));
        let wait = if workers && !first { motion.wait("floor") } else { 0.0 };
        let flown = motion.travel(wait);
        let m = measure(
            map.mesh,
            map.corner_edges,
            &map.world.n,
            map.levels,
            map.world.rho,
            Shrink::Cells(map.k),
            &map.under(),
            camera,
            velocity,
            flown,
            motion.descent,
            settings.clone(),
        );
        self.collect(motion, finished, collected_at);
        let here = map.here(m.foot, m.sight);
        let records = &self.records;
        let drawable = self.giants.edge(&mut self.places, &here, m.drawable, |d| records.is_drawn(d))?;
        let floor_wait = motion.wait("floor");
        self.last = Some((m.foot, m.sight, drawable));
        self.measured = Some(m.clone());
        self.sinking = settle::sinking(motion.descent, floor_wait) * tunables.dive_lead;
        if first || !workers {
            return Ok(Ticked::Start);
        }
        let tick = settle_tick(&m, &settings, motion, velocity, flown, floor_wait, drawable);
        let jobs: Vec<i64> = self.jobs.iter().map(|(d, _)| *d).collect();
        let decided = self.records.decide(
            &mut self.places,
            map.mesh,
            map.chart,
            map.k,
            map.text,
            map.world,
            &tick,
            tunables,
            &jobs,
        )?;
        self.apply(&decided);
        Ok(Ticked::Flight(decided))
    }

    /// The tick's decisions carried out on the records and jobs (what's the host's, the objects and workers, is not
    /// done here: its Asks are left to it)
    pub(crate) fn apply(&mut self, decided: &settle::Decided) {
        self.absent.clone_from(&decided.absent);
        for action in &decided.actions {
            match *action {
                Action::Write { d, shown } => {
                    self.records.write(d, shown);
                }
                Action::Drop { d } => self.records.forget_ready(d),
                Action::Recolor { d, shown } => self.records.recolor(d, shown),
                Action::Free { d } => self.records.forget_drawn(d),
                Action::Cancel { d } => self.forget_job(d),
                Action::Ask { .. } => {}
            }
        }
    }

    /// The builds finished since the last tick taken in: each build's job done; a built one's record kept to write,
    /// what it cost (the workers' time, by kind) and, if it was wanted by when it could land, how long it took to
    /// (collected_at less when it was asked: the floor's latency)
    pub(crate) fn collect(&mut self, motion: &mut Motion, finished: Vec<Finished>, collected_at: f64) {
        for done in finished {
            match done {
                Finished::Failed { d } => self.forget_job(d),
                Finished::Built { d, world, built, ran } => {
                    if let Some(job) = self.take_job(d) {
                        self.records.set_ready(d, world, *built);
                        motion.costs.took(if job.coarse { "floor coarse" } else { "floor plain" }, ran, 1.0);
                        if job.urgent {
                            motion.took("floor", collected_at - job.asked);
                        }
                    }
                }
            }
        }
    }

    /// The build an Ask stands for, as the last tick measured the drone: its level, coarse or not, its middle and
    /// reach, the drone's height and foot, the camera when it's drawn, and the level's outline reach. None for another
    /// action, or before a tick.
    pub fn build_ask(&self, action: &Action) -> Option<BuildAsk> {
        let (Action::Ask { d, coarse, center, reach, .. }, Some(m)) = (action, self.measured.as_ref()) else {
            return None;
        };
        // (for the drone's height when the build lands, as its middle and camera are where the drone is then)
        let height = m.height * (-self.sinking).exp();
        Some(BuildAsk {
            d: *d,
            coarse: *coarse,
            center: *center,
            reach: *reach,
            height,
            foot: m.foot,
            camera: m.camera_soon,
            outline_within: m.outline_within(*d),
            seen: m.seen(),
            held: None,
        })
    }

    /// Whether level d has a build, drawn or waiting to be, and one that reaches the drone's point below
    /// (settle::Levels::absent())
    pub fn is_there(&self, d: i64) -> bool {
        self.records.is_built(d) && !self.absent.contains(&d)
    }

    /// build_ask(), made to hold as the drone dives on ([`BuildAsk::held`]: cut for a drone up to `times` lower on the
    /// course it's on, down to where its point below comes to). A level with no build yet where the drone is
    /// (is_there()) is asked for as it is: made to hold it takes 2 to 3 times as long, and till it lands the level
    /// isn't there at all. The triangles monkey's slow dive, the builders 4 times slow: its first 3 seconds, each
    /// level's first build one that holds, had 4.7 changes over 2% of the picture a dive, most of them levels landing
    /// late, and 0.3 this way (23 December 2026). And 2.3 times slow, as the headset's: level 2, its build out of reach
    /// as the dive starts, came 0.7 s into it, 2.5% of the picture in a frame of every dive; this way 0.4 s in, 1%
    /// (26 December 2026).
    pub fn build_ask_held(&self, action: &Action, times: f64) -> Option<BuildAsk> {
        let ask = self.build_ask(action)?;
        if !self.is_there(ask.d) {
            return Some(ask);
        }
        Some(match self.measured.as_ref().and_then(|m| Some((m.foot_soon, m.landing?))) {
            Some((foot_soon, landing)) => ask.held(foot_soon, landing, times),
            None => ask,
        })
    }

    /// How many levels can be renewed at a time while another isn't there (settle::renewals_held_back()), of the
    /// host's `builders`: as many as the new levels leave free, one at least. A dive, or a climb, comes to a new level
    /// every time its height goes by the levels' ratio, and each is built once.
    pub fn renewals_at_a_time(&self, motion: &Motion, builders: usize) -> usize {
        let new = self.measured.as_ref().map_or(0.0, |m| {
            let ratio = (m.shrink(m.finest - 1) / m.shrink(m.finest)).ln();
            motion.descent.abs().max(motion.rate.abs()) / ratio * motion.costs.guess("floor plain", 1.0, COST_FIRST)
        });
        (builders as f64 - new.ceil()).max(1.0) as usize
    }

    /// A build asked of the host's workers (what an Ask became when the host handed it in): in its place if one of
    /// its level's is still under way, else last
    pub fn submitted(&mut self, d: i64, job: Job) {
        match self.jobs.iter_mut().find(|(e, _)| *e == d) {
            Some((_, kept)) => *kept = job,
            None => self.jobs.push((d, job)),
        }
    }

    /// A build still waiting rated again (an Ask the host only re-rated): its priority, and urgent if either is
    pub fn rerated(&mut self, d: i64, priority: f64, urgent: bool) {
        if let Some((_, job)) = self.jobs.iter_mut().find(|(e, _)| *e == d) {
            job.priority = priority;
            job.urgent = urgent || job.urgent;
        }
    }

    /// Level d's build no longer under way
    pub fn forget_job(&mut self, d: i64) {
        self.take_job(d);
    }

    fn take_job(&mut self, d: i64) -> Option<Job> {
        let at = self.jobs.iter().position(|(e, _)| *e == d)?;
        Some(self.jobs.remove(at).1)
    }

    /// After the tick's writes and builds (wanted: (d, shown, coarse), finest first; covered: a coarse level's bar
    /// holds the view; the map as the tick had it): see Finish
    pub fn finish(&mut self, map: &Map, wanted: &[(i64, f64, bool)], covered: bool) -> Result<Finish, Stop> {
        let Some((foot, sight, drawable)) = self.last else { return Err(Stop::Bad("finish() before a tick".into())) };
        let places = self.placed_wanted(map.mesh, map.chart, map.k, map.text, map.world, wanted)?;
        let top = drawable.max(self.records.coarsest_drawn().unwrap_or(drawable));
        let tint = if covered { None } else { self.giants.tint(&mut self.places, &map.here(foot, sight), top)? };
        Ok(Finish { places, tint, pushed: self.records.with_objects() })
    }
}

impl CellFloor {
    /// Each level wanted that has an object, placed in today's map (its middle, how much bigger map units are than
    /// when it was built), in the order wanted: what finish() hands the host to place its objects by
    pub(crate) fn placed_wanted(
        &mut self,
        mesh: &Mesh,
        chart: &Chart,
        k: i64,
        text: &str,
        world: &World,
        wanted: &[(i64, f64, bool)],
    ) -> Result<Vec<(i64, V3, f64)>, Stop> {
        let (drawn, _ready) = self.records.placed(&mut self.places, mesh, chart, k, text, world)?;
        let drawn: BTreeMap<i64, (bool, V3, f64)> =
            drawn.into_iter().map(|(d, has_object, r)| (d, (has_object, r.center, r.scale))).collect();
        Ok(wanted
            .iter()
            .filter_map(|&(d, _, _)| match drawn.get(&d) {
                Some(&(true, center, scale)) => Some((d, center, scale)),
                _ => None,
            })
            .collect())
    }
}

/// The add-on's constants a floor build takes (surface_cells.CELL_REACH, its surface_substitution's COARSE_COEF,
/// BOX_CORNER, COVER_SHARE, the bars' measures, SPLIT_AHEAD, SPLIT_TILE, STALE_HEIGHT and tiling's SPLIT_RATIO)
#[derive(Debug, Clone)]
pub struct BuildConstants {
    pub cell_reach: i64,
    pub coarse_coef: i64,
    pub box_corner: f64,
    pub cover_share: f64,
    pub measures: [f64; 6],
    pub split_ahead: f64,
    pub split_tile: f64,
    pub split_ratio: f64,
    pub stale_height: f64,
}

/// What a floor's builds take of the map, never changed in flight: its mesh, chart and the point below's search,
/// each face's stretch (sigma, sigma_hi) and bend (twist), the rule's cell kinds and tables, the motif's bars
/// (outlined, and the cores' if they differ), the constants
pub struct BuildMap<'a> {
    pub mesh: &'a Mesh,
    pub chart: &'a Chart<'a>,
    pub search: &'a crate::below::Search,
    pub sigma: &'a [f64],
    pub sigma_hi: &'a [f64],
    pub twist: &'a [f64],
    pub tables: &'a crate::bars::Tables<'a>,
    pub outlined: &'a [crate::bars::Bars<'a>],
    pub cores: Option<&'a [crate::bars::Bars<'a>]>,
    pub constants: &'a BuildConstants,
}

/// A build asked for (CellFloor::build_ask()): level d, coarse or not, round center out to reach (map units), for a
/// drone height high over foot, the camera where it will be, the level's outline reach, and how far off it's wanted
/// where its cells are far smaller ([`Measured::seen`]; None: as far as it reaches). (A build made to hold is seen from
/// where the drone is as it lands first.)
#[derive(Debug, Clone)]
pub struct BuildAsk {
    pub d: i64,
    pub coarse: bool,
    pub center: V3,
    pub reach: f64,
    pub height: f64,
    pub foot: V3,
    pub camera: V3,
    pub outline_within: f64,
    pub seen: Option<Seen>,
    /// The build made to hold as the drone dives on ([`BuildAsk::held`]; None: as it is)
    pub held: Option<crate::bars::Hold>,
}

impl BuildAsk {
    /// The build made to hold as the drone dives on: its camera put down the drone's course, the straight way from
    /// where it is when the build lands (the camera over `foot_soon`) to where its point below comes to (`landing`),
    /// up to `times` nearer the surface. A level's bars are in parts as fine as their distance from the camera asks,
    /// so what the build has finer is what the drone comes near on that course, and its record's heights (when it's
    /// urgent) are as many times lower.
    ///
    /// The camera goes only as far down the course as leaves it no further from the point below than the drone is: a
    /// build serves the drone where it is first. A course of 45 degrees or steeper, all the way; a shallower one a
    /// share of it, 2 sin^2 of its slope, and level flight none (the part of the course above the camera is then
    /// nowhere cut coarser than for the drone over it: the two distances are equal at both ends and their squares'
    /// difference is convex between). `times` of 1 or less: as it is.
    ///
    /// Fitted to the point below `foot_soon` instead (the first two tries, 22 December 2026), a build was fine where
    /// the drone was half a second on and nowhere else: the autopilot's slow dive glides forward a quarter of its
    /// height for each height it comes down, and ten loops lower the drone was some 40 of its heights from that
    /// point, over parts cut for a drone that much higher: the same jumps as before.
    pub fn held(&self, foot_soon: V3, landing: V3, times: f64) -> BuildAsk {
        if !(times > 1.0) || self.held.is_some() {
            return self.clone();
        }
        let up = [0, 1, 2].map(|k| self.camera[k] - foot_soon[k]);
        let way = [0, 1, 2].map(|k| landing[k] - self.camera[k]);
        let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let far = -2.0 * dot(up, way) / dot(way, way);
        let share = far.min(1.0 - 1.0 / times);
        if !(share > 0.0) {
            return self.clone();
        }
        BuildAsk {
            height: self.height * (1.0 - share),
            camera: [0, 1, 2].map(|k| self.camera[k] + share * way[k]),
            held: Some(crate::bars::Hold { times: 1.0 / (1.0 - share), from: self.camera }),
            ..self.clone()
        }
    }
}

/// A floor level built: its bars (crate::cells::floor()) and its record, in a world (its levels, k x k a level). Its
/// cells walked from the lattice point of the level nearest the build's middle; a coarse build's box its reach times
/// BOX_CORNER, a bar holding COVER_SHARE of it looked for; outlines cut for the camera if the drone is within their
/// reach; bars cut for a drone SPLIT_AHEAD of its height high. Cells the bars left (none on a cells map, as it is) are
/// an error.
pub fn build(
    map: &BuildMap,
    world: &World,
    levels: i64,
    k: i64,
    ask: &BuildAsk,
) -> Result<(crate::cells::Floor, Built), Stop> {
    let c = map.constants;
    let shrink = Shrink::Cells(k);
    let m = IBig::from(k).pow(ask.d.max(0) as usize);
    let scale = world.rho * shrink.shrink_float(ask.d, levels);
    let below = crate::below::below(map.mesh, map.chart, map.search, world, ask.center, None)?;
    let (u, v) = crate::below::cell_place(levels, k, (&below.base.0, &below.base.1), below.d, ask.d)
        .ok_or_else(|| Stop::Bad("a point below with no place".into()))?;
    let (i, j) = crate::below::nearest_point_exact(map.mesh.sides(below.face), &u, &v, &m);
    let near = ask.height < ask.outline_within;
    let cut_for = ask.height * c.split_ahead;
    let level = crate::bars::Level {
        scale,
        small: Small::one_over(&m),
        unit: Some(crate::numbers::quotient(&IBig::ONE, &world.n)),
    };
    let view = crate::bars::View {
        center: ask.center,
        window: ask.reach,
        boxed: ask.coarse,
        cover_reach: ask.coarse.then_some(ask.reach * c.cover_share),
        camera: Some(ask.camera),
        outline_within: if near { ask.outline_within } else { 0.0 },
        height: cut_for,
        held: ask.held,
    };
    let [bar_flatness, push_share, push_step, push_least_height, push_least_sin, split_ahead] = c.measures;
    let measures =
        crate::bars::Measures { bar_flatness, push_share, push_step, push_least_height, push_least_sin, split_ahead };
    let window = ask.reach * if ask.coarse { c.box_corner } else { 1.0 };
    let cells_ask = crate::cells::Ask {
        m: &m,
        scale,
        center: ask.center,
        window,
        cap: c.cell_reach,
        start: (below.face, i, j),
        others: Some(map.search),
        seen: ask.seen,
    };
    let floor_ask = crate::cells::FloorAsk {
        coarse: ask.coarse,
        coarse_coef: c.coarse_coef,
        sigma: map.sigma,
        sigma_hi: map.sigma_hi,
        twist: map.twist,
        tables: map.tables,
        level: &level,
        outlined: map.outlined,
        cores: map.cores,
        view: &view,
        measures: &measures,
        split_middle: ask.camera,
        split_tile: c.split_tile * ask.height,
        split_ratio: c.split_ratio,
    };
    let floor = crate::cells::floor(map.mesh, map.chart, world, &cells_ask, &floor_ask)?;
    if !floor.left.is_empty() {
        return Err(Stop::Bad(format!("{} cells the bars left", floor.left.len())));
    }
    let built = record(&floor, ask, ask.reach, near, cut_for, c.stale_height);
    Ok((floor, built))
}

/// A floor build's record (the add-on's Drawn): the build asked for, the window it holds (`window`, map units of the
/// level's world: the reach, or less where the level's tiles didn't reach so far), whether outlines were cut for the
/// camera (`near`) and the drone height the bars were cut for (`cut_for`); the heights it's due again at come from
/// the bars' lift, and from whether a face bends (`stale_height`: how many times lower than the drone's height a
/// level that bends is as wrong as missing).
pub(crate) fn record(
    floor: &crate::cells::Floor,
    ask: &BuildAsk,
    window: f64,
    near: bool,
    cut_for: f64,
    stale_height: f64,
) -> Built {
    let holds = (floor.lift.is_finite() && ask.height + floor.lift > 0.0).then_some(ask.height + floor.lift);
    // (a build made to hold is due again by height where the same build not held would be, and only if the part
    // under the drone then is cut for one that much higher: settle's Levels::due())
    let held = ask.held.map(|hold| crate::settle::Held {
        from: hold.from,
        camera: ask.camera,
        times: hold.times,
        share: cut_for / ask.height,
    });
    Built {
        center: ask.center,
        camera: near.then_some(ask.camera),
        window,
        shown: 1.0,
        coarse: ask.coarse,
        cover: floor.cover.is_some(),
        empty: ask.coarse && floor.sizes.is_empty(),
        split_height: floor.split.then_some(cut_for * ask.held.map_or(1.0, |hold| hold.times)),
        holds,
        urgent: floor.bends.then_some(ask.height / stale_height),
        faces: floor.sizes.len() as i64,
        held,
        clear: floor.clear,
    }
}
