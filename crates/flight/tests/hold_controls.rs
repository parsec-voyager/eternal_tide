//! The controls held while the host's panel has the controller (Drone::hold_controls()): the drone flies on by the
//! flight sticks as they were at the first frame held, by the settings then, whatever the sticks or the settings do
//! after, and every feature control rests; given back, the controller's own again. The user's, 12 December 2026: the
//! panel held the raw sticks and read them anew each frame by the settings being changed, and a control held as it
//! opened went on (a lens clip pushed out to 23 billion units).

use eternal_return_core::features::Target;
use eternal_return_flight::drone::Drone;
use eternal_return_flight::scene::{Live, configs};
use serde_json::Value;

/// The monkey map's scene (vectors/flight: its export)
fn live() -> Live {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/flight/scene_monkey_smooth.json");
    let data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Live::new(Some(data["scene"].clone()), data["rig"].clone(), configs(None), false)
}

#[test]
fn held_controls_fly_on_as_they_were_and_the_features_rest() {
    let mut live = live();
    let mut nothing = |_: [f64; 3]| -> Option<Target> { None };
    let dt = 1.0 / 60.0;
    // The reference: full throttle and a turn of yaw, nothing else, for two seconds
    let flight = live.flight.as_ref().unwrap();
    let mut reference = Drone::new(Some(flight), [0.0, 0.0, 10.0], 1.0);
    let steady = |name: &str| match name {
        "throttle" => Some(1.0),
        "yaw" => Some(0.3),
        _ => None,
    };
    for _ in 0..120 {
        reference.frame(flight, &flight.features, &[], &steady, dt, &mut nothing);
    }
    // Held from the first frame, as those controls are then and with the scale and lens clip pushed too: then the
    // sticks let go, the scale and lens clip still pushed, and a setting changed (the yaw inverted) halfway
    let mut held = Drone::new(Some(flight), [0.0, 0.0, 10.0], 1.0);
    held.hold_controls(true);
    let first = |name: &str| match name {
        "throttle" => Some(1.0),
        "yaw" => Some(0.3),
        "scale" => Some(-1.0),
        "lens_clip" => Some(1.0),
        _ => None,
    };
    let after = |name: &str| match name {
        "scale" => Some(-1.0),
        "lens_clip" => Some(1.0),
        _ => None,
    };
    let clip = held.features.clip_end;
    held.frame(flight, &flight.features, &[], &first, dt, &mut nothing);
    for _ in 0..59 {
        held.frame(flight, &flight.features, &[], &after, dt, &mut nothing);
    }
    live.set("control_settings", "yaw_invert", Value::Bool(true)).unwrap();
    let changed = live.flight.as_ref().unwrap();
    assert!(changed.settings.invert.yaw, "the setting changed");
    for _ in 0..60 {
        held.frame(changed, &changed.features, &[], &after, dt, &mut nothing);
    }
    for k in 0..3 {
        assert!(
            (held.pose.position[k] - reference.pose.position[k]).abs() < 1e-9,
            "{:?} for {:?}",
            held.pose.position,
            reference.pose.position
        );
    }
    assert_eq!(held.pose.scale, 1.0, "the scale control rests while held");
    assert_eq!(held.features.clip_end, clip, "the lens clip control rests while held");
    // Given back: the scale control the controller's again
    held.hold_controls(false);
    for _ in 0..60 {
        held.frame(changed, &changed.features, &[], &after, dt, &mut nothing);
    }
    assert!(held.pose.scale < 0.99, "given back, the scale control scales: {}", held.pose.scale);
}
