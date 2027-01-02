//! The 3D frames' builds due in a tick ([`eternal_tide_engine::frames`]) on a few levels worked out by hand: one
//! never built, one built early, one the drone has moved on from, one it hasn't; and asks recorded in flight on every
//! kind of map with frames, with the add-on's own answers (vectors/engine/frames.json).

mod common;

use eternal_tide_engine::frames::{Built, EASE, Level, Rolled, Tick, Tunables, due, eased};
use eternal_tide_engine::own_reach::Clear;

fn tunables() -> Tunables {
    Tunables { ink: 1.0, refresh: 0.001, view_reach: 8.0, urgency_time: 1.0, lead_most: 1.0, loops_stale: 9 }
}

/// A drone 1 high over the origin, flying along x at 2 a second, a build out to 4 cells ("build"), moved on from
/// after 1 ("margin"), no view's reach; a build's wait 0.1 s, costing 1 a cell squared
fn tick() -> Tick {
    Tick {
        h: 1.0,
        q: [0.0; 3],
        soon: [0.0; 3],
        camera_soon: [0.0; 3],
        velocity: [2.0, 0.0, 0.0],
        speed: 2.0,
        facing: 0.0,
        descent: 0.0,
        n: 10,
        margin: 1.0,
        build: 4.0,
        ahead: 8.0,
        first: 0,
        in_view: false,
        wait: 0.1,
        cost_cells: 1.0,
        cost_whole: 1.0,
    }
}

/// A build of level round a point x along, its cells of 1/2^level, at the identity
fn built(level: i64, x: f64) -> Built {
    Built {
        level,
        n: 10,
        radius: 4.0,
        spare: 0.0,
        center: [x, 0.0, 0.0],
        up: [0.0, 0.0, 1.0],
        cell: 0.5f64.powi(level as i32),
        offset: [0.0; 3],
        scale: 1.0,
        clear: None,
    }
}

fn level(level: i64, built: Option<Built>, early: Option<f64>) -> Level {
    Level { level, size: 0.5f64.powi(level as i32), early, first_radius: 0.0, rolled: None, built }
}

/// A level built early, wanted in `early` s, its build round a point `off` of its cells from where the drone will be then:
/// the point it's built round again, if it is
fn aimed_again(early: f64, off: f64) -> Option<f64> {
    let will_be = 2.0 * early;
    let tick = Tick { soon: [0.2, 0.0, 0.0], ..tick() };
    let found = due(&tick, &tunables(), &[level(4, Some(built(4, will_be + off / 16.0)), Some(early))]);
    found.first().map(|due| due.at.unwrap()[0])
}

/// Built early, a level is built once more just before it's wanted, if the drone won't be inside "margin" of that build
/// by then; not sooner, nor for less. (Told a tenth of a second ahead, the place was a hundred cells out in a fast dive,
/// and each level stood a frame late.)
#[test]
fn an_early_level_is_aimed_again_just_before_its_wanted() {
    assert_eq!(aimed_again(0.15, 3.0), Some(0.3));
    assert_eq!(aimed_again(0.15, 0.5), None);
    assert_eq!(aimed_again(0.5, 3.0), None);
}

#[test]
fn the_builds_due_and_their_order() {
    let levels = vec![
        // Never built: wanted now, worth its disc (4 cells of 1/2: a radius of 2, a quarter of the view 8 out)
        level(1, None, None),
        // Built round where the drone is: nothing due
        level(2, Some(built(2, 0.0)), None),
        // Built round a point 3 of its cells back (0.75 at 1/4): past "margin", due, worth what it adds
        level(3, Some(built(3, -0.375)), None),
        // Early, wanted in 0.25 s: built out to "build" round where the drone will be then (2 a second: 0.5 along)
        level(4, None, Some(0.25)),
    ];
    let found = due(&tick(), &tunables(), &levels);
    let got: Vec<(i64, f64, f64)> = found.iter().map(|d| (d.level, d.radius, d.led)).collect();
    let share = |radius_units: f64| (radius_units / 8.0) * (radius_units / 8.0);
    // Level 1: a quarter of the view at a cost of 16 (4 cells squared), wanted now
    assert_eq!(found.iter().find(|d| d.level == 1).unwrap().priority, -(share(2.0) / 1.0 / 16.0));
    // Level 4: early, round where the drone will be, its lead "margin"
    let early = found.iter().find(|d| d.level == 4).unwrap();
    assert_eq!(early.at, Some([0.5, 0.0, 0.0]));
    assert_eq!((early.radius, early.led), (4.0, 1.0));
    // Level 3: moved 3 cells of its 4 out, so it's worth its whole disc less the ring of 1 cell left in reach
    let moved = 3.0;
    let size = 0.125;
    let stake = share(4.0 * size) - share((4.0 - moved) * size);
    let needed_in = 0.0f64.max((4.0 - 1.0 - moved) * size / 2.0);
    assert_eq!(
        found.iter().find(|d| d.level == 3).unwrap().priority,
        -(stake / (1.0 + (needed_in - 0.1f64).max(0.0) / 1.0) / 16.0)
    );
    // Level 2's not due; the rest in priority order, the most worth first
    assert!(got.iter().all(|&(level, _, _)| level != 2));
    assert_eq!(found.len(), 3);
    assert!(found.windows(2).all(|w| w[0].priority <= w[1].priority));
}

#[test]
fn a_build_from_too_many_loops_ago_or_of_another_level_is_built_again() {
    let mut old = built(2, 0.0);
    old.n = 0;
    let other = built(5, 0.0);
    let found = due(&tick(), &tunables(), &[level(2, Some(old), None), level(3, Some(other), None)]);
    assert_eq!(found.iter().map(|d| d.level).collect::<Vec<_>>().len(), 2);
}

/// A float written as its 64 bits, a point as three; None for null
fn float(value: &serde_json::Value) -> f64 {
    f64::from_bits(value.as_u64().unwrap())
}

/// A level built out ahead on its own terms (Rolled): out to "build" first, then to "ahead" round a point its lead on;
/// built again once that point is its step on, whichever way the drone looks, and sooner where the flight turns sharply;
/// and one that needn't reach so far any more stays till the drone has flown what it reaches past that too
#[test]
fn a_level_rolled_along_is_built_again_by_its_step() {
    let (lead, step) = (5.0, 4.0);
    let ask = |x: f64, velocity: [f64; 3], rolled: bool, built: Option<Built>| {
        let tick = Tick { q: [x, 0.0, 0.0], soon: [x, 0.0, 0.0], velocity, ..tick() };
        let level = Level { rolled: rolled.then_some(Rolled { lead, step }), ..level(3, built, None) };
        due(&tick, &tunables(), &[level]).first().map(|due| (due.radius, due.led))
    };
    let along = [2.0, 0.0, 0.0];
    let cell = 0.125;
    assert_eq!(ask(0.0, along, true, None), Some((4.0, 1.0)));
    assert_eq!(ask(0.0, along, true, Some(built(3, 0.0))), Some((8.0, lead)));
    let far = |x: f64| Some(Built { radius: 8.0, ..built(3, x) });
    assert_eq!(ask(0.0, along, true, far(lead * cell)), None);
    assert_eq!(ask((step - 0.1) * cell, along, true, far(lead * cell)), None);
    assert_eq!(ask((step + 0.1) * cell, along, true, far(lead * cell)), Some((8.0, lead)));
    assert_eq!(ask(0.0, [1.9, 0.6, 0.0], true, far(lead * cell)), None);
    assert_eq!(ask(0.0, [0.0, 2.0, 0.0], true, far(lead * cell)), Some((8.0, lead)));
    let spare = |x: f64| Some(Built { radius: 4.0, spare: 4.0, ..built(3, x) });
    assert_eq!(ask(0.0, along, false, spare(lead * cell)), None);
    assert_eq!(ask(0.0, along, false, spare(-lead * cell)), None);
    assert_eq!(ask(0.0, along, false, spare(-5.1 * cell)), Some((4.0, 1.0)));
}

/// A level with pieces left out for being too small to see is built again once the camera has come as far as one could
/// be seen from, in its own units, wherever its foot is; no sooner
#[test]
fn a_level_with_pieces_left_out_is_built_again_before_one_could_be_seen() {
    let asked = |height: f64, clear: Option<Clear>| {
        let tick = Tick { camera_soon: [0.0, 0.0, height], ..tick() };
        let built = Built { offset: [0.0, 0.0, 2.0], scale: 4.0, clear, ..built(2, 0.0) };
        !due(&tick, &tunables(), &[level(2, Some(built), None)]).is_empty()
    };
    // (today's 10 is the build's own 2, 14 its 3)
    let eye = [0.0, 0.0, 2.0];
    let clear = Some(Clear { eye: (eye, 1.0), foot: (eye, f64::INFINITY), short: None });
    assert!(!asked(10.0, clear) && !asked(13.9, clear) && !asked(6.1, clear));
    assert!(asked(14.1, clear) && asked(5.9, clear));
    assert!(!asked(14.1, None));
}

fn point(value: &serde_json::Value) -> [f64; 3] {
    [float(&value[0]), float(&value[1]), float(&value[2])]
}

#[test]
fn asks_recorded_in_flight_come_out_as_the_add_on_rated_them() {
    // vectors/engine/frames.json: asks of the add-on's parts.rated_builds() recorded in flight on every kind of map
    // with frames (its tools/probes/frames_due_check.py, DUE_VECTORS), with its answers
    let path = common::vectors("frames.json");
    let whole: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let cases = whole["cases"].as_array().unwrap();
    assert!(cases.len() >= 40);
    let int = |v: &serde_json::Value| v.as_i64().unwrap();
    for (number, case) in cases.iter().enumerate() {
        let t = &case["tick"];
        let tick = Tick {
            h: float(&t[0]),
            q: point(&t[1]),
            soon: point(&t[2]),
            camera_soon: point(&t[2]),
            velocity: point(&t[3]),
            speed: float(&t[4]),
            facing: float(&t[5]),
            descent: float(&t[6]),
            n: int(&t[7]),
            margin: float(&t[8]),
            build: float(&t[9]),
            ahead: float(&t[10]),
            first: int(&t[11]),
            in_view: t[12].as_bool().unwrap(),
            wait: float(&t[13]),
            cost_cells: float(&t[14]),
            cost_whole: float(&t[15]),
        };
        let u = &case["tunables"];
        let tunables = Tunables {
            ink: float(&u[0]),
            refresh: float(&u[1]),
            view_reach: float(&u[2]),
            urgency_time: float(&u[3]),
            lead_most: float(&u[4]),
            loops_stale: int(&u[5]),
        };
        let levels: Vec<Level> = case["levels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| Level {
                level: int(&l[0]),
                size: float(&l[1]),
                early: if l[2].is_null() { None } else { Some(float(&l[2])) },
                first_radius: float(&l[3]),
                rolled: None,
                built: if l[4].is_null() {
                    None
                } else {
                    let b = &l[4];
                    Some(Built {
                        level: int(&b[0]),
                        n: int(&b[1]),
                        radius: float(&b[2]),
                        spare: 0.0,
                        center: point(&b[3]),
                        up: point(&b[4]),
                        cell: float(&b[5]),
                        offset: point(&b[6]),
                        scale: float(&b[7]),
                        clear: None,
                    })
                },
            })
            .collect();
        let found = due(&tick, &tunables, &levels);
        let wanted: Vec<(u64, i64, u64, u64, Option<[u64; 3]>)> = case["due"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| {
                let at = if d[4].is_null() { None } else { Some([0, 1, 2].map(|k| d[4][k].as_u64().unwrap())) };
                (d[0].as_u64().unwrap(), int(&d[1]), d[2].as_u64().unwrap(), d[3].as_u64().unwrap(), at)
            })
            .collect();
        let got: Vec<(u64, i64, u64, u64, Option<[u64; 3]>)> = found
            .iter()
            .map(|d| {
                (d.priority.to_bits(), d.level, d.radius.to_bits(), d.led.to_bits(), d.at.map(|a| a.map(f64::to_bits)))
            })
            .collect();
        // The same builds in the same order, each number the same to the last place but one: recorded on macOS, whose
        // expm1 and pow are a last bit off other platforms' now and then (as numbers::power()'s vectors)
        let near = |a: u64, b: u64| (a as i64 - b as i64).abs() <= 1;
        let points = |a: Option<[u64; 3]>, b: Option<[u64; 3]>| match (a, b) {
            (Some(a), Some(b)) => (0..3).all(|k| near(a[k], b[k])),
            (a, b) => a.is_none() && b.is_none(),
        };
        let same = got.len() == wanted.len()
            && got
                .iter()
                .zip(&wanted)
                .all(|(g, w)| g.1 == w.1 && near(g.0, w.0) && near(g.2, w.2) && near(g.3, w.3) && points(g.4, w.4));
        assert!(same, "case {number}:\n got {got:?}\nwant {wanted:?}");
    }
}

/// A level built again where its cells are several times another size reaches there by small steps, whichever way, then
/// stays; its first build starts no more than a step over the size it was wanted at, and never over its own cells
#[test]
fn a_levels_reach_is_eased_to_its_cells() {
    for own in [2.6, 0.4, 1.1, 1.0] {
        let (mut last, mut steps) = (1.0, 0);
        while last != own {
            let next = eased(Some(last), 1.0, own);
            assert!(next / last <= EASE * 1.000_001 && last / next <= EASE * 1.000_001, "{last} to {next}");
            assert!((own - next).abs() < (own - last).abs(), "{last} to {next}, not toward {own}");
            (last, steps) = (next, steps + 1);
        }
        assert!(steps <= 6, "{steps} builds to {own}");
        assert_eq!(eased(Some(last), 1.0, own), own);
    }
    assert_eq!(eased(None, 1.0, 5.0), EASE);
    assert_eq!(eased(None, 1.0, 0.5), 0.5);
    // (no size to go by: its own)
    assert_eq!(eased(None, f64::NAN, 5.0), 5.0);
    assert_eq!(eased(Some(f64::NAN), f64::NAN, 5.0), 5.0);
}
