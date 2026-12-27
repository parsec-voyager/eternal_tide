//! A logged flight's states put on a smooth curve (drone.rs's state_between(): a movie of the flight, more pictures a
//! second than its log has states): through every state, a dive's height kept for its size, an orbit's over a globe,
//! across a world's change and a scene's loops and wraps, and as it was flown.

use eternal_return_core::features::Target;
use eternal_return_flight::drone::{Drone, Placing, flight_state, scene_jump, state_between};
use eternal_return_flight::scene::{Live, configs};
use serde_json::{Value, json};

const DT: f64 = 1.0 / 60.0;

/// The time between two of a flight log's states, in frames (main.gd's FLIGHT_STATE: over a tenth of a second)
const LOGGED: usize = 7;

fn number(value: &Value) -> f64 {
    value.as_str().and_then(|text| text.parse().ok()).expect("a float written as text")
}

fn position(state: &Value) -> [f64; 3] {
    [0, 1, 2].map(|k| number(&state["drone"]["position"][k]))
}

fn scale(state: &Value) -> f64 {
    number(&state["drone"]["scale"])
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    [0, 1, 2].map(|k| (a[k] - b[k]).powi(2)).iter().sum::<f64>().sqrt()
}

/// A drone's state there, at that size, in that world
fn state(world: &str, position: [f64; 3], scale: f64) -> String {
    flight_state("surface", "plane", &Drone::new(None, position, scale), json!(world), (None, false))
}

fn between(
    states: &[(f64, String)],
    at: f64,
    place: &mut dyn FnMut(&Value, &Value, f64) -> Option<Placing>,
) -> (Value, String) {
    between_round(states, at, None, place)
}

/// The same on a map with a center there
fn between_round(
    states: &[(f64, String)],
    at: f64,
    center: Option<[f64; 3]>,
    place: &mut dyn FnMut(&Value, &Value, f64) -> Option<Placing>,
) -> (Value, String) {
    let states: Vec<(f64, &str)> = states.iter().map(|(time, text)| (*time, text.as_str())).collect();
    let text = state_between(&states, at, center, place);
    (serde_json::from_str(&text).unwrap(), text)
}

/// No state may need placing
fn same_world(_: &Value, _: &Value, _: f64) -> Option<Placing> {
    panic!("states of one world placed")
}

/// A turning climb, and how big the drone is on it
fn climb(t: f64) -> ([f64; 3], f64) {
    ([20.0 * t.cos(), 20.0 * t.sin(), 3.0 + t * t], (0.8 * t).exp())
}

/// Its states at a log's uneven times
fn climbing(world: impl Fn(usize) -> &'static str) -> Vec<(f64, String)> {
    [0.0, 0.1, 0.22, 0.31, 0.45, 0.55]
        .iter()
        .enumerate()
        .map(|(k, &t)| {
            let (position, scale) = climb(t);
            (t, state(world(k), position, scale))
        })
        .collect()
}

#[test]
fn the_curve_goes_through_every_state_with_no_corner() {
    let states = climbing(|_| "w");
    let at = |t: f64| {
        let from = states.iter().rposition(|(time, _)| *time <= t).unwrap().saturating_sub(1);
        let (state, _) = between(&states[from..(from + 4).min(states.len())], t, &mut same_world);
        (position(&state), scale(&state))
    };
    for (t, _) in &states[1..5] {
        let ((here, size), (truth, true_size)) = (at(*t), climb(*t));
        assert!(apart(here, truth) < 1e-9 && (size / true_size - 1.0).abs() < 1e-9, "at {t}: {here:?}, not {truth:?}");
        // (its velocity just before a state and just after it: a corner's would part by about a meter a second here)
        let step = 1e-5;
        let (before, after) = (at(t - step).0, at(t + step).0);
        let turn = [0, 1, 2].map(|k| (after[k] - 2.0 * here[k] + before[k]) / step);
        assert!(apart(turn, [0.0; 3]) < 0.05, "a corner at {t}: {turn:?}");
    }
    // Between them, off the way flown by a small part of what a straight line is
    let (mut worst, mut straight) = (0.0f64, 0.0f64);
    for k in 1..4 {
        let (from, to) = (states[k].0, states[k + 1].0);
        for share in [0.25, 0.5, 0.75] {
            let t = from + share * (to - from);
            let (truth, (a, b)) = (climb(t).0, (climb(from).0, climb(to).0));
            worst = worst.max(apart(at(t).0, truth));
            straight = straight.max(apart([0, 1, 2].map(|k| a[k] + share * (b[k] - a[k])), truth));
        }
    }
    assert!(worst < 0.15 * straight, "{worst} off, a straight line {straight}");
}

/// Its own velocity goes by the curve too, not the nearest state's held till the next's (a movie's velocity marker
/// jumped nine times a second), and it's the drone's own: the same whatever units its world is in
#[test]
fn the_velocity_goes_on_evenly() {
    // (turning at a radian a second, faster and faster)
    let flown = |t: f64| [30.0 * t.cos(), 30.0 * t.sin(), 4.0 + 10.0 * t * t];
    let given = |(t, text): &(f64, String)| {
        let mut state: Value = serde_json::from_str(text).unwrap();
        state["drone"]["velocity"] = json!(flown(*t).map(|x| x.to_string()));
        (*t, state.to_string())
    };
    for worlds in [["w"; 6], ["w", "w", "w", "x", "x", "x"]] {
        let states: Vec<_> = climbing(|k| worlds[k]).iter().map(given).collect();
        let at = |t: f64| {
            let from = states.iter().rposition(|(time, _)| *time <= t).unwrap().saturating_sub(1);
            let near = &states[from..(from + 4).min(states.len())];
            let (state, _) = between(near, t, &mut |_, _, _| Some(([5.0, -3.0, 2.0], 64.0)));
            [0, 1, 2].map(|k| number(&state["drone"]["velocity"][k]))
        };
        for k in 0..100 {
            let t = 0.1 + 0.35 * f64::from(k) / 100.0;
            assert!(apart(at(t), flown(t)) < 0.03, "at {t}: {:?}, not {:?}", at(t), flown(t));
        }
    }
}

#[test]
fn a_dives_height_goes_as_the_drones_size() {
    // Auto scale's dive: the drone always five of its sizes over the ground, 30 times smaller every tenth of a second
    let states: Vec<_> = (0..4)
        .map(|k| {
            let size = 30f64.powi(-k);
            (0.1 * k as f64, state("w", [0.0, 0.0, 5.0 * size], size))
        })
        .collect();
    for k in 1..20 {
        let (now, _) = between(&states, 0.1 + 0.005 * k as f64, &mut same_world);
        let heights = position(&now)[2] / scale(&now);
        assert!((heights - 5.0).abs() < 1e-6, "{heights} of its sizes up, not 5");
    }
}

#[test]
fn an_orbit_keeps_its_height_over_a_globe() {
    // Three of its sizes over a globe, orbiting at 1.5 radians a second as it sinks to two: the height by the drone's
    // place from the ground's point under the start, the center a radius below that
    let mut straight = 0.0f64;
    for radius in [1e3, 1e6, 1e9, 1e12] {
        let sunk = |t: f64| 3.0 - 2.0 * t;
        let at = |t: f64| {
            let (turn, out) = (1.5 * t, radius + sunk(t));
            // (cos - 1 without its cancellation: the drone stays near the start, as a state's place does its anchor)
            [out * turn.sin() * 0.6, out * turn.sin() * 0.8, sunk(t) - 2.0 * out * (0.5 * turn).sin().powi(2)]
        };
        let height = |p: [f64; 3]| {
            let aside = p[0] * p[0] + p[1] * p[1];
            let up = radius + p[2];
            p[2] + aside / ((up * up + aside).sqrt() + up)
        };
        let states: Vec<_> = (0..4).map(|k| 0.1 * k as f64).map(|t| (t, state("w", at(t), 1.0))).collect();
        let rounded = radius * 1e-15; // (a float's last digit there, some times over)
        for k in 1..20 {
            let t = 0.1 + 0.005 * k as f64;
            let round = |center| position(&between_round(&states, t, center, &mut same_world).0);
            let now = height(round(Some([0.0, 0.0, -radius])));
            assert!((now - sunk(t)).abs() < 1e-4 + rounded, "a globe of {radius}: {now} up at {t}, not {}", sunk(t));
            straight = straight.max((height(round(None)) - sunk(t)).abs());
        }
    }
    assert!(straight > 1e6, "on straight lines it was only {straight} off");
}

#[test]
fn a_center_near_the_drone_changes_nothing() {
    // (a small thing flown past, or through: the course isn't an orbit's, and a line bent round a point on it breaks)
    let states = climbing(|_| "w");
    for t in [0.12, 0.17, 0.2] {
        let plain = between(&states[..4], t, &mut same_world).1;
        assert_eq!(between_round(&states[..4], t, Some([19.0, 1.0, 3.0]), &mut same_world).1, plain);
    }
}

#[test]
fn states_are_carried_across_a_worlds_change() {
    // The same climb with its third state on written in another world's numbers: the same curve, in the nearest's world
    let (offset, bigger) = ([4.0, -7.0, 0.5], 8.0);
    let one = climbing(|_| "w");
    let two: Vec<_> = climbing(|k| if k < 2 { "w" } else { "x" })
        .into_iter()
        .enumerate()
        .map(|(k, (t, text))| {
            if k < 2 {
                return (t, text);
            }
            let (p, size) = climb(t);
            (t, state("x", [0, 1, 2].map(|a| offset[a] + bigger * p[a]), bigger * size))
        })
        .collect();
    let mut place = |from: &Value, to: &Value, _: f64| match (from["world"].as_str()?, to["world"].as_str()?) {
        ("w", "x") => Some((offset, bigger)),
        ("x", "w") => Some((offset.map(|x| -x / bigger), 1.0 / bigger)),
        _ => panic!("states of one world placed"),
    };
    for (t, world) in [(0.12, "w"), (0.15, "w"), (0.17, "x"), (0.21, "x"), (0.25, "x")] {
        let from = usize::from(t > 0.22);
        let (plain, _) = between(&one[from..from + 4], t, &mut same_world);
        let (now, _) = between(&two[from..from + 4], t, &mut place);
        assert_eq!(now["world"], world, "at {t}");
        let (mut p, mut size) = (position(&plain), scale(&plain));
        if world == "x" {
            (p, size) = ([0, 1, 2].map(|a| offset[a] + bigger * p[a]), bigger * size);
        }
        assert!(apart(position(&now), p) < 1e-9 * bigger && (scale(&now) / size - 1.0).abs() < 1e-9, "at {t}");
    }
    // With no way to place them, the nearest state as it is
    let (_, held) = between(&two[..4], 0.15, &mut |_, _, _| None);
    assert_eq!(held, two[1].1);
    // And one state unread, or none after the moment
    assert_eq!(between(&two[4..], 2.0, &mut same_world).1, two[5].1);
}

/// The monkey map's scene (vectors/flight: its export; it loops by 8), or wrapped: a space 6 wide instead, the drone's
/// size its own
fn live(wrapped: bool) -> Live {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/flight/scene_monkey_smooth.json");
    let data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut live = Live::new(Some(data["scene"].clone()), data["rig"].clone(), configs(None), false);
    if wrapped {
        for (prop, value) in [("wrap", json!(true)), ("wrap_range", json!([-3.0, 3.0])), ("auto_scale", json!(false))] {
            live.set("control_settings", prop, value).unwrap();
        }
    }
    live
}

/// A flight recorded every frame, and the same from the states a log keeps of it: how far off the curve is at worst
/// (of the drone's sizes), of its size too, and how many of the core's jumps were flown through
fn flown(live: &Live, held: impl Fn(usize, &str) -> Option<f64>) -> (f64, f64, u64) {
    let flight = live.flight.as_ref().unwrap();
    let mut selected = |_: [f64; 3]| -> Option<Target> {
        let (origin, rotation) = ([0.0; 3], [1.0, 0.0, 0.0, 0.0]);
        Some(Target { origin, nearest: None, surface_only: false, rotation, selection: 1 })
    };
    let mut drone = Drone::new(Some(flight), [0.0, 0.0, 2.5], 1.0);
    let recorded: Vec<String> = (0..1200)
        .map(|k| {
            drone.frame(flight, &flight.features, &[], &|name: &str| held(k, name), DT, &mut selected);
            flight_state("scene", "monkey", &drone, Value::Null, (None, false))
        })
        .collect();
    let jumps = |state: &str| serde_json::from_str::<Value>(state).unwrap()["drone"]["jumps"].as_u64().unwrap();
    let logged: Vec<(f64, String)> =
        recorded.iter().enumerate().step_by(LOGGED).map(|(k, text)| (k as f64, text.clone())).collect();
    let (mut worst, mut worst_size) = (0.0f64, 0.0f64);
    for (k, text) in recorded.iter().enumerate().skip(LOGGED).take(1200 - 3 * LOGGED) {
        let from = k / LOGGED - 1;
        let mut jump =
            |from: &Value, to: &Value, frames: f64| scene_jump(&flight.features, from, to, frames * DT, &mut selected);
        let (now, _) = between(&logged[from..from + 4], k as f64, &mut jump);
        // (the flight's own state then, on the same side of a jump as the curve's: the jump falls on another frame)
        let truth: Value = serde_json::from_str(text).unwrap();
        let (offset, bigger) = jump(&truth, &now, 0.0).unwrap();
        let there = [0, 1, 2].map(|a| offset[a] + bigger * position(&truth)[a]);
        worst = worst.max(apart(position(&now), there) / scale(&now));
        worst_size = worst_size.max((scale(&now) / (bigger * scale(&truth))).ln().abs());
    }
    (worst, worst_size, jumps(recorded.last().unwrap()) - jumps(&recorded[0]))
}

#[test]
fn a_scenes_loops_are_flown_through() {
    // Shrinking by the scale control through the scene's loops (the drone 8 times bigger at once, 8 times as far from
    // what's selected), the sticks moving
    let live = live(false);
    let (off, size, loops) = flown(&live, |k, name| match name {
        "scale" => Some(-1.0),
        "throttle" => Some(0.3 * (k as f64 * 0.02).sin()),
        "yaw" => Some(0.4 * (k as f64 * 0.013).cos()),
        _ => None,
    });
    assert!(loops > 3, "{loops} loops");
    assert!(off < 0.05 && size < 0.01, "{off} of its sizes off its way, its size by {size}");
}

#[test]
fn a_scenes_wraps_are_flown_through() {
    // (at up to 30 meters a second: over half the space between two of a log's states)
    let live = live(true);
    let (off, size, wraps) = flown(&live, |k, name| match name {
        "pitch" => Some(0.3 * (k as f64 * 0.01).sin()),
        "throttle" => Some(0.8),
        "roll" => Some(0.2),
        _ => None,
    });
    assert!(wraps > 3, "{wraps} wraps");
    assert!(off < 0.05 && size < 0.01, "{off} of its sizes off its way, its size by {size}");
}
