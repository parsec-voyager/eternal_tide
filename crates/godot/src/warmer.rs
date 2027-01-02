//! A smooth chart asked ahead of the drone on a thread of its own (Warmer): the whole map's faces once, and the point
//! below where the drone will be over the next second, so the frame's own questions find the chart's pieces made. Out
//! of lib.rs (the code review of 16 December 2026: a part with its own thread and state, nothing shared with the
//! map's tick but its two asks).

use crate::map::Map;
use dashu::integer::IBig;
use eternal_tide_engine::below::{Below, World, below_from};
use eternal_tide_engine::chart::V3;
use eternal_tide_surface::corner_ahead::{CornerAhead, Over};
use godot::prelude::*;

/// How far ahead along the drone's flight the chart is asked for the point below (s)
pub(crate) const WARM_AHEAD: [f64; 4] = [0.1, 0.25, 0.5, 1.0];

/// A smooth chart asked ahead of the drone, on a thread of its own, for what the asking leaves in the chart's trees
/// and the world's offsets. The first time a chart is asked about a face it works out the face's pieces (the
/// supplier's give: exact arithmetic, 20 to 45 ms a face in the headset), and each piece it lacks starts the question
/// over. Flying fast high over a smooth map the drone's foot crosses faces every tick, and three things ask in the
/// frame: the map's tick's point below, the flight's measure of the surface (auto scale), and till this the frames'
/// lead. As a climb reached a smooth Darb torus's top that was 135 to 150 ms frames, four seconds at 27 to 54 frames
/// a second (the user's flight of 10 December 2026, followed again from its log; tests/xr_yoyo.gd flies it). Two
/// kinds of ask:
/// - the whole map once (Whole): every face asked for the point below a point on it, nearest the drone first, so
///   that a face's first visit is this thread's. From the map's second tick (ErSurfaceMap::warm_whole());
/// - the point below where the drone will be over the next second (Ahead: its points, map units, walked to from the
///   drone's foot), each tick the drone moves: what a dive needs under it, deeper than the whole map's asking went.
///   Only the latest is answered, and before the whole map's next face.
///   Asked a need at a time (Map::asked_apart()), so the frame's own questions wait for one node's making at most.
///   And by a corner of many faces what the ticks some levels on will ask (corner_ahead.rs), before the whole map's
///   next face too.
pub(crate) struct Warmer {
    asks: std::sync::mpsc::Sender<WarmJob>,
}

pub(crate) enum WarmJob {
    Ahead { map: std::sync::Arc<Map>, world: std::sync::Arc<World>, points: Vec<V3>, now: Now },
    Whole { map: std::sync::Arc<Map>, world: std::sync::Arc<World>, from: usize, host: String },
}

/// The tick an ask ahead is from: its world's levels, the point below, the drone's place (map units) and how far about
/// its foot the floor asks for the faces
pub(crate) struct Now {
    pub levels: i64,
    pub below: Below,
    pub drone: V3,
    pub reach: f64,
}

impl Warmer {
    pub(crate) fn new() -> Warmer {
        let (asks, taken) = std::sync::mpsc::channel::<WarmJob>();
        let warming = std::thread::Builder::new()
            .name("er chart warmer".into())
            .spawn(move || {
                // The whole map's asking under way: the map, its world, the faces still to ask (the last first), when
                // it began
                let mut whole: Option<(
                    std::sync::Arc<Map>,
                    std::sync::Arc<World>,
                    Vec<usize>,
                    std::time::Instant,
                    String,
                )> = None;
                // The drone by a corner, as the latest ask ahead had it, and what's been asked there of which map
                let mut by: Option<(std::sync::Arc<Map>, std::sync::Arc<World>, Now)> = None;
                let (mut corner, mut of) = (CornerAhead::default(), std::sync::Weak::new());
                loop {
                    // (an ask waited for only with nothing of the whole map nor by a corner left to do)
                    let mut job = if whole.is_some() || by.is_some() {
                        match taken.try_recv() {
                            Ok(job) => Some(job),
                            Err(std::sync::mpsc::TryRecvError::Empty) => None,
                            Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                        }
                    } else {
                        match taken.recv() {
                            Ok(job) => Some(job),
                            Err(_) => return,
                        }
                    };
                    // (the latest of the asks ahead waiting; a whole map's kept)
                    while let Ok(newer) = taken.try_recv() {
                        if let Some(WarmJob::Whole { map, world, from, host }) = job.take() {
                            whole = Some(Self::faces(map, world, from, host));
                        }
                        job = Some(newer);
                    }
                    match job {
                        Some(WarmJob::Whole { map, world, from, host }) => {
                            whole = Some(Self::faces(map, world, from, host))
                        }
                        Some(WarmJob::Ahead { map, world, points, now }) => {
                            let chart = map.chart();
                            let mut start = (now.below.face, now.below.base.0.clone(), now.below.base.1.clone());
                            for p in &points {
                                let found = map.asked_apart(|| {
                                    below_from(&map.mesh, &chart, &map.search, &world, *p, start.clone())
                                });
                                // (each from the one before: along the flight)
                                if let Ok(found) = found {
                                    start = (found.face, found.base.0.clone(), found.base.1.clone());
                                }
                            }
                            if !std::ptr::eq(of.as_ptr(), std::sync::Arc::as_ptr(&map)) {
                                (corner, of) = (CornerAhead::default(), std::sync::Arc::downgrade(&map));
                            }
                            by = Some((map, world, now));
                        }
                        None => {}
                    }
                    if let Some((map, world, Now { levels, below, drone, reach })) = by.as_ref() {
                        if corner.ask(map, &Over { world, levels: *levels, below, drone: *drone, reach: *reach }) {
                            continue;
                        }
                        by = None;
                    }
                    // The whole map's next face: the point below a point a little over its middle, from its middle
                    if let Some((map, world, faces, began, host)) = whole.as_mut() {
                        match faces.pop() {
                            Some(f) => {
                                let chart = map.chart();
                                let third = world.n.clone() / IBig::from(3);
                                let asked =
                                    map.asked_apart(|| world.offset(&chart, f, &third, &third)).and_then(|offset| {
                                        let p = offset.map(|x| x * world.rho);
                                        map.asked_apart(|| {
                                            below_from(
                                                &map.mesh,
                                                &chart,
                                                &map.search,
                                                world,
                                                p,
                                                (f, third.clone(), third.clone()),
                                            )
                                        })
                                    });
                                // (an error is the frame's to tell, should it ask the same)
                                let _ = asked;
                            }
                            None => {
                                godot_print!(
                                    "{host}: the chart asked about every face ahead of the drone in {:.1} s",
                                    began.elapsed().as_secs_f64()
                                );
                                whole = None;
                            }
                        }
                    }
                }
            })
            .expect("a thread for the chart's warmer");
        // (it ends as asks goes, after the question it's at)
        crate::threads::let_go(warming);
        Warmer { asks }
    }

    /// The whole map's faces to ask, the nearest to face from's middle last (taken from the end)
    fn faces(
        map: std::sync::Arc<Map>,
        world: std::sync::Arc<World>,
        from: usize,
        host: String,
    ) -> (std::sync::Arc<Map>, std::sync::Arc<World>, Vec<usize>, std::time::Instant, String) {
        let middle = map.search.middle[from];
        let away = |f: usize| (0..3).map(|i| (map.search.middle[f][i] - middle[i]).powi(2)).sum::<f64>();
        let mut faces: Vec<usize> = (0..map.mesh.len()).collect();
        faces.sort_by(|a, b| away(*b).total_cmp(&away(*a)));
        (map, world, faces, std::time::Instant::now(), host)
    }

    pub(crate) fn ask(&self, job: WarmJob) {
        let _ = self.asks.send(job);
    }
}
