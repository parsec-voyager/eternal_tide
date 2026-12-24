//! The drone's throttle as the host's sound follows it (Drone::throttle()): its thrust as a share of the most the
//! controls can ask for, a stick's of the map's Maximum Thrust and a thrust given outright (a gamepad's, the Quest
//! controllers') of the 100 newtons that is thirds of; under 0 backward; as it was while the panel has the controller;
//! and a follower's the pilot's.

use eternal_return_core::features::{STEP, Target};
use eternal_return_flight::drone::Drone;
use eternal_return_flight::scene::{Live, configs};
use serde_json::Value;

/// The monkey map's scene (vectors/flight: its export) in a flight mode, its Maximum Thrust so many newtons
fn live(mode: &str, most: f64) -> Live {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/flight/scene_monkey_smooth.json");
    let data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut live = Live::new(Some(data["scene"].clone()), data["rig"].clone(), configs(None), false);
    live.set("control_settings", "flight_mode", Value::String(mode.to_string())).unwrap();
    live.set("control_settings", "max_thrust", Value::from(most)).unwrap();
    live
}

/// The drone after a frame by these overrides
fn frame(live: &Live, drone: &mut Drone, keys: &[(&str, f64)]) {
    let flight = live.flight.as_ref().unwrap();
    let mut nothing = |_: [f64; 3]| -> Option<Target> { None };
    let overrides = |name: &str| keys.iter().find(|(n, _)| *n == name).map(|(_, x)| *x);
    drone.frame(flight, &flight.features, &[], &overrides, STEP, &mut nothing);
}

fn throttle(live: &Live, keys: &[(&str, f64)]) -> f64 {
    let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 10.0], 1.0);
    assert_eq!(drone.throttle(), 0.0, "nothing flown yet");
    frame(live, &mut drone, keys);
    drone.throttle()
}

#[test]
fn a_share_of_the_most_the_controls_can_ask_for() {
    for most in [20.0, 100.0, 250.0] {
        let live = live("3D", most);
        assert_eq!(throttle(&live, &[]), 0.0);
        assert!((throttle(&live, &[("throttle", 1.0)]) - 1.0).abs() < 1e-12);
        assert!((throttle(&live, &[("throttle", -1.0)]) + 1.0).abs() < 1e-12, "backward");
        // (a stick's thrust goes by its square)
        let half = throttle(&live, &[("throttle", 0.6)]);
        assert!(half > 0.2 && half < 0.4, "{half}");
        // Outright: of 100 newtons, whatever the map's own most
        assert!((throttle(&live, &[("thrust", 100.0 / 3.0)]) - 1.0 / 3.0).abs() < 1e-12);
        assert!((throttle(&live, &[("thrust", -100.0)]) + 1.0).abs() < 1e-12);
        assert_eq!(throttle(&live, &[("thrust", 150.0)]), 1.0, "never past the most");
    }
    // No backward thrust outside 3D, none pointed nowhere, and none where the map gives none
    assert_eq!(throttle(&live("ACRO", 30.0), &[("thrust", -50.0)]), 0.0);
    let nowhere = [("thrust", 50.0), ("thrust_x", 0.0), ("thrust_y", 0.0), ("thrust_z", 0.0)];
    assert_eq!(throttle(&live("ACRO", 30.0), &nowhere), 0.0);
    assert_eq!(throttle(&live("3D", 0.0), &[("throttle", 1.0)]), 0.0);
}

#[test]
fn held_with_the_controls_and_followed_with_the_flight() {
    let live = live("3D", 30.0);
    let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 10.0], 1.0);
    drone.hold_controls(true);
    frame(&live, &mut drone, &[("throttle", 1.0)]);
    let on = drone.throttle();
    assert!((on - 1.0).abs() < 1e-12);
    // The panel has the controller: it flies on, and sounds on, as it was; given back, by the stick again
    frame(&live, &mut drone, &[]);
    assert_eq!(drone.throttle(), on);
    let state = drone.state();
    drone.hold_controls(false);
    frame(&live, &mut drone, &[]);
    assert_eq!(drone.throttle(), 0.0);
    // A follower's is the pilot's; a flight logged before there was one has none
    let mut follower = Drone::new(live.flight.as_ref().ok(), [0.0; 3], 1.0);
    follower.follow(&state).unwrap();
    assert_eq!(follower.throttle(), on);
    let mut older = state.clone();
    older.as_object_mut().unwrap().remove("throttle");
    follower.follow(&older).unwrap();
    assert_eq!(follower.throttle(), 0.0);
}
