//! The frames' level builder (out of frames.rs: the code review's split of 16 December 2026, moved as it was): a
//! level's build job and what it makes, the queue the builder threads take jobs from, and LevelBuilder, their handle
//! (send, replace, arrange, waiting).

use super::*;

/// What a cells map's or a substitution map's level is built round: a cells map's lattice point below the drone (its
/// face, I, J and M), or on a substitution map the drone's foot (map units) with the level's cells' size at the
/// anchor's face (what its tiles' window is measured by), the kept levels its tiles come from and the clock they're
/// told the time by
pub(super) enum Round {
    Point((usize, dashu::integer::IBig, dashu::integer::IBig, dashu::integer::IBig)),
    Foot { foot: V3, below: Below, cell: f64, kept: Arc<Levels>, clock: Instant },
}

/// Where a worker's build is to be round in place of the drone's own point below: the point below p (map units: where
/// the drone will be when the build lands, and on along its flight), walked to from start (the drone's foot's face and
/// base) on the builder's thread
pub(super) struct Lead {
    pub(super) p: V3,
    pub(super) start: (usize, dashu::integer::IBig, dashu::integer::IBig),
}

/// What a level's build stands on: a surface map (the map, the world asked in, and what it's built round), or a sphere
/// of either layout (its frames, the map units a unit, the camera (map units) whose point below's nearest lattice point
/// it's built round, and the drone's height, which the placer's digits are for)
pub(super) enum On {
    Surface { map: Arc<Map>, world: Arc<World>, round: Round, lead: Option<Lead> },
    Sphere { frames: Arc<FramesMap>, rho: f64, q: V3, h: f64 },
}

/// An instanced level's build asked of the level builder's thread (a smooth map's: its chart's cost, a few
/// milliseconds a level and half a second a first whole one, off the frame; a substitution map's: its tiles from the
/// kept levels, which may wait for a cut; a sphere's: its lattice walked and placed, and the point's decimals when
/// it's far from the anchor): what it stands on, the world asked in (its text and levels), the level and how far out,
/// and what its pieces' levels of detail are chosen by
pub(super) struct LevelJob {
    pub(super) on: On,
    pub(super) levels: i64,
    pub(super) text: String,
    pub(super) level: i64,
    pub(super) radius: f64,
    /// Whether it's built out ahead (View Reach)
    pub(super) far: bool,
    /// A cells map's: the cells its last build's reach was counted in, and the size it's wanted at (frames::eased(),
    /// both in the level's own units)
    pub(super) last: Option<f64>,
    pub(super) wanted: f64,
    pub(super) choice: Choice,
}

/// A level built: its pieces, and what they're round (a substitution map's corner: its face and ring offset; a
/// sphere's lattice point, as the add-on writes a key)
pub(super) struct Made {
    pub(super) pieces: Pieces,
    pub(super) corner: Option<(i64, [i64; 4])>,
    pub(super) key: Option<Vec<String>>,
    /// The foot a substitution map's level was built round (map units: the lead's point below, where there was one)
    pub(super) foot: Option<V3>,
    /// The cells a cells map's level's reach was counted in (LevelJob::last for its next build)
    pub(super) eased: Option<f64>,
}

impl LevelJob {
    /// The level's pieces: a cells map's (mesh_pieces::build(), a level kept whole given its whole lattice, made once in
    /// wholes), a substitution map's (sub_pieces::build(): round the corner nearest the foot; with no corner near, an
    /// error beginning sub_pieces::NO_CORNERS), a sphere's (its layout's build(), in the thread's world of the job's
    /// text with its placer: round the lattice point nearest the camera's point below)
    pub(super) fn build(&self, wholes: &mut BTreeMap<i64, Whole>, worlds: &mut SphereWorlds) -> Result<Made, String> {
        let (map, world, round, lead) = match &self.on {
            On::Sphere { frames, rho, q, h } => {
                let (world, placer) = worlds.get(&self.text, *rho, *h)?;
                let (pieces, center) = world.build(placer, frames, *q, self.level, self.radius)?;
                return Ok(Made { pieces, corner: None, key: Some(key_text(&center)), foot: None, eased: None });
            }
            On::Surface { map, world, round, lead } => (map, world, round, lead),
        };
        let frames = map.frames.as_ref().ok_or("a map with no frames")?;
        let chart = map.chart();
        // The point below where the drone will be (the tick's lead), found here, off the frame; without one (a chart
        // that leaves the search to the host there), round the drone's own as the job has it
        let led: Option<Below> = lead.as_ref().and_then(|lead| {
            map.asked(|| below_from(&map.mesh, &chart, &map.search, world, lead.p, lead.start.clone())).ok()
        });
        match round {
            Round::Foot { foot, below, cell, kept, clock } => {
                let side = map.tile_side(world, self.levels, led.as_ref().unwrap_or(below), self.level);
                let side = side.map_err(|e| format!("{e:?}"))?.unwrap_or(*cell);
                let foot = &led.as_ref().map_or(*foot, |b| b.foot.map(|x| x * world.rho));
                let floor = map.rule_floor.as_ref().ok_or("not a substitution map")?;
                let lattice = floor.lattice.as_ref().ok_or("a substitution map's frames with no lattice")?;
                let of = map.levels_map(&chart).ok_or("not a substitution map")?;
                let here = levels::Here { text: &self.text, world, levels: self.levels };
                map.asked(|| {
                    let now = clock.elapsed().as_secs_f64();
                    sub_pieces::build(
                        &of,
                        lattice,
                        kept,
                        &here,
                        &frames.solids,
                        frames.posts,
                        frames.beams,
                        self.level,
                        *foot,
                        self.radius,
                        *cell,
                        side,
                        now,
                    )
                })
                .map(|built| Made {
                    pieces: built.pieces,
                    corner: Some(built.corner),
                    key: None,
                    foot: Some(*foot),
                    eased: None,
                })
                .map_err(|e| match e {
                    Stop::Bad(why) => why,
                    other => format!("{other:?}"),
                })
            }
            Round::Point(center) => {
                let led =
                    led.as_ref().and_then(|b| mesh_pieces::lattice_point(&map.mesh, b, self.levels, map.k, self.level));
                let center = led.as_ref().unwrap_or(center);
                if mesh_pieces::is_whole(&map.mesh, &center.3, frames.global_points)
                    && !wholes.contains_key(&self.level)
                {
                    let whole = map
                        .asked(|| map.mesh.whole(&chart, &center.3))
                        .map_err(|e| format!("level {}'s whole lattice: {e:?}", self.level))?;
                    wholes.insert(self.level, whole);
                }
                // (the reach eased from the last build's: short of what's asked, the pieces say so, and the level's due
                // again at once, a step nearer)
                let (mut radius, mut eased) = (self.radius, None);
                if radius.is_finite() {
                    let key = map.mesh.key(center.0, &center.1, &center.2, &center.3);
                    let own = map.asked(|| map.mesh.cell_at(&chart, &center.3, &key)).map_err(|e| format!("{e:?}"))?;
                    let cell = eternal_return_engine::frames::eased(self.last, self.wanted, own);
                    if cell != own {
                        radius *= cell / own;
                    }
                    eased = Some(cell);
                }
                map.asked(|| {
                    mesh_pieces::build(
                        &map.mesh,
                        &chart,
                        Some(&map.search),
                        world,
                        self.levels,
                        map.k,
                        self.level,
                        center,
                        radius,
                        &frames.solids,
                        frames.posts,
                        frames.beams,
                        wholes.get(&self.level),
                        None,
                    )
                })
                .map(|pieces| Made { pieces, corner: None, key: None, foot: None, eased })
                .map_err(|e| format!("{e:?}"))
            }
        }
    }
}

/// A level's build come back: the world it was built in (a surface map's, its levels and text), the level and how
/// far out, what it was round (a substitution map's foot, a sphere's camera: map units of that world), the pieces and
/// their instances (or why not) and the angle they were laid out for, and how long it ran (s)
pub(super) struct LevelDone {
    pub(super) world: Option<Arc<World>>,
    pub(super) levels: i64,
    pub(super) text: String,
    pub(super) level: i64,
    pub(super) radius: f64,
    pub(super) far: bool,
    pub(super) foot: Option<V3>,
    pub(super) camera: Option<V3>,
    pub(super) built: Result<(Made, Vec<Laid>), String>,
    pub(super) limit: f64,
    pub(super) eye: f64,
    pub(super) ran: f64,
}

/// The level builder's jobs waiting, oldest first, and whether the builder's gone (its thread then ends)
#[derive(Default)]
pub(super) struct Queue {
    pub(super) jobs: std::collections::VecDeque<LevelJob>,
    pub(super) closed: bool,
}

/// The level builder: its thread's jobs waiting (a queue the main thread can still change a job in: replace()) and
/// answers, and the levels asked and not yet back, each with how far out (cells)
pub(super) struct LevelBuilder {
    pub(super) queue: std::sync::Arc<(Mutex<Queue>, std::sync::Condvar)>,
    pub(super) done: std::sync::mpsc::Receiver<LevelDone>,
    pub(super) asked: BTreeMap<i64, f64>,
    /// When each level asked was (its wait, asked to taken, is what the next builds are led by: Motion::took())
    pub(super) since: BTreeMap<i64, Instant>,
    /// Where the camera was (map units) and in which world when each level was last asked
    pub(super) asked_at: BTreeMap<i64, (String, V3)>,
}

impl Drop for LevelBuilder {
    fn drop(&mut self) {
        let (lock, ready) = &*self.queue;
        lock.lock().unwrap_or_else(|e| e.into_inner()).closed = true;
        ready.notify_all();
    }
}

impl LevelBuilder {
    pub(super) fn new() -> LevelBuilder {
        let queue = std::sync::Arc::new((Mutex::new(Queue::default()), std::sync::Condvar::new()));
        let (answers, done) = std::sync::mpsc::channel::<LevelDone>();
        // BUILDERS threads take the jobs (a run's --builders=<n> another number: a test's): one built a level at a
        // time, and in a dive of several levels a second each waited behind the last, its own build 0.3 to 2 s
        for _ in 0..builders() {
            let taken = queue.clone();
            let answers = answers.clone();
            let building = std::thread::spawn(move || {
                // The levels kept whole: their whole lattices, made once; a sphere's world and placers, kept by text
                let mut wholes: std::collections::BTreeMap<i64, Whole> = std::collections::BTreeMap::new();
                let mut worlds = SphereWorlds::default();
                loop {
                    let job = {
                        let (lock, ready) = &*taken;
                        let mut queue = lock.lock().unwrap_or_else(|e| e.into_inner());
                        loop {
                            if queue.closed {
                                return;
                            }
                            if let Some(job) = queue.jobs.pop_front() {
                                break job;
                            }
                            queue = ready.wait(queue).unwrap_or_else(|e| e.into_inner());
                        }
                    };
                    let began = Instant::now();
                    let _ = crate::map::asked_tally();
                    // (a panic caught: the build's error and what it kept let go, the builder going on, not the frames
                    // standing still for the rest of the flight with nothing said)
                    let built = match crate::workers::slowed(|| {
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.build(&mut wholes, &mut worlds)))
                    }) {
                        Ok(built) => built,
                        Err(panic) => {
                            (wholes, worlds) = (std::collections::BTreeMap::new(), SphereWorlds::default());
                            Err(format!("the build panicked: {}", crate::panic_message(&*panic)))
                        }
                    };
                    // (the build's own time, what the frames' scheduling rates builds by; the instances made after it)
                    let ran = began.elapsed().as_secs_f64();
                    // A build over SLOW_BUILD s said in the log, with what its questions of the chart cost it (a test's or a
                    // replayed flight's log then names the builds the frames fell behind by)
                    if ran > SLOW_BUILD {
                        let tally = crate::map::asked_tally();
                        println!(
                            "SLOW BUILD level {} of {} levels, radius {}: {:.0} ms, its chart given {} parts ({:.0} ms given, {:.0} ms waiting), {}",
                            job.level,
                            job.levels,
                            job.radius,
                            1000.0 * ran,
                            tally.gives,
                            1000.0 * tally.given,
                            1000.0 * tally.waited,
                            match &built {
                                Ok(made) => format!("{} pieces", made.pieces.kinds.len()),
                                Err(e) => format!("failed: {e}"),
                            }
                        );
                    }
                    let built = built.map(|mut made| {
                        // (in units an instance's 32-bit floats hold, however few faces are round the corner it's by)
                        made.pieces = made.pieces.held();
                        let laid = lay(&made.pieces, &job.choice, None);
                        (made, laid)
                    });
                    let (world, foot, camera) = match &job.on {
                        On::Surface { world, round: Round::Foot { foot, .. }, .. } => {
                            // (the foot it was built round: the lead's, where the build found one)
                            (
                                Some(world.clone()),
                                Some(built.as_ref().ok().and_then(|(made, _)| made.foot).unwrap_or(*foot)),
                                None,
                            )
                        }
                        On::Surface { world, round: Round::Point(_), .. } => (Some(world.clone()), None, None),
                        On::Sphere { q, .. } => (None, None, Some(*q)),
                    };
                    let answer = LevelDone {
                        world,
                        levels: job.levels,
                        text: job.text,
                        level: job.level,
                        radius: job.radius,
                        far: job.far,
                        foot,
                        camera,
                        built,
                        limit: job.choice.limit,
                        eye: job.choice.eye,
                        ran,
                    };
                    if answers.send(answer).is_err() {
                        return;
                    }
                }
            });
            // (it ends as the queue's closed, after the build it's at)
            crate::threads::let_go(building);
        }
        LevelBuilder { queue, done, asked: BTreeMap::new(), since: BTreeMap::new(), asked_at: BTreeMap::new() }
    }

    /// A job queued for the thread
    pub(super) fn send(&self, job: LevelJob) {
        let (lock, ready) = &*self.queue;
        lock.lock().unwrap_or_else(|e| e.into_inner()).jobs.push_back(job);
        ready.notify_one();
    }

    /// The waiting jobs put in order (the levels' order: one not in it after those that are, as they were), and those
    /// of levels not kept let go, as if never asked
    pub(super) fn arrange(&mut self, order: &[i64], kept: &dyn Fn(i64) -> bool) {
        let (lock, _) = &*self.queue;
        let mut queue = lock.lock().unwrap_or_else(|e| e.into_inner());
        let dropped: Vec<i64> = queue.jobs.iter().map(|j| j.level).filter(|&l| !kept(l)).collect();
        queue.jobs.retain(|j| kept(j.level));
        let place = |level: i64| order.iter().position(|&l| l == level).unwrap_or(usize::MAX);
        queue.jobs.make_contiguous().sort_by_key(|j| place(j.level));
        drop(queue);
        for level in dropped {
            self.asked.remove(&level);
            self.since.remove(&level);
            self.asked_at.remove(&level);
        }
    }

    /// Whether a level's job is still waiting (not yet taken by the thread)
    pub(super) fn waiting(&self, level: i64) -> bool {
        let (lock, _) = &*self.queue;
        lock.lock().unwrap_or_else(|e| e.into_inner()).jobs.iter().any(|j| j.level == level)
    }

    /// A waiting job of the same level replaced in its place in the queue: false if the thread has taken it since
    pub(super) fn replace(&self, job: LevelJob) -> bool {
        let (lock, _) = &*self.queue;
        let mut queue = lock.lock().unwrap_or_else(|e| e.into_inner());
        match queue.jobs.iter_mut().find(|j| j.level == job.level) {
            Some(waiting) => {
                *waiting = job;
                true
            }
            None => false,
        }
    }
}
