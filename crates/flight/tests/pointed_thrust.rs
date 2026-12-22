//! The thrust pointed ("thrust_x", "thrust_y", "thrust_z" among the overrides, in the drone camera's axes: the Quest
//! controllers' pointed throttle): the drone is pushed the way it's pointed as the camera has it, not along its own up,
//! turned as it would have been, whatever its flight mode; pointed nowhere it isn't pushed at all.

use eternal_return_core::features::{STEP, Target};
use eternal_return_flight::drone::Drone;
use eternal_return_flight::scene::{Live, configs};
use serde_json::Value;

/// The monkey map's scene (vectors/flight: its export) in a flight mode, with no gravity, its camera tilted on the
/// drone by some 50 degrees (the export's looks along the thrust, where the camera's back is the drone's own way)
fn live(mode: &str) -> Live {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/flight/scene_monkey_smooth.json");
    let data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut live = Live::new(Some(data["scene"].clone()), data["rig"].clone(), configs(None), false);
    live.set("control_settings", "flight_mode", Value::String(mode.to_string())).unwrap();
    let flight = live.flight.as_mut().unwrap();
    flight.gravity = 0.0;
    flight.camera = [0.9, 0.42, 0.1, -0.05];
    live
}

/// So many frames flown from rest by these overrides
fn flown(live: &Live, frames: usize, keys: &[(&str, f64)]) -> Drone {
    let flight = live.flight.as_ref().unwrap();
    let mut drone = Drone::new(Some(flight), [0.0, 0.0, 10.0], 1.0);
    let mut nothing = |_: [f64; 3]| -> Option<Target> { None };
    let overrides = |name: &str| keys.iter().find(|(n, _)| *n == name).map(|(_, x)| *x);
    for _ in 0..frames {
        drone.frame(flight, &flight.features, &[], &overrides, STEP, &mut nothing);
    }
    drone
}

/// The cosine of the angle between two ways
fn along(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()
}

#[test]
fn the_drone_is_pushed_where_the_thrust_is_pointed() {
    for mode in ["ACRO", "3D", "HORIZON", "ANGLE"] {
        let live = live(mode);
        let flight = live.flight.as_ref().unwrap();
        let start = Drone::new(Some(flight), [0.0, 0.0, 10.0], 1.0);
        let camera = start.camera_rotation(Some(flight));
        // Ahead, back, right, up and a way between them, each as the camera has it (it looks down its own -Z). One step:
        // a drone that levels itself turns, and the way pointed with it
        for way in [[0.0, 0.0, -1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.3, -2.0, 0.7]] {
            let [x, y, z] = way;
            let drone = flown(&live, 1, &[("thrust", 40.0), ("thrust_x", x), ("thrust_y", y), ("thrust_z", z)]);
            let world = camera.map(|row| row[0] * x + row[1] * y + row[2] * z);
            assert!(along(drone.velocity(), world) > 1.0 - 1e-12, "{mode} {way:?}: {:?}", drone.velocity());
        }
        // (ahead is where the drone's view says it looks)
        let ahead = flown(&live, 1, &[("thrust", 40.0), ("thrust_x", 0.0), ("thrust_y", 0.0), ("thrust_z", -1.0)]);
        assert!(along(ahead.velocity(), start.view(Some(flight))) > 1.0 - 1e-12);
        // As fast as the same thrust along its own up, and turned as it by the sticks
        let own = flown(&live, 1, &[("thrust", 40.0)]);
        let speed = |d: &Drone| d.velocity().iter().map(|v| v * v).sum::<f64>().sqrt();
        assert!((speed(&ahead) / speed(&own) - 1.0).abs() < 1e-12, "{} for {}", speed(&ahead), speed(&own));
        let turn = [("yaw", 0.6), ("pitch", -0.4), ("thrust", 40.0)];
        let pointed = [&turn[..], &[("thrust_x", 1.0), ("thrust_y", 0.0), ("thrust_z", 0.0)]].concat();
        assert_eq!(flown(&live, 50, &pointed).pose.orientation, flown(&live, 50, &turn).pose.orientation, "{mode}");
    }
}

#[test]
fn pointed_nowhere_it_pushes_nothing() {
    let live = live("ACRO");
    let still = flown(&live, 50, &[]);
    for [x, y, z] in [[0.0; 3], [f64::NAN, 0.0, -1.0], [f64::INFINITY, 0.0, 0.0]] {
        let drone = flown(&live, 50, &[("thrust", 40.0), ("thrust_x", x), ("thrust_y", y), ("thrust_z", z)]);
        assert_eq!(drone.pose, still.pose);
        assert_eq!(drone.velocity(), still.velocity());
    }
    // A way with no thrust pushes nothing either
    let idle = flown(&live, 50, &[("thrust_x", 0.0), ("thrust_y", 0.0), ("thrust_z", -1.0)]);
    assert_eq!(idle.pose, still.pose);
}

#[test]
fn held_controls_keep_the_way_pointed() {
    let live = live("ACRO");
    let flight = live.flight.as_ref().unwrap();
    let mut nothing = |_: [f64; 3]| -> Option<Target> { None };
    let pointed = |name: &str| match name {
        "thrust" => Some(40.0),
        "thrust_x" => Some(1.0),
        "thrust_y" | "thrust_z" => Some(0.0),
        _ => None,
    };
    let mut drones = [(); 2].map(|_| Drone::new(Some(flight), [0.0, 0.0, 10.0], 1.0));
    drones[1].hold_controls(true);
    for i in 0..60 {
        drones[0].frame(flight, &flight.features, &[], &pointed, 1.0 / 60.0, &mut nothing);
        // (the panel has the controller from the second frame on: the hand let go to point with it)
        let given = |name: &str| if i == 0 { pointed(name) } else { None };
        drones[1].frame(flight, &flight.features, &[], &given, 1.0 / 60.0, &mut nothing);
    }
    assert_eq!(drones[1].pose, drones[0].pose);
}
