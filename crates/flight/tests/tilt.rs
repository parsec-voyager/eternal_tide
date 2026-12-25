//! Camera Tilt (the drone_physics group's camera_tilt), the camera's own turn on the drone: changed in flight it tilts
//! the view about the camera's own right, the drone flying on, as the add-on's rig does; a flight starts with the scene's
//! view at any tilt, the drone under it; and a follower sees the pilot's.

use eternal_return_core::features::{Target, dot, length};
use eternal_return_flight::V3;
use eternal_return_flight::drone::{Drone, blend_states};
use eternal_return_flight::scene::{Live, configs};
use serde_json::{Value, json};
use std::f64::consts::FRAC_PI_2;

const DT: f64 = 1.0 / 60.0;
const MODES: [&str; 4] = ["ACRO", "ANGLE", "HORIZON", "3D"];

/// The small maps the exporters wrote (vectors/maps): each file's name and what it holds
fn maps() -> Vec<(String, Value)> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/maps");
    let files = std::fs::read_dir(folder).unwrap().map(|file| file.unwrap().path());
    let maps: Vec<_> = files
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| {
            let data = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            (path.file_name().unwrap().to_string_lossy().into_owned(), data)
        })
        .collect();
    assert!(maps.len() > 10, "the maps are gone from {folder}");
    maps
}

/// A map's flight in a mode, and the tilt it came with
fn flight(data: &Value, mode: &str) -> (Live, f64) {
    let mut live = Live::new(Some(data["scene"].clone()), data["rig"].clone(), configs(data.get("configs")), true);
    live.set("control_settings", "flight_mode", mode.into()).unwrap();
    (live, data["scene"]["drone_physics"]["camera_tilt"].as_f64().unwrap())
}

fn tilt(live: &mut Live, to: f64) {
    live.set("drone_physics", "camera_tilt", to.into()).unwrap();
}

fn start(live: &Live) -> Drone {
    Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 10.0], 1.0)
}

/// So many frames flown by these overrides, nothing selected
fn fly(live: &Live, drone: &mut Drone, frames: usize, keys: &[(&str, f64)]) {
    let flight = live.flight.as_ref().unwrap();
    let overrides = |name: &str| keys.iter().find(|(n, _)| *n == name).map(|(_, x)| *x);
    let mut nothing = |_: V3| -> Option<Target> { None };
    for _ in 0..frames {
        drone.frame(flight, &flight.features, &[], &overrides, DT, &mut nothing);
    }
}

/// The view's right, up and ahead
fn axes(drone: &Drone) -> [V3; 3] {
    let r = drone.camera_rotation();
    [[r[0][0], r[1][0], r[2][0]], [r[0][1], r[1][1], r[2][1]], [-r[0][2], -r[1][2], -r[2][2]]]
}

/// The most two views' axes are apart (rad)
fn apart(a: [V3; 3], b: [V3; 3]) -> f64 {
    (0..3).map(|k| length([0, 1, 2].map(|i| a[k][i] - b[k][i]))).fold(0.0, f64::max)
}

#[test]
fn changed_in_flight_it_tilts_the_view_and_the_drone_flies_on() {
    let sticks = [("pitch", 0.3), ("yaw", -0.2), ("roll", 0.1), ("thrust", 4.0)];
    for (map, data) in maps() {
        for mode in MODES {
            let (mut live, came_with) = flight(&data, mode);
            let (mut drone, mut other) = (start(&live), start(&live));
            for (by, frames) in [(-0.5, 30), (-FRAC_PI_2, 7), (0.0, 1)] {
                fly(&live, &mut drone, frames, &sticks);
                tilt(&mut live, came_with + by);
                fly(&live, &mut drone, 1, &sticks);
                tilt(&mut live, came_with);
                fly(&live, &mut other, frames + 1, &sticks);
                let ([right, _, ahead], [as_right, as_up, as_ahead]) = (axes(&drone), axes(&other));
                let turned = dot(ahead, as_up).atan2(dot(ahead, as_ahead));
                assert!((turned - by).abs() < 1e-6, "{map}, {mode}: tilted by {by}, the view turned by {turned}");
                assert!(dot(right, as_right) > 1.0 - 1e-12, "{map}, {mode}: tilted about another way than its right");
                let same = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12);
                assert!(
                    same(&drone.pose.position, &other.pose.position)
                        && same(&drone.pose.orientation, &other.pose.orientation),
                    "{map}, {mode}: the drone flew otherwise for its camera's tilt"
                );
            }
        }
    }
}

#[test]
fn a_flight_starts_with_the_scenes_view_at_any_tilt() {
    for (map, data) in maps() {
        for mode in MODES {
            let (mut live, came_with) = flight(&data, mode);
            let view = axes(&start(&live));
            for to in [0.0, 0.5, came_with, 2.0] {
                // (set once the drone is made, as the game puts the player's own settings on a map it has loaded, or
                // before)
                let mut early = start(&live);
                tilt(&mut live, to);
                let mut late = start(&live);
                for drone in [&mut early, &mut late] {
                    fly(&live, drone, 1, &[]);
                    let off = apart(axes(drone), view);
                    assert!(off < 1e-9, "{map}, {mode}: a flight at tilt {to} starts {off} rad off the scene's view");
                    // (and the drone under it: its thrust the tilt under straight ahead)
                    let q = drone.pose.orientation;
                    let thrust = eternal_return_core::features::rotate(q, [0.0, 0.0, 1.0]);
                    let under = dot(thrust, view[1]).atan2(dot(thrust, view[2]));
                    assert!(
                        (under - (came_with - to)).abs() < 1e-6,
                        "{map}: the thrust {under} rad over the view's way"
                    );
                    fly(&live, drone, 300, &[]);
                    let off = apart(axes(drone), view);
                    assert!(off < 1e-6, "{map}, {mode}: hands off for 5 s at tilt {to}, the view turned {off} rad");
                }
                tilt(&mut live, came_with);
            }
        }
    }
}

#[test]
fn a_beginners_view_stays_where_the_hand_has_it() {
    let easy = [("look_x", 0.0), ("look_y", 0.0), ("up_x", 0.0), ("up_y", 1.0), ("up_z", 0.0)];
    for (map, data) in maps() {
        let (mut live, came_with) = flight(&data, "ANGLE");
        let mut drone = start(&live);
        fly(&live, &mut drone, 300, &easy);
        let view = axes(&drone);
        tilt(&mut live, came_with - 1.0);
        fly(&live, &mut drone, 1, &easy);
        let off = apart(axes(&drone), view);
        assert!(off < 1e-6, "{map}: a new tilt turned the Easy controls' view by {off} rad");
    }
}

#[test]
fn a_rig_measured_at_another_tilt_says_so() {
    // Blender's: its scene's settings are always those of now, the camera on its drone measured as the flight began
    for (map, data) in maps() {
        let (mut live, came_with) = flight(&data, "ACRO");
        tilt(&mut live, came_with - 0.7);
        let mut data = data.clone();
        data["rig"]["camera_tilt"] = json!(came_with);
        data["scene"]["drone_physics"]["camera_tilt"] = json!(came_with - 0.7);
        let (theirs, _) = flight(&data, "ACRO");
        let [a, b] = [&live, &theirs].map(|live| live.flight.as_ref().unwrap().camera);
        assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12), "{map}: {a:?}, {b:?}");
    }
}

#[test]
fn a_follower_sees_the_pilots_tilt() {
    let (_, data) = maps().swap_remove(0);
    let (mut live, came_with) = flight(&data, "ACRO");
    let mut pilot = start(&live);
    fly(&live, &mut pilot, 20, &[("pitch", 0.4)]);
    let frame = |drone: &Drone| json!({"drone": drone.state()}).to_string();
    let before = frame(&pilot);
    tilt(&mut live, came_with - 0.6);
    fly(&live, &mut pilot, 1, &[("pitch", 0.4)]);
    // The follower's own tilt is as the map came with it
    let (theirs, _) = flight(&data, "ACRO");
    let mut follower = start(&theirs);
    follower.follow(&pilot.state()).unwrap();
    assert!(apart(axes(&follower), axes(&pilot)) < 1e-12);
    // Between two of the pilot's states, it's on its way too
    let blended: Value = serde_json::from_str(&blend_states(&before, &frame(&pilot), 0.5)).unwrap();
    let was = axes(&follower);
    follower.follow(&blended["drone"]).unwrap();
    let half = apart(axes(&follower), was);
    assert!((0.2..0.4).contains(&half), "half the way back from a tilt of 0.6: {half}");
    // A flight logged before the state had it: the tilt the map came with, which was all there was
    let mut old = pilot.state();
    old.as_object_mut().unwrap().remove("camera");
    let mut follower = start(&theirs);
    follower.follow(&old).unwrap();
    let [_, _, ahead] = axes(&follower);
    let [_, up, as_ahead] = axes(&pilot);
    assert!((dot(ahead, up).atan2(dot(ahead, as_ahead)) - 0.6).abs() < 1e-9);
}
