//! The flight around the core at its edges (the review of 19 December 2026): a spectator's blend across a loop, a
//! centered one-way control's key, the Camera control over a long frame, the host's clip start under a scaled
//! camera, a scaling config's value of the wrong kind, a spectator of a selection its pilot's Auto Deselect let go;
//! and the camera made to fit where the drone is.

use eternal_return_core::features::Target;
use eternal_return_flight::drone::{CLIP_CORNER, Drone, blend_states, state_frame};
use eternal_return_flight::scene::{Live, Selection, configs};
use serde_json::{Value, json};

/// The monkey map's scene (vectors/flight: its export; it loops by 8)
fn live() -> Live {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/flight/scene_monkey_smooth.json");
    let data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Live::new(Some(data["scene"].clone()), data["rig"].clone(), configs(None), false)
}

/// A float of a flight state (written as text or as a number)
fn number(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).expect("a number")
}

const DT: f64 = 1.0 / 60.0;

#[test]
fn a_spectators_blend_stops_at_the_scenes_loop() {
    // Shrinking by the scale control until the scene loops (the drone 8 times bigger at once, 8 times as far from
    // what it's selected): the spectator's picture between the state before the loop and the one after is the one
    // after, as it is. Blended, the camera was halfway out and under 3 times bigger: a frame's view zoomed out.
    let live = live();
    let flight = live.flight.as_ref().unwrap();
    let mut selected = |_: [f64; 3]| -> Option<Target> {
        Some(Target {
            origin: [0.0; 3],
            nearest: None,
            surface_only: false,
            rotation: [1.0, 0.0, 0.0, 0.0],
            selection: 1,
        })
    };
    let shrink = |name: &str| (name == "scale").then_some(-1.0);
    let mut drone = Drone::new(Some(flight), [0.0, 0.0, 10.0], 1.0);
    let state = |drone: &Drone| state_frame("scene", "monkey", drone, Value::Null, (None, false));
    let (mut before, mut loops, mut blends) = (state(&drone), 0, 0);
    for _ in 0..6000 {
        drone.frame(flight, &flight.features, &[], &shrink, DT, &mut selected);
        let after = state(&drone);
        let text = after.to_string();
        let blended = blend_states(&before.to_string(), &text, 0.5);
        let (was, is) = (number(&before["drone"]["scale"]), number(&after["drone"]["scale"]));
        if is > 2.0 * was {
            loops += 1;
            assert_eq!(blended, text, "across a loop ({was} to {is})");
        } else if blended != text {
            blends += 1;
        }
        before = after;
    }
    assert!(loops > 0 && blends > 0, "{loops} loops, {blends} frames blended");
}

#[test]
fn a_centered_brakes_key_brakes_as_much_as_its_stick_would() {
    // Full throttle for a second, then the brake's key or trigger half down for a second: as far with Brake Centered
    // on as off (half the brake either way), and not as far as with no brake. Centered, the half was taken for the
    // stick's middle, where a centered control rests: no brake at all.
    let flown = |centered: bool, brake: Option<f64>| -> [f64; 3] {
        let mut live = live();
        // (the brake control's own: Auto Brake, the scene's, brakes whatever the control does)
        live.set("control_settings", "auto_brake", Value::Bool(false)).unwrap();
        live.set("control_settings", "brake_centered", Value::Bool(centered)).unwrap();
        let flight = live.flight.as_ref().unwrap();
        let mut nothing = |_: [f64; 3]| -> Option<Target> { None };
        let mut drone = Drone::new(Some(flight), [0.0, 0.0, 10.0], 1.0);
        let throttle = |name: &str| (name == "throttle").then_some(1.0);
        let braking = |name: &str| if name == "brake" { brake } else { None };
        for _ in 0..60 {
            drone.frame(flight, &flight.features, &[], &throttle, DT, &mut nothing);
        }
        for _ in 0..60 {
            drone.frame(flight, &flight.features, &[], &braking, DT, &mut nothing);
        }
        drone.pose.position
    };
    let far = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f64::max);
    let (off, on, free) = (flown(false, Some(0.5)), flown(true, Some(0.5)), flown(true, None));
    assert!(far(off, free) > 1e-3, "the brake brakes: {off:?} against {free:?}");
    assert!(far(off, on) < 1e-9, "centered {on:?}, not centered {off:?}");
}

#[test]
fn the_camera_control_takes_no_more_of_a_long_frame_than_the_flight() {
    // The Camera control held through a frame a second long (a stall): the camera's size changes as in a frame of a
    // tenth of a second, the most the flight takes of one
    let live = live();
    let flight = live.flight.as_ref().unwrap();
    let camera = |name: &str| (name == "camera").then_some(1.0);
    let after = |dt: f64| {
        let mut nothing = |_: [f64; 3]| -> Option<Target> { None };
        let mut drone = Drone::new(Some(flight), [0.0, 0.0, 10.0], 1.0);
        drone.frame(flight, &flight.features, &[], &camera, dt, &mut nothing);
        drone.camera_scale
    };
    assert!(after(0.1) != 1.0, "the control scales the camera");
    assert_eq!(after(1.0), after(0.1));
}

#[test]
fn the_hosts_clip_start_is_set_at_the_cameras_size() {
    // A camera a hundredth its size (the Camera control's), the host's Clip Start set to 0.1: a thousandth of the
    // drone's meter, where the flight's own lower bound has it
    let live = live();
    let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 10.0], 2.0);
    drone.camera_scale = 0.01;
    drone.set_host_clip_start(Some(0.1));
    assert!((drone.features.clip_start - 0.002).abs() < 1e-15, "{}", drone.features.clip_start);
}

#[test]
fn a_configs_value_of_the_wrong_kind_is_left_out() {
    // A clicked object's config with its Min Scale as text: the setting stays, the flight goes on, the config's other
    // keys are taken, and the panel can still set a number
    let mut live = live();
    let min_scale = live.flight.as_ref().unwrap().features.min_scale;
    live.apply_config(&json!({"min_scale": "64", "auto_scale": false, "max_scale": 1e9}));
    let flight = live.flight.as_ref().expect("a flight still");
    assert_eq!(flight.features.min_scale, min_scale);
    assert!(!flight.features.auto_scale && flight.features.max_scale == 1e9);
    live.set("control_settings", "min_scale", json!(0.5)).unwrap();
}

#[test]
fn a_kept_setting_is_the_players_alone() {
    // The game's HUD has no horizon till the player turns it on, whatever a map was made with: a click, whose config
    // has it on, brought it back (26 December 2026). The config's other keys are taken, and set() still sets it
    let mut live = live();
    live.set("control_settings", "horizon", json!(false)).unwrap();
    live.keep("horizon");
    live.apply_config(&json!({"horizon": true, "horizon_config": {"horizon_mesh": true}, "auto_scale": false}));
    let features = &live.flight.as_ref().unwrap().features;
    assert!(!features.horizon && features.horizon_mesh && !features.auto_scale);
    live.set("control_settings", "horizon", json!(true)).unwrap();
    live.apply_config(&json!({"horizon": false, "auto_scale": true}));
    let features = &live.flight.as_ref().unwrap().features;
    assert!(features.horizon && features.auto_scale);
}

#[test]
fn a_spectator_lets_go_as_its_pilots_auto_deselect_did() {
    // The pilot's Auto Deselect lets go of the map at the click's release, the scene's default config applied (auto
    // scale off, here); a spectator whose own Auto Deselect is off applies it too, by the pilot's flight state, and
    // the map's own config again once the pilot clicks it. A click at empty sky applies none, on either. The
    // spectator let go with no config: it kept what the map's config had set (its HUD's horizon, on maps with
    // gravity) until the next selection.
    let data = json!({"config": {"auto_scale": true}, "configs": {"default": {"auto_scale": false}}});
    let (mut pilot, mut spectator) = (live(), live());
    pilot.set("control_settings", "auto_deselect", json!(true)).unwrap();
    spectator.set("control_settings", "auto_deselect", json!(false)).unwrap();
    let (mut flown, mut followed) = (Selection::new(&data), Selection::new(&data));
    let drone = Drone::new(pilot.flight.as_ref().ok(), [0.0, 0.0, 10.0], 1.0);
    let auto_scale = |live: &Live| live.flight.as_ref().unwrap().features.auto_scale;
    let mut follow = |flown: &Selection, spectator: &mut Live| {
        let state = state_frame("sphere", "ball", &drone, Value::Null, flown.state("ball"));
        followed.follow(spectator, &serde_json::from_str(&state.to_string()).unwrap());
        (followed.on, auto_scale(spectator))
    };
    flown.click(&mut pilot, true);
    assert_eq!(follow(&flown, &mut spectator), (true, true));
    flown.release(&mut pilot);
    assert_eq!((flown.on, auto_scale(&pilot)), (false, false), "the pilot's");
    assert_eq!(follow(&flown, &mut spectator), (false, false), "let go by Auto Deselect");
    flown.click(&mut pilot, true);
    assert_eq!(follow(&flown, &mut spectator), (true, true), "clicked again");
    flown.click(&mut pilot, false);
    assert_eq!((flown.on, auto_scale(&pilot)), (false, true), "the pilot's, at empty sky");
    assert_eq!(follow(&flown, &mut spectator), (false, true), "let go at empty sky");
    // (a state from before it said how the pilot let go: let go, no config applied, as it was)
    followed.follow(&mut spectator, &json!({"selected": "ball"}));
    followed.follow(&mut spectator, &json!({"selected": null}));
    assert_eq!((followed.on, auto_scale(&spectator)), (false, true));
}

#[test]
fn a_camera_is_made_to_fit_its_place_and_the_drone_isnt() {
    // Over a surface its clip start's corners would cut, the camera is drawn as much smaller as that takes: the near
    // plane short of the surface however near that is, the eyes (view_scale()) and the view's end nearer with it, the
    // drone's size its own; made longer by hand, the lens cuts by as much as it did; far enough off, or with nothing near, all of it is its own size
    let live = live();
    let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 10.0], 2.0);
    let (start, end, view, size) = (drone.shown_clip().0, drone.shown_clip().1, drone.view_scale(), drone.pose.scale);
    let close = drone.close() * size;
    for share in [0.5, 0.05, 1e-6, 1e-200] {
        drone.fit_camera(Some(share * close));
        let (s, e) = drone.shown_clip();
        assert!((s * CLIP_CORNER / (share * close) - 1.0).abs() < 1e-12, "{share}: {s}");
        assert!((drone.view_scale() / (share * view) - 1.0).abs() < 1e-12 && drone.pose.scale == size);
        assert!((e / (share * end) - 1.0).abs() < 1e-12, "{share}: {e}, not that of {end}");
    }
    for near in [Some(1.001 * close), Some(0.0), Some(-1.0), Some(f64::NAN), None] {
        drone.fit_camera(near);
        assert!(drone.shown_clip() == (start, end) && drone.view_scale() == view, "{near:?}");
    }
    drone.features.clip_start *= 3.0;
    drone.fit_camera(Some(0.5 * close));
    assert!((drone.shown_clip().0 / (1.5 * start) - 1.0).abs() < 1e-12, "pushed out: {:?}", drone.shown_clip());
}
