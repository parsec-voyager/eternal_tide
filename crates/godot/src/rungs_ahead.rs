//! A substitution map's rungs cut ahead of a dive, on a thread of their own (Ahead): the tiles near the foot each level
//! is drawn from (sub_patches.rs), cut from the level above, for the levels the drone comes down to next.
//!
//! Each level the drone passes has its rung cut twice or more (as it comes in, finest, and again as it's cut near the
//! foot, wider), exact arithmetic of as many digits as the dive is deep, and all of it was the frame's: on the smooth
//! Penrose monkey 40% of the tick's own time in a fast dive, and whole in the frame the level came in (22 December
//! 2026). A dive says where it goes: the drone comes down by the same share of its height each moment, and the point
//! below runs toward one place (the engine's Measured::landing). So s levels further down each level is asked for as
//! the level s coarser is now, in its own units, round the foot as it will be then: what the tick will ask is known
//! before it asks. A rung cut here is the tick's own cut (sub_ground::cut_rung()) of the same level from the same tiles,
//! round a place near the foot and as wide as the asks it's for; the tick takes it where it would cut one, if it covers
//! what's asked, and cuts its own where it doesn't (a drone that turned, a cut late). A shallow world's are cut from their
//! parent's children, placed here and given with the rung, for the tick's next cuts of the level from the same tiles
//! (SubPatches::cut_from_placed()).
//!
//! A climb's are cut ahead too near the top (fewer than FLOAT_N levels down), each level asked for as the one finer is
//! now, round where the foot is: a coarse level's rung is the map's faces by the hundred there. Over the smooth Darb torus
//! the ticks that cut them took 17 ms in the cloud (1 January 2027), and the next slowest 4.

use crate::map::Map;
use crate::sub_patches::norm;
use dashu::integer::IBig;
use eternal_tide_engine::below::{World, below_from};
use eternal_tide_engine::chart::V3;
use eternal_tide_engine::keep::FLOAT_N;
use eternal_tide_engine::kept::{In, Kept};
use eternal_tide_engine::levels::Here;
use eternal_tide_engine::smooth::Stop;
use eternal_tide_engine::sub_ground::{self, Children, Rung};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

/// One level's rung to cut: round where (map units of the job's world), how wide, and its parent's tiles with where
/// their world is in the job's (None: the level cut just before it in the same job; level 0 has none)
pub struct Cut {
    pub d: i64,
    pub round: V3,
    pub window: f64,
    pub parent: Option<(Arc<Kept>, V3, f64)>,
}

/// The cuts asked for at once, coarse to fine: the world they're cut in and where in it the point below is now
pub struct Job {
    pub map: Arc<Map>,
    pub world: Arc<World>,
    pub text: String,
    pub levels: i64,
    pub start: (usize, IBig, IBig),
    pub cuts: Vec<Cut>,
}

/// A level's rung, and in a shallow world its parent's children it was cut from (level 0 has none)
pub type Made = (Rung, Option<Children>);

/// A rung of a job, as it's cut, or that there are no more of them and how long the job took from its asking (s), and
/// the job's world
pub struct Done {
    pub rung: Result<(i64, Made), f64>,
    pub world: Arc<World>,
    pub levels: i64,
}

pub struct Ahead {
    asks: Sender<(Job, Instant)>,
    done: Receiver<Done>,
    /// A job asked for and not taken in yet
    pub busy: bool,
}

impl Ahead {
    pub fn new() -> Ahead {
        let (asks, taken) = std::sync::mpsc::channel::<(Job, Instant)>();
        let (send, done) = std::sync::mpsc::channel::<Done>();
        let cutting = std::thread::Builder::new()
            .name("er rungs ahead".into())
            .spawn(move || {
                while let Ok((job, asked)) = taken.recv() {
                    let done = |rung| Done { rung, world: Arc::clone(&job.world), levels: job.levels };
                    // (each sent as it's cut: the finest are needed soonest and come last, so the coarser ones under
                    // them don't wait for them too)
                    let mut each = |d: i64, rung: Made| send.send(done(Ok((d, rung)))).is_ok();
                    // (a panic caught: the job's rungs those cut before it, and the thread goes on, as the builds'
                    // workers do)
                    if let Err(panic) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cut(&job, &mut each)))
                    {
                        eprintln!("the rungs cut ahead panicked: {}", crate::panic_message(&*panic));
                    }
                    if send.send(done(Err(asked.elapsed().as_secs_f64()))).is_err() {
                        return;
                    }
                }
            })
            .expect("a thread for the rungs cut ahead");
        // (it ends as asks goes, after the rung it's at)
        crate::threads::let_go(cutting);
        Ahead { asks, done, busy: false }
    }

    pub fn ask(&mut self, job: Job) {
        self.busy = self.asks.send((job, Instant::now())).is_ok();
    }

    /// A rung cut since the last look, or the word that its job is done
    pub fn land(&mut self) -> Option<Done> {
        // (its thread gone: never asked again, the tick cuts every rung itself)
        let done = self.done.try_recv().ok()?;
        self.busy &= done.rung.is_ok();
        Some(done)
    }
}

/// A job's rungs, each given to `each` as it's cut (false: no one takes them any more), as many as could be: one that
/// can't be ends it, those finer cut from it
fn cut(job: &Job, each: &mut dyn FnMut(i64, Made) -> bool) {
    let map = &job.map;
    let chart = map.chart();
    let Some(of) = map.levels_map(&chart) else { return };
    let here = Here { text: &job.text, world: &job.world, levels: job.levels };
    let within = In { text: &job.text, levels: job.levels, rho: job.world.rho };
    let mut above: Option<(i64, Arc<Kept>, Option<Children>)> = None;
    let mut start = job.start.clone();
    // (each place's point below, exactly: a deep level's tiles are kept round the point its faces see. The same place
    // for several levels is asked for once)
    let mut last: Option<(V3, eternal_tide_engine::below::Below)> = None;
    for ask in &job.cuts {
        let parent = match &ask.parent {
            Some((level, offset, scale)) if *offset == [0.0; 3] && *scale == 1.0 && level.world == job.text => {
                Some(Arc::clone(level))
            }
            Some((level, offset, scale)) => Some(Arc::new(level.rebased(of.rule, &within, *offset, *scale))),
            None if ask.d == 0 => None,
            None => match &above {
                Some((d, level, _)) if *d == ask.d - 1 => Some(Arc::clone(level)),
                _ => break,
            },
        };
        if last.as_ref().is_none_or(|(round, _)| *round != ask.round) {
            let found =
                map.asked_apart(|| below_from(&map.mesh, &chart, &map.search, &job.world, ask.round, start.clone()));
            let Ok(found) = found else { break };
            start = (found.face, found.base.0.clone(), found.base.1.clone());
            last = Some((ask.round, found));
        }
        let Some((_, found)) = last.as_ref() else { break };
        let foot = found.foot.map(|x| x * job.world.rho);
        // (the children of the level just above, if it was cut here: their rings carried down, as the tick's are)
        let over = above.as_ref().filter(|(d, ..)| *d == ask.d - 1).and_then(|(.., children)| children.as_ref());
        let made: Result<Made, Stop> = map.asked_apart(|| match &parent {
            Some(parent) if job.levels < FLOAT_N => {
                let over = over.map(|children| (children, [0.0; 3], 1.0));
                let mut children = Children::of(&of, &here, parent, over, &[])?;
                let rung = children.cut(&of, &here, parent, ask.window, foot)?;
                Ok((rung, Some(children)))
            }
            parent => {
                let rung = sub_ground::cut_rung(&of, &here, found, parent.clone(), ask.d, ask.window, foot)?;
                Ok((rung, None))
            }
        });
        match made {
            Ok((rung, children)) if !rung.level.tiles.is_empty() => {
                above = Some((ask.d, Arc::clone(&rung.level), children.clone()));
                if !each(ask.d, (rung, children)) {
                    break;
                }
            }
            _ => break,
        }
    }
}

/// The place a dive comes to is taken to be no further from the foot than so many units of the level that comes in next
/// (dives at 45 degrees and steeper come to within them)
const WAY_MOST: f64 = 8.0;

/// Where a dive comes to (`landing`), or as far that way from the foot as the rungs are cut for (WAY_MOST; `unit`: the
/// next level's, map units).
///
/// A level's rung cut ahead holds the foot's whole way to there. A drone that levels out sinks a thousandth of its height
/// a second, and comes to the next level a thousand heights on: over the smooth Penrose monkey the rungs of every level
/// were cut up to a thousand units wide, 60,000 tiles for some hundreds, and as they held wherever the drone went, the
/// tick drew from them for the rest of the flight (6 ms a tick for half a one, 14 and up to 45 in the next dive, in the
/// cloud, 1 January 2027). One that flies level for two minutes sinks by less than a float can say, and `landing` is no
/// number: the foot then.
pub fn no_further(foot: V3, landing: V3, unit: f64) -> V3 {
    if !landing.iter().all(|x| x.is_finite()) {
        return foot;
    }
    let way = [0, 1, 2].map(|a| landing[a] - foot[a]);
    let share = WAY_MOST * unit / norm(way);
    if share < 1.0 { [0, 1, 2].map(|a| foot[a] + share * way[a]) } else { landing }
}

/// What the tick asks of its rungs as it dives: each level's window (in the level's own units: `asked`, a level's place
/// under the finest one asked for), the widest it has been lately, the finest, the foot, where the point below comes to
/// and the rule's loop factor (its log)
pub struct Course {
    pub asked: Vec<f64>,
    pub finest: i64,
    pub foot: V3,
    pub landing: V3,
    pub log_loop: f64,
}

impl Course {
    /// The foot s levels further down
    pub fn foot_at(&self, s: f64) -> V3 {
        let left = (-s * self.log_loop).exp();
        [0, 1, 2].map(|a| self.landing[a] + left * (self.foot[a] - self.landing[a]))
    }

    /// The window level d is asked for s levels further down, or up where s is negative (its own units; None: not asked
    /// for then)
    pub fn window_at(&self, d: i64, s: i64) -> Option<f64> {
        usize::try_from(self.finest + s - d).ok().and_then(|under| self.asked.get(under)).copied()
    }
}

/// The rungs' levels cut ahead and not taken yet, each with its world
pub type Waiting = BTreeMap<i64, (Made, Arc<World>, i64)>;

#[cfg(test)]
mod tests {
    use super::*;

    /// A drone that levels out comes to the next level a thousand heights on: its rungs are cut for the way's first
    /// WAY_MOST units. A dive that comes to nearer than that has the place itself, and so has one straight down (no way
    /// at all). Where the place is no number they're cut round the foot.
    #[test]
    fn a_drone_that_levels_out_has_its_rungs_cut_for_no_more_than_the_ways_start() {
        let (foot, unit) = ([1.0, 2.0, 0.0], 0.5);
        for far in [4.1, 50.0, 3.0e3, 1.0e12] {
            let to = no_further(foot, [1.0 + 0.6 * far, 2.0 - 0.8 * far, 0.0], unit);
            assert!((to[0] - 3.4).abs() < 1e-9 && (to[1] + 1.2).abs() < 1e-9 && to[2] == 0.0, "{far}: {to:?}");
        }
        for near in [0.0, 0.1, 3.9] {
            let landing = [1.0 + 0.6 * near, 2.0 - 0.8 * near, 0.0];
            assert_eq!(no_further(foot, landing, unit), landing);
        }
        for lost in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            assert_eq!(no_further(foot, [lost, 2.0, 0.0], unit), foot);
        }
    }

    /// A dive of factor 2 a level toward (1, 0, 0) from (3, 0, 0): a level further down it's half as far off, and each
    /// level is asked for as the one coarser is now
    #[test]
    fn a_dive_asks_each_level_for_what_the_coarser_ones_ask_now() {
        let course = Course {
            asked: vec![2.0, 3.0, 5.0],
            finest: 40,
            foot: [3.0, 0.0, 0.0],
            landing: [1.0, 0.0, 0.0],
            log_loop: 2f64.ln(),
        };
        assert_eq!(course.foot_at(0.0), course.foot);
        for (s, x) in [(1.0, 2.0), (2.0, 1.5), (3.0, 1.25)] {
            assert!((course.foot_at(s)[0] - x).abs() < 1e-12);
        }
        // Now: the finest, those above it, and none finer or coarser
        assert_eq!([41, 40, 39, 38, 37].map(|d| course.window_at(d, 0)), [None, Some(2.0), Some(3.0), Some(5.0), None]);
        // Two levels on: 42 the finest, 40 as wide as 38 is now, 39 passed
        assert_eq!([43, 42, 41, 40, 39].map(|d| course.window_at(d, 2)), [None, Some(2.0), Some(3.0), Some(5.0), None]);
        // A climb, one level up: 39 the finest, and each as wide as the one finer is now
        assert_eq!(
            [40, 39, 38, 37, 36].map(|d| course.window_at(d, -1)),
            [None, Some(2.0), Some(3.0), Some(5.0), None]
        );
    }
}
