//! The floor's builds on worker threads of this host's own: a queue the lowest priority first (the floor's decisions
//! rate them so), an ask for a level whose build is still waiting taking its place (or only rating it again where it
//! waits), one under way left to finish. Each build is the engine's on the map shared read-only: a cells map's
//! (cell_floor::build()), or a substitution map's (sub_floor::build()), whose levels' tiles are cut from the map's
//! kept levels, shared by the workers and the tick (levels::Levels: a level two builds want is cut once).

use crate::map::Map;
use crate::mesh_data::{MeshBuilder, MeshData};
use eternal_return_engine::below::{Below, World};
use eternal_return_engine::cell_floor::{BuildAsk, BuildMap, build};
use eternal_return_engine::cells::Floor;
use eternal_return_engine::chart::V3;
use eternal_return_engine::levels::{Here, Levels};
use eternal_return_engine::records::Built;
use eternal_return_engine::sub_floor;
use std::collections::BTreeSet;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

/// A test's slower processor (--build-slow=<n> among the run's arguments, read at the map's load: slow_from()): how
/// many times as long the builders' work takes (slowed()). 1 without the switch.
static SLOW: std::sync::OnceLock<f64> = std::sync::OnceLock::new();

/// The run's --build-slow=<n>, kept for the builders' threads (the frame's thread reads the arguments: Godot's)
pub fn slow_from(args: &[String]) {
    let _ = SLOW.set(args.iter().find_map(|a| a.strip_prefix("--build-slow=")?.parse().ok()).unwrap_or(1.0));
}

/// A builder's piece of work, on a test's slower processor (--build-slow=<n>) held back n - 1 times what it ran:
/// every build of the floor, the surface and the frames then lands as late as on a processor n times slower, the
/// headset's against the Mac's (some 4 to 5 times), on the Mac, where a dive's pictures are read and a jump from a
/// late build came in one dive of four when other work loaded it and in none of sixteen when it was quiet (19 December
/// 2026). The frame's own work isn't slowed: the tick's.
pub fn slowed<T>(work: impl FnOnce() -> T) -> T {
    let began = Instant::now();
    let out = work();
    let slow = SLOW.get().copied().unwrap_or(1.0);
    if slow > 1.0 {
        std::thread::sleep(began.elapsed().mul_f64(slow - 1.0));
    }
    out
}

/// How many times lower than the drone will be a cells map's level is built for (the engine's BuildAsk::held()), and
/// how many times further past its window it's kept (the floor's tick, lib.rs): --build-held=<n> among the run's
/// arguments (1: each cut for the drone as it is, as till 22 December 2026), read at the map's load like --build-slow.
///
/// A level's bars are in parts as fine as their distance from the camera asks, flat between their corners. Cut for
/// the drone where it is, the part under it is as far off the surface as a bar may be (the map's bar_flatness of the
/// height) and a bigger share of the height the lower the drone comes: 1 to 7% of it 64 times lower, on a surface
/// round a corner of eight triangles (the engine's tests/held_builds.rs), past the map's own surface's PLAIN_BEHIND,
/// where the bar is hidden by it or stands clear of it. So a level was due again every 3 times lower (and a coarse
/// one once it reached 4 times past its window), all of it built again for the little by the foot that had changed.
/// A dive at three heights a second is 3 times lower every third of a second, and a build's wait is reckoned at half
/// a second at most: a level was due again the tick its build landed. The triangles monkey's slow dive, its builders
/// 4 times slow, asks some 50 builds in its first five seconds, plain ones of 50,000 to 150,000 bars and a quarter
/// to one and a half seconds each to begin with, then coarse ones; all four builders were at work four ticks in
/// five, a build landed 2 to 9 loops after it was asked, and three levels in five were drawn from a build the drone
/// had come more than 2 loops (4 times) past what it was cut for, the oldest 15 loops. Each one swapped for a newer
/// was a jump (TODO.md, "Pops where builds land late").
///
/// Cut for a drone HELD times lower the parts under it are finer and the rest the same, and a level is due again
/// some 3,000 times lower: that dive asks 28 builds, and one level in a hundred is drawn from a build that far past
/// (in the cloud, no picture drawn). 64 times, the first try, and only for the coarse builds, left the plain ones as
/// they were: the dive's first 20 loops, no better for it on the Mac. 64 times for both: one level in seven. What it
/// costs: a build's parts are as for a drone on the surface, so high over a small map they're more (the monkey from
/// 20 units up, four levels: 170,000 bars for 40,000; through the dive the same as before, 380,000 drawn on average
/// and 700,000 at most); and a coarse level's build says whether one bar covers its box, the coarser levels let go
/// when it does: kept longer, it says so later, and some more of the coarsest levels (a few bars each) stay drawn.
const HELD: f64 = 1024.0;
static HELD_BY: std::sync::OnceLock<f64> = std::sync::OnceLock::new();

/// How many times the map's bar_flatness a held build's bars may stray from the surface: --build-fit=<k> among the
/// run's arguments, a trial (1, as the map says, without it: a looser fit changes the look, which is the user's to
/// judge from pictures). A build of today's is as flat as the map says when it's cut and 3 times that under the
/// drone by the time it's due again; a held one is as flat as the map says all the way down, which is where its bars
/// come from. At 3, in the cloud (the triangles monkey's slow dive, the builders 4 times slow, no picture drawn): the
/// four levels from 20 units up 118,000 bars for 170,000 (today's builds 40,000), the bars drawn from builds through
/// the dive 320,000 to 360,000 on average and 470,000 at most, where today's builds are 370,000 and 730,000, and no
/// more builds late (0 to 1% of levels more than 2 loops past theirs).
const FIT: f64 = 1.0;
static FIT_BY: std::sync::OnceLock<f64> = std::sync::OnceLock::new();

/// The run's --build-held=<n> and --build-fit=<k>, kept (the frame's thread reads the arguments: Godot's)
pub fn held_from(args: &[String]) {
    let asked = |name: &str| args.iter().find_map(|a| a.strip_prefix(name)?.parse().ok());
    let least_one = |n: &f64| n.is_finite() && *n >= 1.0;
    let _ = HELD_BY.set(asked("--build-held=").filter(least_one).unwrap_or(HELD));
    let _ = FIT_BY.set(asked("--build-fit=").filter(least_one).unwrap_or(FIT));
}

/// How many times lower a level's build is cut for (HELD, or the run's --build-held)
pub fn held() -> f64 {
    HELD_BY.get().copied().unwrap_or(HELD)
}

/// A build asked for: its level, priority (lower first), what to build and the world it was asked in (its text, its
/// levels: a loop or a recenter makes another while it waits), the camera then (map units) and on a substitution map
/// the point below it (a deep level kept far wider than the build wants is trimmed round it)
pub struct Job {
    pub d: i64,
    pub priority: f64,
    pub ask: BuildAsk,
    pub world: Arc<World>,
    pub text: String,
    pub levels: i64,
    pub camera: V3,
    pub below: Option<Below>,
}

/// A level's bars as its mesh's surface, colored by its level's table, laid out on the worker as Godot keeps it
/// (mesh_data): a smooth map's levels are tens of thousands of bars each, cut to follow the surface; laid out on the
/// frame's thread they took 6 to 17 ms of it a level, and Godot's own conversion of the arrays 9 to 17 ms more
pub fn level_mesh(map: &Map, d: i64, bars: &Floor) -> MeshData {
    use godot::prelude::Color;
    let table = map.level_colors(d);
    let corners: usize = bars.sizes.iter().map(|s| *s as usize).sum();
    let mut mesh = MeshBuilder::with_capacity(corners);
    let mut at = 0usize;
    for (bar, &size) in bars.sizes.iter().enumerate() {
        let size = size as usize;
        let p: Vec<eternal_return_engine::chart::V3> = (at..at + size)
            .map(|c| [bars.corners[3 * c] as f64, bars.corners[3 * c + 1] as f64, bars.corners[3 * c + 2] as f64])
            .collect();
        at += size;
        let normal = crate::polygon_normal(&p);
        let c = table.get(bars.codes[bar].max(0) as usize).copied().unwrap_or(map.colors.outline);
        let color = Color::from_rgba(c[0], c[1], c[2], c[3]);
        mesh.polygon(p.iter().map(|q| [q[0] as f32, q[1] as f32, q[2] as f32]), normal, color);
    }
    mesh.finish()
}

/// A build finished: its level, the world it was built in (its text), its mesh, record and how many bars it drew (or
/// why it failed), how long it ran (s), and what it was asked for (the ask and the camera then)
pub struct Done {
    pub d: i64,
    pub text: String,
    pub result: Result<(MeshData, Built, usize), String>,
    pub ran: f64,
    pub ask: BuildAsk,
    pub camera: V3,
}

/// What an ask became: handed in (new, or in place of one still waiting), only rated again where it waits, or left to
/// one under way
pub enum Asked {
    Submitted,
    Rated,
    Running,
}

#[derive(Default)]
struct Queue {
    /// Small pieces of work for the same threads, taken before the builds (Lane::run(): a floor's meshes)
    tasks: std::collections::VecDeque<Box<dyn FnOnce() + Send>>,
    pending: Vec<Job>,
    running: BTreeSet<i64>,
    done: Vec<Done>,
    stop: bool,
}

pub struct Workers {
    shared: Arc<(Mutex<Queue>, Condvar)>,
    threads: Vec<JoinHandle<()>>,
}

/// The workers' queue of small tasks (Workers::lane()): each run by the first worker free, before any build
pub struct Lane {
    shared: Arc<(Mutex<Queue>, Condvar)>,
}

impl Lane {
    pub fn run(&self, task: Box<dyn FnOnce() + Send>) {
        self.shared.0.lock().expect("the queue's lock").tasks.push_back(task);
        self.shared.1.notify_one();
    }
}

/// A substitution map's build (sub_floor::build()): its level's tiles from the kept levels (cut there if they're not
/// kept wide enough), told the time now on the tick's clock (how recent the other builds' needs of the level are)
fn run_rule(map: &Map, kept: &Levels, clock: Instant, job: &Job) -> Result<(Floor, Built), String> {
    let floor = map.rule_floor.as_ref().ok_or("not a substitution map")?;
    let below = job.below.as_ref().ok_or("a substitution map's build without the point below")?;
    let chart = map.chart();
    let of = map.levels_map(&chart).ok_or("not a substitution map")?;
    let at = sub_floor::BuildMap { levels: &of, twist: &map.twist, drawing: &floor.drawing, constants: &map.constants };
    let here = Here { text: &job.text, world: &job.world, levels: job.levels };
    map.asked(|| sub_floor::build(&at, kept, &here, below, &job.ask, clock.elapsed().as_secs_f64()))
        .map_err(|e| format!("{e:?}"))
}

fn run(map: &Map, kept: &Levels, clock: Instant, job: &Job) -> Result<(Floor, Built), String> {
    if map.rule_floor.is_some() {
        return run_rule(map, kept, clock, job);
    }
    let (outlined, cores): (Vec<_>, Option<Vec<_>>) = (
        map.outlined.iter().map(|b| b.borrowed()).collect(),
        map.cores.as_ref().map(|c| c.iter().map(|b| b.borrowed()).collect()),
    );
    let tables = eternal_return_engine::bars::Tables {
        kinds: &map.kinds,
        rots: map.orient.len() / 8,
        orient: &map.orient,
        middles: &map.middles,
        radii: &map.radii,
    };
    let chart = map.chart();
    // (a held build's bars let stray --build-fit times as far)
    let fit = FIT_BY.get().copied().unwrap_or(FIT);
    let loose;
    let constants = if job.ask.held > 1.0 && fit > 1.0 {
        let mut measures = map.constants.measures;
        measures[0] *= fit;
        loose = eternal_return_engine::cell_floor::BuildConstants { measures, ..map.constants.clone() };
        &loose
    } else {
        &map.constants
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
        constants,
    };
    map.asked(|| build(&at, &job.world, job.levels, map.k, &job.ask)).map_err(|e| format!("{e:?}"))
}

impl Workers {
    /// Workers for the map's builds, with its kept levels (a substitution map's; a cells map's stay empty) and the
    /// tick's clock
    pub fn new(map: Arc<Map>, kept: Arc<Levels>, clock: Instant, count: usize) -> Workers {
        let shared = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let threads = (0..count)
            .map(|_| {
                let (shared, map, kept) = (shared.clone(), map.clone(), kept.clone());
                std::thread::spawn(move || {
                    let (lock, ready) = &*shared;
                    loop {
                        let job = {
                            let mut queue = lock.lock().expect("the queue's lock");
                            while queue.pending.is_empty() && queue.tasks.is_empty() && !queue.stop {
                                queue = ready.wait(queue).expect("the queue's lock");
                            }
                            if queue.stop {
                                return;
                            }
                            if let Some(task) = queue.tasks.pop_front() {
                                drop(queue);
                                // (a panic caught: the worker goes on, the task's result never sent)
                                if let Err(panic) =
                                    slowed(|| std::panic::catch_unwind(std::panic::AssertUnwindSafe(task)))
                                {
                                    eprintln!("a worker's task panicked: {}", crate::panic_message(&*panic));
                                }
                                continue;
                            }
                            let first = (0..queue.pending.len()).fold(0, |best, i| {
                                if queue.pending[i].priority < queue.pending[best].priority { i } else { best }
                            });
                            let job = queue.pending.remove(first);
                            queue.running.insert(job.d);
                            job
                        };
                        let began = Instant::now();
                        // (a panic caught: the build's error, and the worker goes on; uncaught, the thread ended, the level
                        // stayed "running" and was never asked again, and the floor stood still with nothing said)
                        let result = slowed(|| {
                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                run(&map, &kept, clock, &job)
                                    .map(|(bars, built)| (level_mesh(&map, job.d, &bars), built, bars.sizes.len()))
                            }))
                        })
                        .unwrap_or_else(|panic| Err(format!("the build panicked: {}", crate::panic_message(&*panic))));
                        let ran = began.elapsed().as_secs_f64();
                        let mut queue = lock.lock().expect("the queue's lock");
                        queue.running.remove(&job.d);
                        queue.done.push(Done {
                            d: job.d,
                            text: job.text,
                            result,
                            ran,
                            ask: job.ask,
                            camera: job.camera,
                        });
                    }
                })
            })
            .collect();
        Workers { shared, threads }
    }

    /// A way to hand the workers small pieces of work, kept apart from the Workers themselves
    pub fn lane(&self) -> Lane {
        Lane { shared: self.shared.clone() }
    }

    /// A build asked for: in place of its level's still waiting, or left to one under way
    pub fn ask(&self, job: Job) -> Asked {
        let (lock, ready) = &*self.shared;
        let mut queue = lock.lock().expect("the queue's lock");
        if queue.running.contains(&job.d) {
            return Asked::Running;
        }
        match queue.pending.iter_mut().find(|waiting| waiting.d == job.d) {
            Some(waiting) => *waiting = job,
            None => queue.pending.push(job),
        }
        ready.notify_one();
        Asked::Submitted
    }

    /// Level d's build still waiting rated again (its priority), not handed in again (Rated); Running if it's under
    /// way; None if there's none
    pub fn rate(&self, d: i64, priority: f64) -> Option<Asked> {
        let mut queue = self.shared.0.lock().expect("the queue's lock");
        if queue.running.contains(&d) {
            return Some(Asked::Running);
        }
        let waiting = queue.pending.iter_mut().find(|waiting| waiting.d == d)?;
        waiting.priority = priority;
        Some(Asked::Rated)
    }

    /// Level d's build let go, if it's still waiting
    pub fn cancel(&self, d: i64) {
        self.shared.0.lock().expect("the queue's lock").pending.retain(|waiting| waiting.d != d);
    }

    /// The builds finished since the last look
    pub fn finished(&self) -> Vec<Done> {
        std::mem::take(&mut self.shared.0.lock().expect("the queue's lock").done)
    }

    /// (waiting, under way)
    pub fn load(&self) -> (usize, usize) {
        let queue = self.shared.0.lock().expect("the queue's lock");
        (queue.pending.len(), queue.running.len())
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        self.shared.0.lock().expect("the queue's lock").stop = true;
        self.shared.1.notify_all();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}
