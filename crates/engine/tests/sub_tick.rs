//! sub_tick.json: a substitution map's floor tick ([`eternal_return_engine::sub_tick`]) against the add-on's Python
//! (FloorTick._take(), floor_decide(given()), carry_out() and the tint of finish()), tick by tick on whole maps (a
//! Penrose plane a thousand levels down, a Penrose sphere, a Darb-i Imam torus): a dive over the surface with a drift
//! along it, a climb back, and the same flight in the next world. Each run is one fresh floor, and each tick is given
//! what the Python was: the point below, the camera, the sight, the clock and the builds that landed since the last
//! (their records, as the Python made them up: record_engine_sub_tick.py says how, see spec/vectors.md). What's held,
//! the floats but for another machine's last digits ([`ROUNDING`]): the tick as measured (r, tile0, px0, height, foot,
//! speed, foot_soon, camera_soon, the sight ahead, finest, plain and the coarsest drawable after the giant levels'
//! edge), the kept levels it leaves (how many, the finest and coarsest, where each is kept around, and one hash of
//! every level's tiles, roots, window and scale), the decisions (the actions in order, the levels wanted, whether a bar
//! holds the view), what each build asked would need of its level's tiles, and what finish() hands the host (each level
//! placed, the tint, the levels with objects). Between ticks the test does what the host does with the decisions: asks
//! its workers (a build still waiting is rated again if its middle hasn't moved FRESH of its reach, else asked again in
//! its place). (Since 27 December 2026 the hash of the kept levels is the engine's own on the sphere and the torus: the
//! Python's level 0 lacked tiles of faces it said it covered. Nothing else of theirs is.)
//!
//! sub_tick_smooth.json: the same script on the smooth monkey (a Penrose map on a subdivision surface: its chart made from
//! the mesh by the supplier, each call of the tick made again whole at a `Stop::Need`), four runs (a shallow world, and deep
//! ones n 27 to 93, 56 ticks), held the same way: on the Mac they were recorded on not a float of the tick came out apart
//! (the measures, the decisions, the kept levels' windows too: the recorder lists them beside the hash, which leaves them
//! out). The tick is given the point below the drone the Python found; what it asks
//! of the chart itself (a tile's place, the faces' places across sides) came out the same to the bit on these flights.
//!
//! No recorded flight comes within a sight of a giant level's bar, or holds a level finer than it draws: a test of its own
//! each, below. Not held: the builds themselves (built.rs holds them).

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use eternal_return_engine::below::{self, Below, Places, World};
use eternal_return_engine::cell_floor::{Finished, Job, Ticked};
use eternal_return_engine::chart::Chart;
use eternal_return_engine::giants::{EDGE_DRAW, Giants, Here as GiantHere};
use eternal_return_engine::inside::{Bars, CellMotif};
use eternal_return_engine::levels::{Here, Levels, Map};
use eternal_return_engine::motif::rule_motifs;
use eternal_return_engine::motion::Motion;
use eternal_return_engine::records::Built;
use eternal_return_engine::rule_giants::RuleSource;
use eternal_return_engine::settle::{Action, Tunables};
use eternal_return_engine::sub_tick::{self, SubFloor, SubMap};
use eternal_return_engine::tick::Settings;
use serde_json::Value;
use std::collections::BTreeMap;
use sub_map::{big, float, floats, hash_words, level_hash, point, read, sub_map};

fn below_of(b: &Value) -> Below {
    let d = floats(&b["d"]);
    Below {
        face: b["face"].as_u64().unwrap() as usize,
        base: (big(&b["base"][0]), big(&b["base"][1])),
        d: [d[0], d[1]],
        base_offset: point(&b["base_offset"]),
        foot: point(&b["foot"]),
        normal: None,
        height: float(&b["height"]),
    }
}

fn tunables(c: &Value) -> Tunables {
    Tunables {
        fade_steps: c["fade_steps"].as_f64().unwrap(),
        fade_grain: c["fade_grain"].as_f64().unwrap(),
        fade_hold: float(&c["fade_hold"]),
        ink: float(&c["ink"]),
        urgent_share: float(&c["urgent_share"]),
        refresh: float(&c["refresh"]),
        view_reach: float(&c["view_reach"]),
        urgency_time: float(&c["urgency_time"]),
        build_slack: float(&c["build_slack"]),
        overbuilt: float(&c["overbuilt"]),
        split_follow: float(&c["split_follow"]),
        write_faces: c["write_faces"].as_i64().unwrap(),
        dive_lead: 0.0,
        aside_follow: 0.0,
        ahead: 0.0,
    }
}

fn settings(s: &Value, sight: f64, fade_steps: f64, fade_grain: f64) -> Settings {
    Settings {
        focal: float(&s["focal"]),
        bar: 2.0 * float(&s["half_width"]),
        outline: float(&s["outline"]),
        radius: float(&s["radius"]),
        min_bar_px: float(&s["min_bar_px"]),
        sight,
        fade: floats(&s["fade"]),
        fade_grain,
        fade_steps,
        near: 0.0,
    }
}

/// A build that landed, as the recorder made its record up
fn finished(f: &Value, texts: &[&str]) -> Finished {
    let b = &f["built"];
    let opt = |v: &Value| if v.is_null() { None } else { Some(float(v)) };
    let built = Built {
        center: point(&b[1]),
        camera: if b[2].is_null() { None } else { Some(point(&b[2])) },
        window: float(&b[3]),
        shown: 1.0,
        coarse: b[4].as_bool().unwrap(),
        cover: b[5].as_bool().unwrap(),
        empty: b[6].as_bool().unwrap(),
        split_height: opt(&b[7]),
        holds: opt(&b[8]),
        urgent: opt(&b[9]),
        faces: b[10].as_i64().unwrap(),
        held: None,
        clear: None,
    };
    Finished::Built {
        d: f["d"].as_i64().unwrap(),
        world: texts[b[0].as_u64().unwrap() as usize].into(),
        built: Box::new(built),
        ran: Some(float(&f["ran"])),
    }
}

/// A recorded map as the engine's calls take it
fn map_of<'a>(map: &'a sub_map::SubMap, chart: &'a Chart, overbuilt: f64) -> Map<'a> {
    Map {
        rule: map.rule,
        mesh: &map.mesh,
        chart,
        search: &map.search,
        faces: &map.faces,
        corner_edges: &map.corner_edges,
        overbuilt,
    }
}

/// The bars of its rule's outlined motif, a kind of tile each, with a file's Hankin settings
fn bars(hankin: &Value, map: &sub_map::SubMap) -> BTreeMap<i64, Bars> {
    let (style, width) = (hankin["style"].as_str().unwrap(), float(&hankin["half_width"]));
    rule_motifs(map.rule, style, width, float(&hankin["outline"])).unwrap().0.inside()
}

/// A run's worlds, as their texts and as read, with how many levels each has
fn worlds<'a>(run: &'a Value, map: &sub_map::SubMap) -> (Vec<&'a str>, Vec<(i64, World)>) {
    let texts: Vec<&str> = run["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    let read = texts.iter().map(|text| World::from_text(text, map.rho, 2, &map.mesh).unwrap()).collect();
    (texts, read)
}

/// How far a number may be off the Mac's it's held to, as a share of its size: another machine's math library rounds
/// the last bit of a logarithm or a power its own way (2e-16 of it), and what's worked out from it is a few such off.
/// Held to the bit, these tests ran on a Mac alone, so no pull request ran them.
const ROUNDING: f64 = 1e-13;

/// Whether a float is the recorded one, but for [`ROUNDING`] (infinite with infinite, NaN with NaN)
fn same(got: f64, wanted: &Value) -> bool {
    let want = float(wanted);
    got.to_bits() == want.to_bits() || (got - want).abs() <= ROUNDING * want.abs()
}

/// Whether a point is, by the size of its greatest coordinate
fn points(got: [f64; 3], want: [f64; 3]) -> bool {
    let size = want.iter().fold(0.0f64, |size, x| size.max(x.abs()));
    (0..3).all(|k| got[k].to_bits() == want[k].to_bits() || (got[k] - want[k]).abs() <= ROUNDING * size)
}

#[test]
fn a_substitution_floors_tick_is_pythons() {
    let found = replay("sub_tick.json", 3, false);
    assert!(
        found.ticks >= 40
            && found.asks >= 200
            && found.writes >= 100
            && found.recolors >= 1
            && found.covered >= 1
            && found.tints >= 5
            && found.landed >= 100
    );
}

#[test]
fn a_substitution_floors_tick_on_a_smooth_chart_is_pythons() {
    let found = replay("sub_tick_smooth.json", 4, true);
    assert!(
        found.ticks >= 50
            && found.asks >= 500
            && found.writes >= 50
            && found.recolors >= 1
            && found.tints >= 5
            && found.landed >= 100
    );
}

/// sub_tick_smooth_darb.json: the same script on the smooth Darb torus (Loop's chart on triangles, tiles cut to the faces; 4
/// runs, n 0 to 117)
#[test]
fn a_substitution_floors_tick_on_the_smooth_darb_torus_is_pythons() {
    let found = replay("sub_tick_smooth_darb.json", 4, true);
    // (these runs recolor nothing and tint nothing; what they hold is the asks, writes and builds landed)
    assert!(
        found.ticks >= 50 && found.asks >= 300 && found.writes >= 100 && found.landed >= 100,
        "{} ticks, {} asks, {} writes, {} landed",
        found.ticks,
        found.asks,
        found.writes,
        found.landed
    );
}

/// The recorded flights with their levels kept as fine as a build's thread cuts them (two finer than the finest drawn):
/// a tick lets go of what's finer than that, so a climb leaves nothing of the dive behind. (Let go by nobody, a flight's
/// memory grew with every level it had come by, and the recordings say nothing: they hold no level a build cut.)
#[test]
fn a_tick_lets_go_of_the_levels_a_climb_leaves() {
    let mut let_go = 0;
    fly("sub_tick.json", |tick| {
        let finest = tick.floor.measured().unwrap().finest + 2;
        let_go += tick.before.iter().filter(|&&d| d > finest).count();
        let left: Vec<i64> = tick.levels.all().into_keys().filter(|&d| d > finest).collect();
        assert!(left.is_empty(), "{}: levels {left:?} are still kept, and {finest} is the finest needed", tick.what);
        // (what a build of the finest level does on its thread)
        let m = tick.floor.measured().unwrap();
        let need = |d: i64| 4.0 * m.tile0 * m.shrink(d);
        tick.map
            .asked(|| tick.levels.kept_levels(tick.of, tick.here, tick.below, finest, tick.foot, &need, Some(finest)))
            .unwrap();
    });
    assert!(let_go >= 5, "only {let_go} levels were let go: these flights don't climb");
}

/// A giant level (its tiles a million times as wide as the drone sees) is drawn as a coarse level where the edge of one
/// of its pieces is in sight, and nowhere else. From each run's first place the drone goes some way along the surface,
/// each step as far as the giant level's answer says it holds, till the edge is there. (No recorded tick comes by one,
/// and with the edge thrown away they all passed.)
#[test]
fn a_giant_level_is_drawn_where_its_edge_is_in_sight() {
    let data = read("sub_tick.json");
    let c = &data["constants"];
    let (fade_steps, fade_grain) = (c["fade_steps"].as_f64().unwrap(), c["fade_grain"].as_f64().unwrap());
    let tunables = tunables(c);
    let mut found = 0;
    for run in data["runs"].as_array().unwrap() {
        let map = sub_map(run["map"].as_str().unwrap());
        let chart = map.chart();
        let of = map_of(&map, &chart, tunables.overbuilt);
        let bars = bars(&data["hankin"], &map);
        let (texts, worlds) = worlds(run, &map);
        let tick = &run["ticks"][0];
        let here = Here { text: texts[0], world: &worlds[0].1, levels: worlds[0].0 };
        let sight = float(&tick["sight"]);
        let settings = settings(&data["settings"], sight, fade_steps, fade_grain);
        let motif = CellMotif::default();
        let ways = [[0.8, 0.6], [-0.6, 0.8]];
        let mut at = point(&tick["camera"]);
        for (step, way) in ways.iter().flat_map(|way| (0..40).map(move |step| (step, way))) {
            if step == 0 {
                at = point(&tick["camera"]);
            }
            let what = format!("{}, n {}, step {step} along {way:?}", run["map"], run["n"]);
            let below = below::below(&map.mesh, &chart, &map.search, here.world, at, None).unwrap();
            let box_corner = float(&c["box_corner"]);
            let sub = SubMap { map: &of, rule: map.rule, here, below: &below, bars: &bars, box_corner };
            let (levels, mut floor, mut motion) = (Levels::default(), SubFloor::default(), Motion::default());
            let settings = settings.clone();
            floor.tick(&mut motion, &sub, &levels, at, settings, &tunables, 0.0, 0.0, true, true, vec![]).unwrap();
            let m = floor.measured().unwrap();
            if m.drawable == 0 {
                break; // (a world with no giant level yet)
            }
            let giant = GiantHere {
                text: here.text,
                world: here.world,
                levels: here.levels,
                k: 2,
                mesh: &map.mesh,
                chart: &chart,
                face: below.face,
                sides: map.mesh.sides(below.face),
                sigma: map.faces.frames.sigma[below.face],
                base: (&below.base.0, &below.base.1),
                d: below.d,
                foot: m.foot,
                sight,
                motif: &motif,
            };
            let nothing = |_: i64| 0.0;
            let mut source = RuleSource::new(&of, &levels, here, &below, &bars, m.foot, sight, m.foot, &nothing);
            let (_, left) =
                Giants::default().answer_with(&mut Places::default(), &giant, m.drawable - 1, &mut source).unwrap();
            let seen = left <= EDGE_DRAW * sight;
            assert_eq!(
                floor.drawable().unwrap() < m.drawable,
                seen,
                "{what}: the edge {left:e} off, a sight {sight:e}"
            );
            if seen {
                found += 1;
            }
            // (past it by a few sights, and on to the next)
            let on = if seen { 5.0 * sight } else { left };
            at = [at[0] + way[0] * on, at[1] + way[1] * on, at[2]];
        }
    }
    assert!(found >= 2, "a giant level's edge was in sight at {found} places");
}

/// A tick just flown by [`fly`]
struct Flown<'a> {
    what: String,
    map: &'a sub_map::SubMap,
    of: &'a Map<'a>,
    here: &'a Here<'a>,
    below: &'a Below,
    foot: [f64; 3],
    floor: &'a SubFloor,
    levels: &'a Levels,
    /// The levels kept before it
    before: Vec<i64>,
}

/// A file's recorded flights flown again with nothing held to the recording (the builds that landed left out), each tick
/// shown to `see`
fn fly(file: &str, mut see: impl FnMut(Flown)) {
    let data = read(file);
    let c = &data["constants"];
    let (fade_steps, fade_grain) = (c["fade_steps"].as_f64().unwrap(), c["fade_grain"].as_f64().unwrap());
    let tunables = tunables(c);
    for (number, run) in data["runs"].as_array().unwrap().iter().enumerate() {
        let name = run["map"].as_str().unwrap();
        let map = sub_map(name);
        let chart = map.chart();
        let of = map_of(&map, &chart, tunables.overbuilt);
        let bars = bars(&data["hankin"], &map);
        let (texts, worlds) = worlds(run, &map);
        let (levels, mut floor, mut motion) = (Levels::default(), SubFloor::default(), Motion::default());
        for (at, tick) in run["ticks"].as_array().unwrap().iter().enumerate() {
            let w = tick["world"].as_u64().unwrap() as usize;
            let here = Here { text: texts[w], world: &worlds[w].1, levels: worlds[w].0 };
            let below = below_of(&tick["below"]);
            let sub = SubMap {
                map: &of,
                rule: map.rule,
                here,
                below: &below,
                bars: &bars,
                box_corner: float(&c["box_corner"]),
            };
            let (now, camera) = (float(&tick["now"]), point(&tick["camera"]));
            let settings = settings(&data["settings"], float(&tick["sight"]), fade_steps, fade_grain);
            let start = tick["start"].as_bool().unwrap();
            let before = levels.all().into_keys().collect();
            map.asked(|| {
                let settings = settings.clone();
                floor.tick(&mut motion, &sub, &levels, camera, settings, &tunables, now, now, start, true, Vec::new())
            })
            .unwrap();
            see(Flown {
                what: format!("run {number} ({name}, n {}), tick {at}", run["n"]),
                map: &map,
                of: &of,
                here: &here,
                below: &below,
                foot: point(&tick["measured"]["foot"]),
                floor: &floor,
                levels: &levels,
                before,
            });
        }
    }
}

struct Counted {
    ticks: usize,
    asks: usize,
    writes: usize,
    recolors: usize,
    covered: usize,
    tints: usize,
    landed: usize,
}

/// A file of runs, each one fresh floor flown tick by tick, every tick held to the Python's
fn replay(file: &str, least_runs: usize, smooth: bool) -> Counted {
    let data = read(file);
    let runs = data["runs"].as_array().unwrap();
    assert!(runs.len() >= least_runs);
    let c = &data["constants"];
    let (fade_steps, fade_grain) = (c["fade_steps"].as_f64().unwrap(), c["fade_grain"].as_f64().unwrap());
    let tunables = tunables(c);
    let (fresh, box_corner) = (float(&c["fresh"]), float(&c["box_corner"]));
    let (
        mut ticks,
        mut starts,
        mut asks,
        mut writes,
        mut recolors,
        mut frees,
        mut cancels,
        mut landed,
        mut covered,
        mut tints,
        mut worlds_placed,
    ) = (0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    for (number, run) in runs.iter().enumerate() {
        let name = run["map"].as_str().unwrap();
        let map = sub_map(name);
        let chart = map.chart();
        let of = map_of(&map, &chart, tunables.overbuilt);
        let bar_sets = bars(&data["hankin"], &map);
        let (texts, worlds) = worlds(run, &map);
        let levels = Levels::default();
        let mut floor = SubFloor::default();
        let mut motion = Motion::default();
        for (at, tick) in run["ticks"].as_array().unwrap().iter().enumerate() {
            let what = format!("run {number} ({name}, n {}), tick {at}", run["n"]);
            let w = tick["world"].as_u64().unwrap() as usize;
            assert_eq!(worlds[w].0, tick["levels"].as_i64().unwrap(), "{what}: the world's levels");
            let here = Here { text: texts[w], world: &worlds[w].1, levels: worlds[w].0 };
            let below = below_of(&tick["below"]);
            let sub = SubMap { map: &of, rule: map.rule, here, below: &below, bars: &bar_sets, box_corner };
            let now = float(&tick["now"]);
            let lands: Vec<Finished> =
                tick["finished"].as_array().unwrap().iter().map(|f| finished(f, &texts)).collect();
            landed += lands.len();
            let start = tick["start"].as_bool().unwrap();
            let sight = float(&tick["sight"]);
            let ticked = map
                .asked(|| {
                    floor.tick(
                        &mut motion,
                        &sub,
                        &levels,
                        point(&tick["camera"]),
                        settings(&data["settings"], sight, fade_steps, fade_grain),
                        &tunables,
                        now,
                        now,
                        start,
                        true,
                        lands.clone(),
                    )
                })
                .unwrap_or_else(|stop| panic!("{what}: {stop:?}"));

            // The tick as measured
            let m = &floor.measured().expect("a tick measured").clone();
            let wanted = &tick["measured"];
            assert_eq!(
                (m.r, m.finest, m.plain),
                (wanted["r"].as_i64().unwrap(), wanted["finest"].as_i64().unwrap(), wanted["plain"].as_i64().unwrap()),
                "{what}: r, finest, plain"
            );
            let drawable = floor.drawable().expect("a tick measured");
            assert_eq!(drawable, wanted["drawable"].as_i64().unwrap(), "{what}: the coarsest drawable after the edge");
            for (field, got) in [
                ("tile0", m.tile0),
                ("px0", m.px0),
                ("height", m.height),
                ("speed", m.speed),
                ("sight_ahead", m.sight_ahead),
            ] {
                assert!(same(got, &wanted[field]), "{what}: {field}: {got:e} for {:e}", float(&wanted[field]));
            }
            for (field, got) in [("foot", m.foot), ("foot_soon", m.foot_soon), ("camera_soon", m.camera_soon)] {
                let want = point(&wanted[field]);
                assert!(points(got, want), "{what}: {field}: {got:?} for {want:?}");
            }

            // The kept levels it leaves
            let kept = levels.all();
            let wanted = &tick["kept"];
            assert_eq!(kept.len() as u64, wanted["count"].as_u64().unwrap(), "{what}: how many levels are kept");
            // (the point each is kept around comes of the drone's speed and height: another machine's last digits. The
            // recorded ones are listed beside the hash, finest first, how many levels in a row share each; the hash
            // has them in it, so it's made with those)
            let centers = wanted["centers"].as_array().unwrap().iter();
            let centers = centers.flat_map(|c| std::iter::repeat_n(point(&c[1]), c[0].as_u64().unwrap() as usize));
            let centers: Vec<[f64; 3]> = centers.collect();
            assert_eq!(kept.len(), centers.len(), "{what}: the kept levels' centers");
            let mut words = Vec::new();
            for ((d, level), center) in kept.iter().zip(centers) {
                assert!(
                    points(level.center, center),
                    "{what}: level {d} is kept around {:?} for {center:?}",
                    level.center
                );
                let mut level = (**level).clone();
                level.center = center;
                // (on a smooth chart the windows are listed beside the hash, which leaves them out)
                words.extend([*d as u64, level.tiles.len() as u64, level.roots.len() as u64]);
                if !smooth {
                    words.push(level.window.to_bits());
                }
                words.extend([level.scale.to_bits(), level_hash(&level, false)]);
            }
            assert_eq!(
                (kept.keys().next().copied().unwrap_or(0), kept.keys().next_back().copied().unwrap_or(0)),
                (wanted["lo"].as_i64().unwrap(), wanted["hi"].as_i64().unwrap()),
                "{what}: the kept levels' range"
            );
            assert_eq!(
                if words.is_empty() { 0 } else { hash_words(&words) },
                wanted["hash"].as_u64().unwrap(),
                "{what}: the kept levels' tiles, roots, windows and scales"
            );
            if smooth {
                let windows = wanted["windows"].as_array().unwrap();
                assert_eq!(kept.len(), windows.len(), "{what}: the kept levels' windows");
                for ((d, level), window) in kept.iter().zip(windows) {
                    assert!(
                        same(level.window, window),
                        "{what}: level {d}'s window: {} for {}",
                        level.window,
                        float(window)
                    );
                }
            }
            ticks += 1;
            assert_eq!(start, tick["first"].as_bool().unwrap(), "{what}: whether it's a start");
            if start {
                assert!(matches!(ticked, Ticked::Start), "{what}: a start is the host's");
                starts += 1;
                continue;
            }
            let Ticked::Flight(decided) = ticked else { panic!("{what}: a start") };

            // The decisions, in order
            let actions = tick["actions"].as_array().unwrap();
            assert_eq!(decided.actions.len(), actions.len(), "{what}: how many actions: {:?}", decided.actions);
            for (i, (got, want)) in decided.actions.iter().zip(actions).enumerate() {
                let (kind, d) = (want[0].as_str().unwrap(), want[1].as_i64().unwrap());
                let ok = match (got, kind) {
                    (Action::Write { d: g, shown }, "write") => *g == d && same(*shown, &want[2]),
                    (Action::Drop { d: g }, "drop") => *g == d,
                    (Action::Recolor { d: g, shown }, "recolor") => *g == d && same(*shown, &want[2]),
                    (Action::Free { d: g }, "free") => *g == d,
                    (Action::Cancel { d: g }, "cancel") => *g == d,
                    (Action::Ask { d: g, shown, coarse, priority, urgent, center, reach }, "ask") => {
                        let at = point(&want[6]);
                        *g == d
                            && same(*shown, &want[2])
                            && *coarse == want[3].as_bool().unwrap()
                            && same(*priority, &want[4])
                            && *urgent == want[5].as_bool().unwrap()
                            && points(*center, at)
                            && same(*reach, &want[7])
                    }
                    _ => false,
                };
                assert!(ok, "{what}: action {i}: {got:?} for {want}");
            }
            let wanted_levels = tick["wanted"].as_array().unwrap();
            assert_eq!(decided.wanted.len(), wanted_levels.len(), "{what}: how many levels wanted");
            for (got, want) in decided.wanted.iter().zip(wanted_levels) {
                assert!(
                    got.0 == want[0].as_i64().unwrap() && same(got.1, &want[1]) && got.2 == want[2].as_bool().unwrap(),
                    "{what}: a level wanted: {got:?} for {want}"
                );
            }
            assert_eq!(decided.covered, tick["covered"].as_bool().unwrap(), "{what}: whether a bar holds the view");
            covered += decided.covered as usize;

            // What each build asked would need of its level's tiles (registered with the kept levels by the tick), and
            // the host asking its workers
            let asked = tick["asked"].as_array().unwrap();
            let mut ask_at = 0;
            for action in &decided.actions {
                match *action {
                    Action::Ask { d, coarse, priority, urgent, center, reach, .. } => {
                        // (what the kept levels are cut to cover is what a build reaches: settle.rs's plan, and the
                        // tick's own for the giant levels, which its plan doesn't list)
                        let planned = sub_tick::reach(m, tunables.build_slack, 0.0, d);
                        assert!(
                            (planned - reach).abs() <= ROUNDING * reach,
                            "{what}: level {d} is kept out to {planned:e}, and its build reaches {reach:e}"
                        );
                        let want = &asked[ask_at];
                        ask_at += 1;
                        assert_eq!(d, want[0].as_i64().unwrap(), "{what}: the level asked");
                        let got = map.asked(|| levels.wanted_window(&of, &here, d, center, 0.25 * reach, now)).unwrap();
                        assert!(
                            same(got, &want[1]),
                            "{what}: level {d}'s tiles wanted out to {got:e} for {:e}",
                            float(&want[1])
                        );
                        let near = floor.floor.jobs.iter().find(|(e, _)| *e == d).map(|(_, job)| job.center);
                        let norm = |a: [f64; 3], b: [f64; 3]| {
                            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
                        };
                        if near.is_some_and(|at| norm(center, at) < fresh * reach) {
                            floor.floor.rerated(d, priority, urgent);
                        } else {
                            floor.floor.submitted(
                                d,
                                Job { asked: now, priority, center, world: texts[w].to_owned(), coarse, urgent },
                            );
                        }
                        asks += 1;
                    }
                    Action::Write { .. } => writes += 1,
                    Action::Recolor { .. } => recolors += 1,
                    Action::Free { .. } => frees += 1,
                    Action::Cancel { .. } => cancels += 1,
                    Action::Drop { .. } => {}
                }
            }
            assert_eq!(ask_at, asked.len(), "{what}: how many levels asked");

            // finish(): each level placed, the tint, the levels with objects
            let finish = map
                .asked(|| floor.finish(&sub, &levels, &decided.wanted, decided.covered))
                .unwrap_or_else(|stop| panic!("{what}: {stop:?}"));
            let wanted = &tick["finish"];
            let places = wanted["places"].as_array().unwrap();
            assert_eq!(finish.places.len(), places.len(), "{what}: how many levels placed");
            for (got, want) in finish.places.iter().zip(places) {
                let at = point(&want[1]);
                assert!(
                    got.0 == want[0].as_i64().unwrap() && points(got.1, at) && same(got.2, &want[2]),
                    "{what}: a level placed: {got:?} for {want}"
                );
            }
            let tint = if wanted["tint"].is_null() {
                None
            } else {
                Some((wanted["tint"][0].as_i64().unwrap(), wanted["tint"][1].as_bool().unwrap()))
            };
            assert_eq!(finish.tint.map(|(d, (strip, _))| (d, strip)), tint, "{what}: the tint");
            tints += tint.is_some() as usize;
            let pushed: Vec<i64> = wanted["pushed"].as_array().unwrap().iter().map(|d| d.as_i64().unwrap()).collect();
            assert_eq!(finish.pushed, pushed, "{what}: the levels with objects");
            worlds_placed += (w > 0) as usize;
        }
    }
    println!(
        "{} runs, {ticks} ticks ({starts} starts, {worlds_placed} in the second world, {covered} with a bar holding the view, {tints} tinted): {asks} asks, {writes} writes, {recolors} recolors, {frees} levels let go, {cancels} builds cancelled, {landed} builds landed",
        runs.len()
    );
    Counted { ticks, asks, writes, recolors, covered, tints, landed }
}
