//! What Horizon and Angle call level (Pose::frame): the view the drone started with, as in the add-on, whatever map it
//! flies and however its camera sits on it. Hands off the view stays where it is, and tipped by the sticks it comes back.
//! After the Easy controls, the view they're handed over with.

use eternal_return_core::features::{Target, dot, length};
use eternal_return_flight::V3;
use eternal_return_flight::drone::Drone;
use eternal_return_flight::scene::{Live, configs};
use serde_json::Value;

const DT: f64 = 1.0 / 60.0;

/// The small maps the exporters wrote (vectors/maps), each with its own drone and camera, in a flight mode
fn maps(mode: &str) -> Vec<(String, Live)> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/maps");
    let mut out = vec![];
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let data: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut live = Live::new(Some(data["scene"].clone()), data["rig"].clone(), configs(data.get("configs")), true);
        live.set("control_settings", "flight_mode", mode.into()).unwrap();
        out.push((path.file_name().unwrap().to_string_lossy().into_owned(), live));
    }
    assert!(out.len() > 10, "the maps are gone from {folder}");
    out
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

/// How far the drone's view has turned from the one it was (degrees)
fn turned(drone: &Drone, from: V3) -> f64 {
    let now = drone.view();
    (dot(from, now) / (length(from) * length(now))).clamp(-1.0, 1.0).acos().to_degrees()
}

#[test]
fn hands_off_the_view_stays_where_it_started() {
    for mode in ["HORIZON", "ANGLE"] {
        for (map, live) in maps(mode) {
            let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 10.0], 1.0);
            let start = drone.view();
            fly(&live, &mut drone, 480, &[]);
            let off = turned(&drone, start);
            assert!(off < 1e-3, "{map}, {mode}: untouched for 8 s, the view turned by {off:.1} degrees");
        }
    }
}

#[test]
fn let_go_the_view_comes_back() {
    for mode in ["HORIZON", "ANGLE"] {
        for (map, live) in maps(mode) {
            let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 10.0], 1.0);
            let start = drone.view();
            fly(&live, &mut drone, 15, &[("pitch", 1.0)]);
            let tipped = turned(&drone, start);
            assert!(tipped > 5.0, "{map}, {mode}: the stick tipped it by {tipped:.1} degrees");
            fly(&live, &mut drone, 600, &[]);
            let off = turned(&drone, start);
            assert!(off < 1.0, "{map}, {mode}: let go for 10 s, the view is {off:.1} degrees off");
        }
    }
}

/// Easy's look at a ground whose way up is `up` (the map's axes; Drone::frame() takes Godot's), turned by so much
fn easy(up: V3, look: [f64; 2]) -> [(&'static str, f64); 6] {
    let [x, y, z] = up;
    [("look_x", look[0]), ("look_y", look[1]), ("up_x", x), ("up_y", z), ("up_z", -y), ("tip_most", 1.5)]
}

#[test]
fn after_easy_level_is_the_view_its_handed_over_with() {
    // Flown to the far side of a globe by the Easy controls, the ground's way up turning over with it: level was still
    // the start's, upside down there, and Angle swung the view over at once
    for mode in ["HORIZON", "ANGLE"] {
        for (map, live) in maps(mode) {
            let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 10.0], 1.0);
            fly(&live, &mut drone, 60, &[]);
            for i in 0..=180 {
                let (sin, cos) = f64::from(i).to_radians().sin_cos();
                fly(&live, &mut drone, 4, &easy([sin, 0.0, cos], [0.001, -0.0005]));
            }
            let handed = drone.view();
            fly(&live, &mut drone, 480, &[]);
            let off = turned(&drone, handed);
            assert!(off < 1e-3, "{map}, {mode}: 8 s after Easy, untouched, the view turned by {off:.1} degrees");
            fly(&live, &mut drone, 15, &[("pitch", 1.0)]);
            fly(&live, &mut drone, 600, &[]);
            let off = turned(&drone, handed);
            assert!(off < 1.0, "{map}, {mode}: after Easy, tipped and let go, the view is {off:.1} degrees off");
        }
    }
}

#[test]
fn a_map_loaded_again_under_easy_keeps_the_view() {
    // (the map's new node, which follows the flight, takes it over and flies a step at rest first: with no hand's look
    // in it that was a pilot's step, and Angle turned the view toward the start's at once)
    for (map, live) in maps("ANGLE") {
        let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 10.0], 1.0);
        fly(&live, &mut drone, 240, &easy([0.6, 0.0, 0.8], [0.01, -0.004]));
        let before = drone.view();
        let mut again = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 10.0], 1.0);
        again.follow(&drone.state()).unwrap();
        again.resume(&drone);
        fly(&live, &mut again, 1, &[]);
        fly(&live, &mut again, 1, &easy([0.6, 0.0, 0.8], [0.0; 2]));
        let off = turned(&again, before);
        assert!(off < 0.1, "{map}: loaded again under the Easy controls, the view turned by {off:.1} degrees");
    }
}
