//! A floor's tick in flight ([`eternal_return_engine::settle`]): its decisions on small floors worked out by hand, on
//! ticks recorded in flight (vectors/engine/settle.json: the add-on's own decisions, recorded by its
//! tools/probes/floor_decide_check.py with DECIDE_VECTORS), and math.dist to the bit.

mod common;

use eternal_return_engine::own_reach::Clear;
use eternal_return_engine::settle::{Action, Held, Record, Tick, Tunables, decide, py_dist, renewals_held_back};
use serde_json::Value;

fn tunables() -> Tunables {
    Tunables {
        fade_steps: 8.0,
        fade_grain: 32.0,
        fade_hold: 0.25,
        ink: 1.0,
        urgent_share: 0.5,
        refresh: 0.001,
        view_reach: 8.0,
        urgency_time: 1.0,
        build_slack: 1.5,
        overbuilt: 4.0,
        split_follow: 0.5,
        write_faces: 1000,
        dive_lead: 0.0,
        aside_follow: 0.0,
        ahead: 0.0,
    }
}

/// A drone hovering 1 over the point below (the origin), levels drawable to finest, level d's tiles 1/2^d (radius 4 of
/// them: level d's window 4/2^d), no fade band (every level shows all its colors), outlines only far below
fn tick(drawable: i64, plain: i64, finest: i64) -> Tick {
    let levels = drawable..=finest;
    Tick {
        height: 1.0,
        foot: [0.0; 3],
        foot_soon: [0.0; 3],
        camera_soon: [0.0, 0.0, 1.0],
        velocity: [0.0; 3],
        speed: 0.0,
        flown: 0.0,
        descent: 0.0,
        floor_wait: 0.1,
        sight: 100.0,
        sight_ahead: 100.0,
        px0: 50.0,
        finest,
        plain,
        drawable,
        first_level: drawable,
        shrink: levels.clone().map(|d| 0.5f64.powi(d as i32)).collect(),
        across: levels.clone().map(|d| 4.0 * 0.5f64.powi(d as i32)).collect(),
        outline_within: levels.map(|d| 0.5 * 0.5f64.powi(d as i32)).collect(),
        fade: vec![],
        min_bar_px: 1.0,
        cost_coarse: 1.0,
        cost_plain: 1.0,
    }
}

/// A build centered under the drone, its window wide, showing shown
fn record(window: f64, shown: f64, coarse: bool, cover: bool) -> Record {
    Record {
        center: [0.0; 3],
        camera: None,
        scale: 1.0,
        window,
        shown,
        coarse,
        cover,
        empty: false,
        split_height: None,
        holds: None,
        urgent: None,
        faces: 10,
        held: None,
        clear: None,
    }
}

#[test]
fn a_tick_writes_what_is_short_steps_the_fade_furthest_behind_asks_for_what_is_missing_and_lets_go() {
    // Level 2 (the finest) drawn showing half its colors, level 1 not drawn but its build finished, level 0 (coarse)
    // missing, level 3 drawn from before (too fine now); builds of levels 3, 2 and 5 under way
    let drawn = vec![(2, true, record(1.5, 0.5, false, false)), (3, true, record(1.0, 1.0, false, false))];
    let ready = vec![(1, record(3.0, 1.0, false, false))];
    let decided = decide(&tick(0, 1, 2), &tunables(), drawn, ready, &[3, 2, 5]);
    // Level 0's build: worth its disc's share of the view (window 4, the drone 1 high, VIEW_REACH 8: a quarter), wanted
    // now (missing: not late), at a cost of 1; centered under the drone, reaching its window and slack (BUILD_SLACK
    // 1.5: 6)
    let priority = -0.25;
    assert_eq!(
        decided.actions,
        vec![
            // Written first: drawn short of the drone (not at all)
            Action::Write { d: 1, shown: 1.0 },
            // The level furthest behind its colors, a step: every level shows all of them (no fade band)
            Action::Recolor { d: 2, shown: 1.0 },
            Action::Ask { d: 0, shown: 1.0, coarse: true, priority, urgent: true, center: [0.0; 3], reach: 6.0 },
            Action::Free { d: 3 },
            Action::Cancel { d: 3 },
            Action::Cancel { d: 5 },
        ]
    );
    assert_eq!(decided.wanted, vec![(2, 1.0, false), (1, 1.0, false), (0, 1.0, true)]);
    assert!(!decided.covered);
}

#[test]
fn a_coarse_level_whose_bar_holds_the_view_ends_the_walk() {
    // Levels 0 and 1 coarse, both drawn and up to date; level 1's bar holds the whole view: level 0 isn't wanted
    let drawn = vec![
        (0, true, record(6.0, 1.0, true, false)),
        (1, true, record(3.0, 1.0, true, true)),
        (2, true, record(1.5, 1.0, false, false)),
    ];
    let decided = decide(&tick(0, 2, 2), &tunables(), drawn, vec![], &[]);
    assert_eq!(decided.actions, vec![Action::Free { d: 0 }]);
    assert_eq!(decided.wanted, vec![(2, 1.0, false), (1, 1.0, true)]);
    assert!(decided.covered);
}

#[test]
fn math_dist_to_the_bit() {
    // CPython 3.13's math.dist (its vector_norm(), compensated) on points where a plain square root of the sum of
    // squares comes out a bit off, as bits
    let cases: [([u64; 3], [u64; 3], u64); 6] = [
        (
            [13814570889743902982, 13809596957344515043, 4650368752495614016],
            [4593348409472805372, 13843996446009793157, 13776715360244006555],
            4650369092019439870,
        ),
        (
            [4608476599592046807, 13917779099438342515, 4737934335405659690],
            [4730017968573370992, 13851857475164274116, 4633482863080063210],
            4738150820249758262,
        ),
        (
            [4753629128407201414, 13853363358319469256, 4612281764620726272],
            [4708330998533099850, 4631948642591876276, 13976459220116147542],
            4755940753396388212,
        ),
        (
            [13982992372771946214, 13813357719754995006, 4512480164322779281],
            [4604891088166412339, 4581914970292025551, 13977037431581160005],
            4760301595445899005,
        ),
        (
            [4729749511778077420, 4609661073293424436, 4645716972284991148],
            [4620949745119800699, 4589564333936111139, 13923283670896994593],
            4729749797521166513,
        ),
        (
            [4636280524777480344, 4572338123931509879, 13969693676795454552],
            [13857818189860189352, 13947688171968423261, 4711566674883416723],
            4746367786172530642,
        ),
    ];
    for (p, q, want) in cases {
        let (p, q) = (p.map(f64::from_bits), q.map(f64::from_bits));
        assert_eq!(py_dist(p, q).to_bits(), want, "math.dist({p:?}, {q:?})");
        let naive = (0..3).map(|k| (p[k] - q[k]) * (p[k] - q[k])).sum::<f64>().sqrt();
        assert_ne!(naive.to_bits(), want);
    }
}

/// A float written as its 64 bits, a point as three, a list as many; None for null
fn float(value: &Value) -> f64 {
    f64::from_bits(value.as_u64().unwrap())
}

fn point(value: &Value) -> [f64; 3] {
    [float(&value[0]), float(&value[1]), float(&value[2])]
}

fn floats(value: &Value) -> Vec<f64> {
    value.as_array().unwrap().iter().map(float).collect()
}

fn maybe<T>(value: &Value, of: impl Fn(&Value) -> T) -> Option<T> {
    if value.is_null() { None } else { Some(of(value)) }
}

fn int(value: &Value) -> i64 {
    value.as_i64().unwrap()
}

/// A record as the binding takes it: (center, camera or None, scale, window, shown, coarse, cover, empty,
/// split_height, holds, urgent, faces)
fn recorded(v: &Value) -> Record {
    Record {
        center: point(&v[0]),
        camera: maybe(&v[1], point),
        scale: float(&v[2]),
        window: float(&v[3]),
        shown: float(&v[4]),
        coarse: v[5].as_bool().unwrap(),
        cover: v[6].as_bool().unwrap(),
        empty: v[7].as_bool().unwrap(),
        split_height: maybe(&v[8], float),
        holds: maybe(&v[9], float),
        urgent: maybe(&v[10], float),
        faces: int(&v[11]),
        held: None,
        clear: None,
    }
}

/// A tick as the binding takes it (floor_decide's tick)
fn recorded_tick(v: &Value) -> Tick {
    Tick {
        height: float(&v[0]),
        foot: point(&v[1]),
        foot_soon: point(&v[2]),
        camera_soon: point(&v[3]),
        velocity: point(&v[4]),
        speed: float(&v[5]),
        flown: float(&v[6]),
        descent: float(&v[7]),
        floor_wait: float(&v[8]),
        sight: float(&v[9]),
        sight_ahead: float(&v[10]),
        px0: float(&v[13]),
        finest: int(&v[14]),
        plain: int(&v[15]),
        drawable: int(&v[16]),
        first_level: int(&v[16]),
        shrink: floats(&v[17]),
        across: floats(&v[17]).iter().map(|shrink| float(&v[11]) * float(&v[12]) * shrink).collect(),
        outline_within: floats(&v[18]),
        fade: floats(&v[19]),
        min_bar_px: float(&v[20]),
        cost_coarse: float(&v[21]),
        cost_plain: float(&v[22]),
    }
}

fn recorded_tunables(v: &Value) -> Tunables {
    Tunables {
        fade_steps: float(&v[0]),
        fade_grain: float(&v[1]),
        fade_hold: float(&v[2]),
        ink: float(&v[3]),
        urgent_share: float(&v[4]),
        refresh: float(&v[5]),
        view_reach: float(&v[6]),
        urgency_time: float(&v[7]),
        build_slack: float(&v[8]),
        overbuilt: float(&v[9]),
        split_follow: float(&v[10]),
        write_faces: int(&v[11]),
        dive_lead: 0.0,
        aside_follow: 0.0,
        ahead: 0.0,
    }
}

#[test]
fn ticks_recorded_in_flight_decide_as_the_add_on_did() {
    let path = common::vectors("settle.json");
    let whole: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let cases = whole["cases"].as_array().unwrap();
    assert!(cases.len() >= 40);
    let mut asks = 0;
    for (number, case) in cases.iter().enumerate() {
        let drawn = case["drawn"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| (int(&e[0]), e[1].as_bool().unwrap(), recorded(&e[2])))
            .collect();
        let ready = case["ready"].as_array().unwrap().iter().map(|e| (int(&e[0]), recorded(&e[1]))).collect();
        let jobs: Vec<i64> = case["jobs"].as_array().unwrap().iter().map(int).collect();
        let decided = decide(&recorded_tick(&case["tick"]), &recorded_tunables(&case["tunables"]), drawn, ready, &jobs);
        // The add-on's: its writes, recolors and requests in order, the rest as sets
        let ordered: Vec<Action> = case["ordered"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| match a[0].as_str().unwrap() {
                "write" => Action::Write { d: int(&a[1]), shown: float(&a[2]) },
                "recolor" => Action::Recolor { d: int(&a[1]), shown: float(&a[2]) },
                _ => Action::Ask {
                    d: int(&a[1]),
                    shown: float(&a[2]),
                    coarse: a[3].as_bool().unwrap(),
                    priority: float(&a[4]),
                    urgent: a[5].as_bool().unwrap(),
                    center: point(&a[6]),
                    reach: float(&a[7]),
                },
            })
            .collect();
        asks += ordered.iter().filter(|a| matches!(a, Action::Ask { .. })).count();
        let got: Vec<Action> = decided
            .actions
            .iter()
            .filter(|a| matches!(a, Action::Write { .. } | Action::Recolor { .. } | Action::Ask { .. }))
            .cloned()
            .collect();
        assert_eq!(got, ordered, "case {number}: writes, recolors and requests");
        let set = |kind: fn(&Action) -> Option<i64>| {
            let mut found: Vec<i64> = decided.actions.iter().filter_map(kind).collect();
            found.sort();
            found
        };
        let want = |key: &str| case[key].as_array().unwrap().iter().map(int).collect::<Vec<i64>>();
        assert_eq!(
            set(|a| if let Action::Cancel { d } = a { Some(*d) } else { None }),
            want("cancel"),
            "case {number}: cancels"
        );
        assert_eq!(
            set(|a| if let Action::Drop { d } = a { Some(*d) } else { None }),
            want("drop"),
            "case {number}: drops"
        );
        assert_eq!(
            set(|a| if let Action::Free { d } = a { Some(*d) } else { None }),
            want("free"),
            "case {number}: frees"
        );
        assert_eq!(decided.covered, case["covered"].as_bool().unwrap(), "case {number}: covered");
    }
    assert!(asks > 100, "the recorded ticks ask for builds");
}

#[test]
fn a_level_built_to_hold_is_asked_again_only_once_the_dive_has_outrun_it_or_left_its_course() {
    // Level 0's cells far bigger than the sight, which comes in with the drone (100 of its heights); its build made
    // with the drone 1 high, reaching the sight and half as much again. As a build is cut today (for the drone where it
    // is: due again under SPLIT_FOLLOW of the half height its bars were cut for, and once it reaches OVERBUILT times
    // past what's wanted) it's asked again a quarter as high. Made to hold (BuildAsk::held(): its camera down the
    // drone's course, here straight down, 64 times nearer the surface) it's kept as many times further past its
    // window and is due by height only where the part under the drone is cut for one twice as high: not till the
    // drone is 256 times lower
    let dived = |height: f64, aside: f64| Tick {
        height,
        foot: [aside, 0.0, 0.0],
        foot_soon: [aside, 0.0, 0.0],
        camera_soon: [aside, 0.0, height],
        sight: 100.0 * height,
        sight_ahead: 100.0 * height,
        across: vec![4e6, 2e6],
        outline_within: vec![1e9; 2],
        ..tick(0, 1, 1)
    };
    // (its outlines cut for the camera it was built for, as a coarse level's are: the drone always within their reach)
    let built = |times: f64| Record {
        split_height: Some(0.5),
        camera: Some([0.0, 0.0, 1.0 / times]),
        held: (times > 1.0).then_some(Held {
            from: [0.0, 0.0, 1.0],
            camera: [0.0, 0.0, 1.0 / times],
            times,
            share: 0.5,
        }),
        ..record(150.0, 1.0, true, false)
    };
    let asked = |height: f64, aside: f64, times: f64| {
        let decided = decide(&dived(height, aside), &tunables(), vec![(0, true, built(times))], vec![], &[]);
        decided.actions.iter().any(|action| matches!(action, Action::Ask { d: 0, .. }))
    };
    assert!(!asked(0.3, 0.0, 1.0) && asked(0.24, 0.0, 1.0), "as it's cut today: again a quarter as high");
    for lower in [8.0, 64.0, 250.0] {
        assert!(asked(1.0 / lower, 0.0, 1.0), "as it's cut today, the drone {lower} times lower");
        assert!(!asked(1.0 / lower, 0.0, 64.0), "held, the drone {lower} times lower");
    }
    assert!(asked(1.0 / 260.0, 0.0, 64.0), "held, the drone 260 times lower");
    // Off its course, the drone 8 times lower over a point as far from where the build's camera is as it was high
    // when the build was made: the part under it is cut for a drone 4 times higher, and it's asked again. No sooner
    // than a build not held would be (a drone 3 times lower), and not for a point within twice its height
    assert!(asked(1.0 / 8.0, 1.0, 64.0), "held, the drone 8 times lower and far off its course");
    assert!(!asked(1.0 / 3.0, 1.0, 64.0), "held, the drone 3 times lower and far off its course");
    assert!(!asked(1.0 / 8.0, 0.2, 64.0), "held, the drone 8 times lower and near its course");
    // Levelling off (aside_follow a fifth): the part under the drone cut for one five times higher, it's asked again,
    // made to hold or not, and no nearer than that. With none it's kept however far aside, to its window's end
    let asked_aside = |aside: f64, times: f64, aside_follow: f64| {
        let tunables = Tunables { aside_follow, ..tunables() };
        let decided = decide(&dived(0.6, aside), &tunables, vec![(0, true, built(times))], vec![], &[]);
        decided.actions.iter().any(|action| matches!(action, Action::Ask { d: 0, .. }))
    };
    for times in [1.0, 64.0] {
        assert!(asked_aside(6.5, times, 0.2), "{times} times held, flown well aside of where it was built");
        assert!(!asked_aside(5.5, times, 0.2), "{times} times held, flown a little aside of where it was built");
        assert!(!asked_aside(80.0, times, 0.0), "{times} times held, no aside_follow");
    }
}

/// A level with cells left out for being too small is built again once the eye or the point below has come as far as one
/// could be wanted from, in the build's own units; no sooner
#[test]
fn a_level_with_cells_left_out_is_built_again_before_one_is_wanted() {
    let asked = |height: f64, aside: f64, clear: Option<[f64; 2]>| {
        let (foot, camera) = ([aside, 0.0, 0.0], [aside, 0.0, height]);
        let tick = Tick { foot, foot_soon: foot, camera_soon: camera, ..tick(0, 1, 1) };
        let clear = clear.map(|[eye, foot]| Clear { eye: ([0.0, 0.0, 1.0], eye), foot: ([0.0; 3], foot), short: None });
        let built = Record { camera: Some([0.0, 0.0, 1.0]), scale: 2.0, clear, ..record(4.0, 1.0, true, false) };
        let decided = decide(&tick, &tunables(), vec![(0, true, built)], vec![], &[]);
        decided.actions.iter().any(|action| matches!(action, Action::Ask { d: 0, .. }))
    };
    let clear = Some([0.25, 0.1]);
    assert!(!asked(1.0, 0.0, clear) && !asked(1.4, 0.0, clear) && !asked(0.6, 0.0, clear));
    assert!(asked(1.6, 0.0, clear) && asked(0.4, 0.0, clear));
    assert!(!asked(1.0, 0.19, clear) && asked(1.0, 0.21, clear));
    assert!(!asked(1.6, 0.21, None) && !asked(0.4, 0.0, None));
}

/// A dive of 4.3 heights a second to levels 6 and on, a build half a second in landing: level 4's bars 2.5 px wide,
/// level 5's 1.25, showing nothing yet (they fade in from 1 to 5), level 6's (the finest) 1 px in 0.11 s, level 7's in
/// 0.27, 8's in 0.43, 9's in 0.6
fn diving() -> Tick {
    let levels = 0..=10;
    Tick {
        px0: 40.0,
        fade: vec![1.0, 5.0],
        descent: -4.3,
        floor_wait: 0.5,
        shrink: levels.clone().map(|d| 0.5f64.powi(d)).collect(),
        across: levels.clone().map(|d| 4.0 * 0.5f64.powi(d)).collect(),
        outline_within: levels.map(|d| 0.5 * 0.5f64.powi(d)).collect(),
        ..tick(0, 0, 6)
    }
}

#[test]
fn a_dive_builds_the_levels_it_comes_to_within_a_builds_wait_and_keeps_those_under_way() {
    let built = |d: i64, shown: f64| record(6.0 * 0.5f64.powi(d as i32), shown, false, false);
    let drawn = || (0..=4).map(|d| (d, true, built(d, 1.0))).collect::<Vec<_>>();
    // (levels asked for, the most pressing first; and cancelled, of those under way)
    let dive = |ahead: f64, tick: &Tick, ready: Vec<(i64, Record)>, jobs: &[i64]| {
        let decided = decide(tick, &Tunables { ahead, ..tunables() }, drawn(), ready, jobs);
        assert_eq!(decided.wanted.iter().map(|w| w.0).collect::<Vec<_>>(), [4, 3, 2, 1, 0]);
        let mut asked: Vec<(f64, i64)> = Vec::new();
        let (mut cancelled, mut dropped) = (Vec::new(), Vec::new());
        for action in &decided.actions {
            match *action {
                Action::Ask { d, priority, shown, .. } => {
                    assert_eq!(shown, 0.0, "level {d} doesn't show yet");
                    asked.push((priority, d));
                }
                Action::Cancel { d } => cancelled.push(d),
                Action::Drop { d } => dropped.push(d),
                _ => {}
            }
        }
        asked.sort_by(|a, b| a.0.total_cmp(&b.0));
        (asked.into_iter().map(|(_, d)| d).collect::<Vec<_>>(), cancelled, dropped)
    };
    // The one after the finest shown is wanted at once, the others as they come; none half a second and more off
    assert_eq!(dive(1.0, &diving(), vec![], &[]), (vec![5, 6, 7, 8], vec![], vec![]));
    // As it was: the finest alone, and level 5's build, under way as level 6 became the finest, thrown away, though
    // it's the next to show
    assert_eq!(dive(0.0, &diving(), vec![], &[5, 6]), (vec![6], vec![5], vec![]));
    // Under way it's kept, and a finished one too, till they show, or the drone is up again far enough
    let ready = || vec![(8, built(8, 0.0))];
    assert_eq!(dive(1.0, &diving(), ready(), &[5, 6, 11]), (vec![5, 6, 7], vec![11], vec![]));
    // Hovering or climbing, the finest alone; what was built ahead of the dive is kept
    let still = Tick { descent: 0.0, ..diving() };
    assert_eq!(dive(1.0, &still, ready(), &[5]), (vec![6], vec![], vec![]));
    let higher = Tick { finest: 3, shrink: vec![0.5; 8], across: vec![2.0; 8], ..still };
    let decided = decide(&higher, &Tunables { ahead: 1.0, ..tunables() }, vec![], ready(), &[8]);
    assert!(decided.actions.contains(&Action::Drop { d: 8 }) && decided.actions.contains(&Action::Cancel { d: 8 }));
}

#[test]
fn a_level_drawn_from_a_build_that_ends_short_of_the_point_below_is_absent() {
    // Levels 0 to 2 drawn, their builds reaching 6, 3 and 1.5 round the origin (level 2's told in units half as big)
    let absent = |aside: f64| {
        let foot = [aside, 0.0, 0.0];
        let drawn = vec![
            (0, true, record(6.0, 1.0, true, false)),
            (1, true, record(3.0, 1.0, false, false)),
            (2, true, Record { scale: 0.5, ..record(3.0, 1.0, false, false) }),
        ];
        // (level 3, wanted and not drawn at all, isn't told of: records say so)
        decide(&Tick { foot, foot_soon: foot, ..tick(0, 1, 3) }, &tunables(), drawn, vec![], &[]).absent
    };
    assert_eq!(absent(0.0), [0i64; 0]);
    assert_eq!(absent(1.4), [0i64; 0], "due again (its window past its build's end), and there");
    assert_eq!(absent(1.6), [2]);
    assert_eq!(absent(3.1), [1, 2]);
    assert_eq!(absent(5.0), [1, 2]);
    assert_eq!(absent(6.5), [0, 1, 2]);
}

#[test]
fn while_a_level_has_no_build_the_others_are_renewed_a_few_at_a_time() {
    // Levels 0 to 3 built, due again all at once
    let built = |d: i64| d < 4;
    let renewals = [(3, 0.0), (2, -0.1), (1, -0.3), (0, -0.2)];
    let held_back = |asked: &[(i64, f64)], under_way: &[i64], most| renewals_held_back(asked, under_way, built, most);
    // Every level built, all go
    assert_eq!(held_back(&renewals, &[], 1), [0i64; 0]);
    assert_eq!(held_back(&renewals, &[0, 3], 1), [0i64; 0]);
    // Level 4 without one, asked for in the same tick or under way: the most pressing go, the others wait their turn
    let and_new: Vec<(i64, f64)> = [(4, 0.0)].into_iter().chain(renewals).collect();
    assert_eq!(held_back(&and_new, &[], 1), [0, 2, 3]);
    assert_eq!(held_back(&renewals, &[4], 1), [0, 2, 3]);
    assert_eq!(held_back(&renewals, &[4], 3), [3]);
    // One under way already is asked for again every tick while it's due, and left to it
    assert_eq!(held_back(&and_new, &[2], 1), [1, 0, 3]);
    assert_eq!(held_back(&renewals, &[2, 4], 2), [0, 3]);
    assert_eq!(held_back(&[(4, 0.0)], &[], 1), [0i64; 0]);
}
