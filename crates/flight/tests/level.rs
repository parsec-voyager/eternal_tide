//! What Horizon and Angle call level (Pose::frame): the view the drone started with, as in the add-on, whatever map it
//! flies and however its camera sits on it. Hands off the view stays where it is, and tipped by the sticks it comes back.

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
fn turned(live: &Live, drone: &Drone, from: V3) -> f64 {
    let now = drone.view(live.flight.as_ref().ok());
    (dot(from, now) / (length(from) * length(now))).clamp(-1.0, 1.0).acos().to_degrees()
}

#[test]
fn hands_off_the_view_stays_where_it_started() {
    for mode in ["HORIZON", "ANGLE"] {
        for (map, live) in maps(mode) {
            let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 10.0], 1.0);
            let start = drone.view(live.flight.as_ref().ok());
            fly(&live, &mut drone, 480, &[]);
            let off = turned(&live, &drone, start);
            assert!(off < 1e-3, "{map}, {mode}: untouched for 8 s, the view turned by {off:.1} degrees");
        }
    }
}

#[test]
fn let_go_the_view_comes_back() {
    for mode in ["HORIZON", "ANGLE"] {
        for (map, live) in maps(mode) {
            let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 10.0], 1.0);
            let start = drone.view(live.flight.as_ref().ok());
            fly(&live, &mut drone, 15, &[("pitch", 1.0)]);
            let tipped = turned(&live, &drone, start);
            assert!(tipped > 5.0, "{map}, {mode}: the stick tipped it by {tipped:.1} degrees");
            fly(&live, &mut drone, 600, &[]);
            let off = turned(&live, &drone, start);
            assert!(off < 1.0, "{map}, {mode}: let go for 10 s, the view is {off:.1} degrees off");
        }
    }
}
