//! A beginner's flight ("look_x" among the overrides: drone.rs's frame(), look.rs): the view turns as far as the hand
//! says and no more, stays level over the ground as the drone flies round a shape, comes level smoothly from a pilot's
//! roll, and let go of the drone hovers, whatever the map's gravity, tidal lock and flight mode.

use eternal_return_core::features::{Target, cross, dot, length};
use eternal_return_core::physics::rotation_matrix;
use eternal_return_flight::V3;
use eternal_return_flight::drone::Drone;
use eternal_return_flight::scene::{Live, configs};
use serde_json::Value;

const DT: f64 = 1.0 / 60.0;

/// The monkey map's scene (vectors/flight: its export), with everything on that turns or pulls a pilot's drone
fn live() -> Live {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/flight/scene_monkey_smooth.json");
    let data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut live = Live::new(Some(data["scene"].clone()), data["rig"].clone(), configs(None), false);
    for (setting, value) in [("flight_mode", "ANGLE".into()), ("tidal_lock", true.into())] {
        live.set("control_settings", setting, value).unwrap();
    }
    live.flight.as_mut().unwrap().gravity = -9.8;
    live
}

/// A ball at the origin, so big round, the thing selected
fn ball(radius: f64) -> impl FnMut(V3) -> Option<Target> {
    move |p| {
        let far = length(p);
        Some(Target {
            origin: [0.0; 3],
            nearest: Some(p.map(|x| radius * x / far)),
            surface_only: true,
            rotation: [1.0, 0.0, 0.0, 0.0],
            selection: 1,
        })
    }
}

/// The overrides of a frame: the look, the way up (the map's axes; given in Godot's), and what else is given
fn given(by: [f64; 2], up: Option<V3>, more: &[(&'static str, f64)]) -> Vec<(&'static str, f64)> {
    let mut out = vec![("look_x", by[0]), ("look_y", by[1])];
    if let Some([x, y, z]) = up {
        out.extend([("up_x", x), ("up_y", z), ("up_z", -y)]);
    }
    out.extend(more);
    out
}

fn fly(live: &Live, drone: &mut Drone, keys: &[(&str, f64)], world: &mut dyn FnMut(V3) -> Option<Target>) {
    let flight = live.flight.as_ref().unwrap();
    let overrides = |name: &str| keys.iter().find(|(n, _)| *n == name).map(|(_, x)| *x);
    let mut world = |p: V3| world(p);
    drone.frame(flight, &flight.features, &[], &overrides, DT, &mut world);
}

fn unit(a: V3) -> V3 {
    a.map(|x| x / length(a))
}

/// The view as shown: its right, up and ahead
fn view(live: &Live, drone: &Drone) -> [V3; 3] {
    let r = drone.camera_rotation(live.flight.as_ref().ok());
    [[r[0][0], r[1][0], r[2][0]], [r[0][1], r[1][1], r[2][1]], [-r[0][2], -r[1][2], -r[2][2]]]
}

/// How far the view is rolled over the ground with that way up, and tipped from level (degrees)
fn roll_and_tip(live: &Live, drone: &Drone, up: V3) -> (f64, f64) {
    let [right, over, ahead] = view(live, drone);
    (dot(right, up).atan2(dot(over, up)).to_degrees(), dot(ahead, up).asin().to_degrees())
}

/// The angle between two views (degrees)
fn between(a: [V3; 3], b: [V3; 3]) -> f64 {
    let trace: f64 = (0..3).map(|k| dot(a[k], b[k])).sum();
    ((trace - 1.0) / 2.0).clamp(-1.0, 1.0).acos().to_degrees()
}

#[test]
fn a_new_drones_view_starts_level_and_turns_as_the_hand_does() {
    let live = live();
    let flight = live.flight.as_ref().unwrap();
    let mut world = ball(10.0);
    let up = unit([0.3, -0.5, 0.8]);
    let mut drone = Drone::new(Some(flight), up.map(|x| 20.0 * x), 1.0);
    let start = view(&live, &drone);
    fly(&live, &mut drone, &given([0.0; 2], Some(up), &[]), &mut world);
    let (roll, tip) = roll_and_tip(&live, &drone, up);
    assert!(roll.abs() < 1e-6, "rolled {roll}");
    assert!((tip - dot(start[2], up).asin().to_degrees()).abs() < 1e-6, "the way it looked is kept: {tip}");
    // To the right: about the way up, as far as asked; up: as far as asked, and never past straight up
    let across = |a: V3| unit([0, 1, 2].map(|k| a[k] - dot(a, up) * up[k]));
    let before = across(view(&live, &drone)[2]);
    for _ in 0..30 {
        fly(&live, &mut drone, &given([0.02, 0.0], Some(up), &[]), &mut world);
    }
    let after = across(view(&live, &drone)[2]);
    let turned = dot(cross(after, before), up).atan2(dot(before, after));
    assert!((turned - 0.6).abs() < 1e-9, "turned {turned} rad to the right, asked for 0.6");
    let (_, was) = roll_and_tip(&live, &drone, up);
    fly(&live, &mut drone, &given([0.0, 0.2], Some(up), &[]), &mut world);
    let (roll, tip) = roll_and_tip(&live, &drone, up);
    assert!(
        (tip - was - 0.2_f64.to_degrees()).abs() < 1e-6 && roll.abs() < 1e-6,
        "tipped {was} to {tip}, rolled {roll}"
    );
    for _ in 0..60 {
        fly(&live, &mut drone, &given([0.0, 0.2], Some(up), &[("tip_most", 1.5)]), &mut world);
    }
    let (roll, tip) = roll_and_tip(&live, &drone, up);
    assert!((tip - 1.5_f64.to_degrees()).abs() < 1e-6 && roll.abs() < 1e-3, "tipped {tip}, rolled {roll}");
}

#[test]
fn let_go_it_hovers() {
    let live = live();
    let mut world = ball(10.0);
    let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 20.0], 1.0);
    for _ in 0..120 {
        fly(&live, &mut drone, &given([0.0; 2], Some([0.0, 0.0, 1.0]), &[]), &mut world);
    }
    assert_eq!(drone.pose.position, [0.0, 0.0, 20.0]);
    assert_eq!(drone.velocity(), [0.0; 3]);
}

#[test]
fn the_horizon_is_kept_round_a_ball() {
    // Pushed ahead for 20 s, the drone goes well round the ball: over it the view stays level, tipped as it was
    let live = live();
    let mut world = ball(10.0);
    let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 20.0], 1.0);
    let ahead = [("thrust", 5.0), ("thrust_x", 0.0), ("thrust_y", 0.0), ("thrust_z", -1.0), ("tip_most", 0.0)];
    let (mut worst, mut round, mut last) = ((0.0_f64, 0.0_f64), 0.0, [0.0, 0.0, 1.0]);
    for i in 0..1200 {
        let up = unit(drone.shown().position);
        fly(&live, &mut drone, &given([0.0; 2], Some(up), &ahead), &mut world);
        let up = unit(drone.shown().position);
        round += length(cross(last, up)).atan2(dot(last, up)).to_degrees();
        last = up;
        if i > 60 {
            let (roll, tip) = roll_and_tip(&live, &drone, up);
            worst = (worst.0.max(roll.abs()), worst.1.max(tip.abs()));
        }
    }
    assert!(round > 90.0, "only {round:.0} degrees round");
    assert!(worst.0 < 1.0 && worst.1 < 40.0, "rolled {:.2}, tipped {:.1} at the most", worst.0, worst.1);
}

#[test]
fn a_meshs_edge_and_a_pilots_roll_are_eased_over() {
    let live = live();
    let mut world = ball(10.0);
    let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 20.0], 1.0);
    // A pilot's frames first, rolling the view (the camera looks along the thrust: that's the yaw stick) in a mode that
    // levels nothing: ANGLE brings it back to the view it started with, level
    let mut pilot = self::live();
    pilot.set("control_settings", "flight_mode", "ACRO".into()).unwrap();
    for _ in 0..15 {
        fly(&pilot, &mut drone, &[("yaw", 1.0), ("pitch", 0.4)], &mut world);
    }
    let up = [0.0, 0.0, 1.0];
    let (rolled, _) = roll_and_tip(&live, &drone, up);
    assert!(rolled.abs() > 5.0, "the pilot left it rolled {rolled}");
    let mut steepest: f64 = 0.0;
    let mut settle = |drone: &mut Drone, up: V3| {
        for _ in 0..300 {
            let was = view(&live, drone);
            fly(&live, drone, &given([0.0; 2], Some(up), &[]), &mut world);
            steepest = steepest.max(between(was, view(&live, drone)) / DT);
        }
    };
    settle(&mut drone, up);
    assert!(roll_and_tip(&live, &drone, up).0.abs() < 0.1);
    // The ground's way up turned by 40 degrees at once, as at an edge of a mesh
    let edge = unit([0.0, 40.0_f64.to_radians().sin(), 40.0_f64.to_radians().cos()]);
    let (_, tip) = roll_and_tip(&live, &drone, up);
    settle(&mut drone, edge);
    let (roll, now) = roll_and_tip(&live, &drone, edge);
    assert!(roll.abs() < 0.1 && (now - tip).abs() < 0.1, "over the edge: rolled {roll}, tipped {now} from {tip}");
    // (upside down at once too, as through a surface)
    settle(&mut drone, edge.map(|x| -x));
    let (roll, now) = roll_and_tip(&live, &drone, edge.map(|x| -x));
    assert!(roll.abs() < 0.1 && (now - tip).abs() < 0.1, "turned over: rolled {roll}, tipped {now} from {tip}");
    assert!(steepest < 400.0, "{steepest:.0} degrees a second");
}

#[test]
fn with_no_ground_it_turns_freely() {
    let live = live();
    let mut nothing = |_: V3| -> Option<Target> { None };
    let mut drone = Drone::new(live.flight.as_ref().ok(), [0.0, 0.0, 20.0], 1.0);
    let start = view(&live, &drone);
    for _ in 0..50 {
        fly(&live, &mut drone, &given([0.0, 0.05], None, &[]), &mut nothing);
    }
    let turned = between(start, view(&live, &drone));
    assert!((turned - 2.5_f64.to_degrees()).abs() < 1e-6, "turned {turned}");
    // (what isn't a number turns nothing)
    let was = drone.pose;
    fly(&live, &mut drone, &given([f64::NAN, f64::INFINITY], Some([f64::NAN; 3]), &[]), &mut nothing);
    let matrix = rotation_matrix(drone.pose.orientation);
    assert!(
        matrix
            .iter()
            .flatten()
            .zip(rotation_matrix(was.orientation).iter().flatten())
            .all(|(a, b)| (a - b).abs() < 1e-12)
    );
}
