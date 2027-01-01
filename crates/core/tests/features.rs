//! The drone's flight features ([`eternal_tide_core::features`]), each on its own, by hand.

use eternal_tide_core::features::{
    Controls, Features, LEAST_START, ON_SURFACE, OrbitAxes, Pose, READ_STEPS, SIDE_SMOOTHING, STEP, Settings,
    SplitAxes, Surroundings, Target, Wrap, control_position, convert_control,
};
use eternal_tide_core::{Commands, DroneParams, DroneState};

const NO_TURN: [f64; 4] = [1.0, 0.0, 0.0, 0.0];

fn settings() -> Settings {
    Settings {
        auto_scale: false,
        auto_scale_mesh: false,
        auto_scale_max_distance: 0.0,
        auto_scale_max_at_start: false,
        auto_scale_ahead_first: false,
        auto_scale_side_smoothing: SIDE_SMOOTHING,
        auto_scale_axes: None,
        bounded: false,
        default_clip_start: 0.5,
        scale_lens_clip: true,
        scale_lens_clip_zoom: true,
        scale_camera: true,
        scale_camera_zoom: true,
        auto_brake: false,
        brake_factor: 10.0,
        min_scale: 0.0,
        max_scale: f64::INFINITY,
        loop_factor: None,
        loops_go_deeper: false,
        tidal_lock: false,
        tidal_lock_mesh: false,
        tidal_lock_axes: None,
        gravity_mesh: false,
        orbit_axes: OrbitAxes::World,
        camera: NO_TURN,
        camera_tilt: std::f64::consts::FRAC_PI_2,
        wrap: None,
        unit_log2: 0.0,
        physics: DroneParams { gravity: [0.0; 3], ..DroneParams::default() },
        gravity: 0.0,
    }
}

/// The physics with no air: a drone coasts at its speed
fn vacuum() -> Settings {
    let mut s = settings();
    s.physics.air_density = 0.0;
    s
}

fn controls() -> Controls {
    Controls { commands: Commands::default(), scale: 1.0, zoom: 1.0, lens_clip: 1.0, brake: 1.0, orbit: 0.0 }
}

fn pose() -> Pose {
    Pose { position: [10.0, 0.0, 0.0], orientation: NO_TURN, frame: NO_TURN, scale: 1.0 }
}

fn target(x: f64, selection: u64) -> Target {
    Target { origin: [x, 0.0, 0.0], nearest: None, surface_only: false, rotation: NO_TURN, selection }
}

/// The selected object's origin at (x, 0, 0)
fn sel(x: f64, selection: u64) -> impl FnMut([f64; 3]) -> Option<Target> {
    move |_| Some(target(x, selection))
}

/// Nothing selected
fn nothing() -> impl FnMut([f64; 3]) -> Option<Target> {
    |_| None
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

fn length(a: [f64; 3]) -> f64 {
    distance(a, [0.0; 3])
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The turn by angle about Z
fn yaw(angle: f64) -> [f64; 4] {
    [(0.5 * angle).cos(), 0.0, 0.0, (0.5 * angle).sin()]
}

#[test]
fn a_carried_drone_rides_along_between_steps_too() {
    // Two drones coast the same way, one of them carried each frame by a quarter turn about Z, twice the size, and moved:
    // what's shown (between two steps) is the other's shown pose carried, and it goes on flying the same in its own axes
    let (settings, mut controls) = (vacuum(), controls());
    controls.commands.pitch_rate = 0.7;
    let state = || DroneState { velocity: [3.0, 1.0, 0.0], ..DroneState::default() };
    let (mut still, mut ridden) = (Features::new(0.5, 5e4), Features::new(0.5, 5e4));
    let (mut a, mut b, mut va, mut vb) = (pose(), pose(), state(), state());
    let (turn, size, offset) = (yaw(std::f64::consts::FRAC_PI_2), 2.0, [5.0, -1.0, 0.5]);
    let carried =
        |p: [f64; 3]| -> [f64; 3] { [offset[0] - size * p[1], offset[1] + size * p[0], offset[2] + size * p[2]] };
    let mut rode: Vec<u32> = Vec::new();
    for _ in 0..7 {
        still.frame(&mut a, &mut va, &controls, &settings, 1.0 / 60.0, &mut nothing());
        let flown = ridden.frame(&mut b, &mut vb, &controls, &settings, 1.0 / 60.0, &mut nothing());
        rode.push(flown.steps);
    }
    assert!(rode.contains(&1) && rode.contains(&2), "frames of one step and of two: {rode:?}");
    ridden.carry(&mut b, &mut vb, turn, size, offset);
    let (sa, sb) = (still.shown(&a), ridden.shown(&b));
    assert!(
        distance(sb.position, carried(sa.position)) < 1e-12,
        "shown {:?}, not {:?}",
        sb.position,
        carried(sa.position)
    );
    assert!(near(sb.scale, 2.0 * sa.scale) && near(ridden.clip_start, 1.0) && near(ridden.clip_end, 1e5));
    assert!(distance(vb.velocity, [-va.velocity[1], va.velocity[0], va.velocity[2]]) < 1e-12);
    let (wa, wb) = (still.shown_velocity(&va), ridden.shown_velocity(&vb));
    assert!(distance(wb, [-wa[1], wa[0], wa[2]]) < 1e-12);
    // (a turn about Z before the drone's own)
    let q = eternal_tide_core::physics::quat_multiply(turn, sa.orientation);
    assert!((0..4).all(|k| near(q[k], sb.orientation[k])), "turned {:?}, not {q:?}", sb.orientation);
    for _ in 0..9 {
        still.frame(&mut a, &mut va, &controls, &settings, 1.0 / 60.0, &mut nothing());
        ridden.frame(&mut b, &mut vb, &controls, &settings, 1.0 / 60.0, &mut nothing());
    }
    let (sa, sb) = (still.shown(&a), ridden.shown(&b));
    assert!(
        distance(sb.position, carried(sa.position)) < 1e-9,
        "flown on: {:?}, not {:?}",
        sb.position,
        carried(sa.position)
    );
}

#[test]
fn the_velocity_shown_is_the_pose_showns() {
    // Full thrust from rest with no air, 60 frames a second: each frame's velocity shown is the last one's and a
    // sixtieth of a second of the thrust, where the last step's own goes up by one or two steps' in turn
    let (settings, mut controls) = (vacuum(), controls());
    controls.commands.thrust = 5.0;
    let (mut f, mut p, mut d) = (Features::new(0.5, 5e4), pose(), DroneState::default());
    let mut last = None;
    for _ in 0..30 {
        let flown = f.frame(&mut p, &mut d, &controls, &settings, 1.0 / 60.0, &mut nothing());
        let speed = f.shown_velocity(&d)[2];
        if let Some(last) = last {
            assert!(near(speed - last, 10.0 / 60.0), "{} m/s faster after {} steps", speed - last, flown.steps);
        }
        last = Some(speed);
    }
}

#[test]
fn a_ride_counts_as_flight_for_auto_scale_and_stop_at_surface() {
    // At rest 10 from the selected object, carried to 5 from it: auto scale halves the drone, as if it had flown there
    let mut s = settings();
    s.auto_scale = true;
    let (mut f, mut p, mut d) = (Features::new(0.5, 5e4), pose(), DroneState::default());
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    f.carry(&mut p, &mut d, NO_TURN, 1.0, [-5.0, 0.0, 0.0]);
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    assert!(near(p.scale, 0.5), "scale {}", p.scale);
    // Carried through the plane it measures to (Split Axes on X alone): stopped before it
    s.auto_scale_axes = Some(SplitAxes { axes: [true, false, false], rotation: NO_TURN });
    let (mut f, mut p) = (Features::new(0.5, 5e4), pose());
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    f.carry(&mut p, &mut d, NO_TURN, 1.0, [-12.0, 0.0, 0.0]);
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    assert!(p.position[0] > 0.0, "carried through the surface to {:?}", p.position);
}

#[test]
fn a_surface_that_moves_over_the_drone_stops_it() {
    // The drone at rest 10 from the plane auto scale measures to, which then moves 12 its way, past it: told where that
    // took the place the drone was at, stop at surface puts the drone on the side of it that it was on
    let mut s = settings();
    s.auto_scale = true;
    s.auto_scale_axes = Some(SplitAxes { axes: [true, false, false], rotation: NO_TURN });
    let (mut f, mut p, mut d) = (Features::new(0.5, 5e4), pose(), DroneState::default());
    assert_eq!(f.surface_start(), None);
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    let start = f.surface_start().unwrap();
    assert!(near(start[0], 10.0), "{start:?}");
    f.surface_start_moved([start[0] + 12.0, start[1], start[2]]);
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(12.0, 1));
    assert!(p.position[0] > 12.0 && p.position[0] < 22.0, "at {:?}", p.position);
}

#[test]
fn a_surface_that_moves_over_the_drone_isnt_shown_past_it() {
    // As above, with half a step left over each frame, so what's shown is halfway between the last step's ends: where
    // the drone was before the step is inside the object by now, and shown from there the drone was drawn past the
    // surface that had just stopped it (and past it by the loop's factor as far, where the step looped too: 4 units in
    // the add-on's target_moves on 22 December 2026)
    for looping in [false, true] {
        let mut s = settings();
        s.auto_scale = true;
        s.auto_scale_axes = Some(SplitAxes { axes: [true, false, false], rotation: NO_TURN });
        s.loop_factor = looping.then_some(8.0);
        let (mut f, mut p, mut d) = (Features::new(0.5, 5e4), pose(), DroneState::default());
        f.frame(&mut p, &mut d, &controls(), &s, 1.5 * STEP, &mut sel(0.0, 1));
        // (the push halves the drone's scale with its distance: to under the least it's let to be, if it loops)
        s.min_scale = if looping { 0.9 * p.scale } else { s.min_scale };
        let start = f.surface_start().unwrap();
        // Told in two parts, as by a host whose frame had no time for a step
        f.surface_start_moved([start[0] + 5.0, start[1], start[2]]);
        f.surface_start_moved([start[0] + 12.0, start[1], start[2]]);
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(12.0, 1));
        assert_eq!(f.jumps, looping as u64);
        // Halfway from its old distance from the surface (10, the loop's factor times that after a loop) to its new one
        let (shown, end) = (f.shown(&p).position[0] - 12.0, p.position[0] - 12.0);
        let old = if looping { 80.0 } else { 10.0 };
        assert!(end > 0.0 && near(shown, (old + end) / 2.0), "shown {shown} from the surface, then {end}");
    }
}

#[test]
fn what_a_step_was_given_flies_it_again() {
    // With gravity toward the selected object, the brake held and auto scale holding the move short: the physics given
    // the same again, from the same state, ends where the step did
    let mut s = settings();
    (s.gravity, s.auto_scale, s.physics.auto_level_strength) = (-9.81, true, 0.5);
    let mut c = controls();
    (c.brake, c.commands.roll_rate) = (3.0, 1.0);
    let (mut f, mut p) = (Features::new(0.5, 5e4), pose());
    let mut d = DroneState { velocity: [-900.0, 2.0, 0.0], ..DroneState::default() };
    assert_eq!(f.flown, None);
    f.frame(&mut p, &mut d, &c, &s, STEP, &mut sel(0.0, 1));
    let (before, state) = (p, d);
    f.frame(&mut p, &mut d, &c, &s, STEP, &mut sel(0.0, 1));
    let flown = f.flown.unwrap();
    assert!(flown.params.air_density > s.physics.air_density, "the brake's air: {}", flown.params.air_density);
    assert!(flown.params.gravity[0] < -9.0, "the pull toward the object: {:?}", flown.params.gravity);
    let given = DroneState { position: [0.0; 3], velocity: state.velocity, orientation: before.orientation };
    let next = eternal_tide_core::step(&given, &flown.commands, &flown.params, STEP);
    assert!(distance(next.velocity, d.velocity) < 1e-9, "{:?}, not {:?}", next.velocity, d.velocity);
    let moved = [0, 1, 2].map(|k| before.position[k] + before.scale * flown.share * next.position[k]);
    assert!(distance(moved, p.position) < 1e-9, "{moved:?}, not {:?}", p.position);
    // Orbiting, the sticks turn nothing in the physics
    c.orbit = 1.0;
    f.frame(&mut p, &mut d, &c, &s, STEP, &mut sel(0.0, 1));
    assert_eq!(f.flown.unwrap().commands.roll_rate, 0.0);
}

#[test]
fn scale_camera_off_keeps_the_cameras_size_in_the_world() {
    let mut s = settings();
    let mut c = controls();
    (c.scale, c.zoom) = (2.0, 3.0);
    let fly = |s: &Settings| {
        let (mut f, mut p, mut d) = (Features::new(0.5, 5e4), pose(), DroneState::default());
        let flown = f.frame(&mut p, &mut d, &c, s, STEP, &mut sel(0.0, 1));
        (p.scale, flown.camera)
    };
    let (by_scale, by_zoom) = (2f64.powf(STEP), 3f64.powf(STEP));
    let (scale, camera) = fly(&s);
    assert!(near(scale, by_scale * by_zoom) && camera == 1.0, "{scale} {camera}");
    s.scale_camera = false;
    assert!(near(fly(&s).1, 1.0 / by_scale), "{:?}", fly(&s));
    s.scale_camera_zoom = false;
    assert!(near(fly(&s).1 * scale, 1.0), "{:?}", fly(&s));
    // At frames of a step and two thirds: the camera drawn is the same size on every one
    let (mut f, mut p, mut d) = (Features::new(0.5, 5e4), pose(), DroneState::default());
    let mut camera = 1.0;
    for _ in 0..20 {
        camera *= f.frame(&mut p, &mut d, &c, &s, 1.0 / 60.0, &mut sel(0.0, 1)).camera;
        let size = f.shown(&p).scale * camera * f.shown_camera();
        assert!(near(size, 1.0), "drawn {size} times its size");
    }
}

#[test]
fn controls_converted_as_the_add_on_converts_them() {
    // A two-way control (scale, factor 6): full stick 6 a second, center 1, inside the deadzone 1
    assert_eq!(convert_control(1.0, false, false, false, 0.1, 6.0), 6.0);
    assert_eq!(convert_control(0.05, false, false, false, 0.1, 6.0), 1.0);
    assert!(near(convert_control(-1.0, false, false, false, 0.1, 6.0), 1.0 / 6.0));
    // Inverted (lens clip): the other way
    assert!(near(convert_control(1.0, true, false, false, 0.1, 8.0), 1.0 / 8.0));
    // A one-way control (brake) rests at the bottom of its stick: 1 there, its factor at the top
    assert_eq!(convert_control(-1.0, false, true, false, 0.1, 10.0), 1.0);
    assert_eq!(convert_control(1.0, false, true, false, 0.1, 10.0), 10.0);
    // The orbit switch: its position, 0 at rest, 1 at the top
    assert_eq!(control_position(-1.0, false, true, false, 0.1), 0.0);
    assert_eq!(control_position(1.0, false, true, false, 0.1), 1.0);
}

#[test]
fn a_frame_flies_whole_steps_and_keeps_the_rest() {
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    let mut none = nothing();
    assert_eq!(f.frame(&mut p, &mut d, &controls(), &settings(), 2.5 * STEP, &mut none).steps, 2);
    assert_eq!(f.frame(&mut p, &mut d, &controls(), &settings(), 0.5 * STEP, &mut none).steps, 1, "the half step kept");
    assert_eq!(
        f.frame(&mut p, &mut d, &controls(), &settings(), 10.0, &mut none).steps,
        10,
        "a long gap: a tenth of a second"
    );
}

#[test]
fn zoom_scales_the_drone_about_the_pivot() {
    // Zoom at 2 a second for a second: twice as far from the pivot and twice as big; the clip planes with it
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    let c = Controls { zoom: 2.0, ..controls() };
    for _ in 0..100 {
        f.frame(&mut p, &mut d, &c, &settings(), STEP, &mut sel(0.0, 1));
    }
    assert!(near(p.position[0], 20.0) && near(p.scale, 2.0), "{p:?}");
    assert!(near(f.clip_start, 0.2) && near(f.clip_end, 2e4));
}

#[test]
fn auto_scale_keeps_the_drone_in_step_with_its_distance() {
    // The drone still, what it measures to brought from 10 to 5 away: half its size
    let s = Settings { auto_scale: true, ..settings() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(5.0, 1));
    assert!(near(p.scale, 0.5), "{}", p.scale);
    // Another selection starts over: the drone keeps its size
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(9.0, 2));
    assert!(near(p.scale, 0.5));
}

#[test]
fn max_distance_holds_auto_scale_and_the_worlds_rescales_carry_it() {
    // Max Distance 20, the drone 10 from what it measures to: out to 40, it grows only as far as 20 does (twice), then
    // back in to 15 it's in step again (1.5)
    let s = Settings { auto_scale: true, auto_scale_max_distance: 20.0, ..settings() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(-30.0, 1));
    assert!(near(p.scale, 2.0), "held at Max Distance: {}", p.scale);
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(-5.0, 1));
    assert!(near(p.scale, 1.5), "back in step: {}", p.scale);
    // The host's world relabeled 4 times bigger (a loop): Max Distance goes with it, 80 of these units; the drone 60
    // away (15 of the old) at scale 6, out to 80 it's in step still (8), past it it holds (without the carry, 20 would
    // have held it at 6)
    f.rescale(4.0, [0.0; 3]);
    (p.position, p.scale) = ([p.position[0] * 4.0, 0.0, 0.0], p.scale * 4.0);
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(-20.0, 1));
    assert!(near(p.scale, 6.0), "{}", p.scale);
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(-40.0, 1));
    assert!(near(p.scale, 8.0), "carried to 80: {}", p.scale);
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(-80.0, 1));
    assert!(near(p.scale, 8.0), "held past it: {}", p.scale);
}

#[test]
fn max_distance_from_the_start_holds_the_drone_at_its_starting_size() {
    // From the Start, the drone 10 from what it measures to at the start: out to 40, it holds its size (1); another
    // object selected 5 away, out to 30, it grows only as far as the start's 10 (twice)
    let s = Settings { auto_scale: true, auto_scale_max_at_start: true, auto_scale_max_distance: 1000.0, ..settings() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(-30.0, 1));
    assert!(near(p.scale, 1.0), "held at its starting size: {}", p.scale);
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(5.0, 2));
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(-20.0, 2));
    assert!(near(p.scale, 2.0), "another selection: capped at the start's 10, from 5: {}", p.scale);
    // The world relabeled 4 times bigger (a loop): the start's distance goes with it, 40 of these units. A third object
    // selected 20 away, out to 100: grown as far as 40 (twice, to 16); an uncarried 10 would have held it at 8
    f.rescale(4.0, [0.0; 3]);
    (p.position, p.scale) = ([p.position[0] * 4.0, 0.0, 0.0], p.scale * 4.0);
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(20.0, 3));
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(-60.0, 3));
    assert!(near(p.scale, 16.0), "the start's distance, carried: {}", p.scale);
}

/// The drone at the world's origin, still, what it measures to brought to each distance in turn: its size at each
fn sizes_at(f: &mut Features, s: &Settings, distances: &[f64]) -> Vec<f64> {
    let mut p = Pose { position: [0.0; 3], ..pose() };
    let mut d = DroneState::default();
    distances
        .iter()
        .map(|&x| {
            f.frame(&mut p, &mut d, &controls(), s, STEP, &mut sel(x, 1));
            p.scale
        })
        .collect()
}

#[test]
fn a_drone_taking_off_from_a_surface_keeps_its_size_till_least_start() {
    // From exactly on what auto scale measures to, or a hair off it: its size kept out to LEAST_START, then in step as
    // from there. (From the first distance over 0, or the hair, the drone was millions of times its size a few steps
    // later: 25 December 2026.) By steps of a hundred millionth as by steps longer than ON_SURFACE
    let s = Settings { auto_scale: true, ..settings() };
    for start in [0.0, 1e-12, 0.5 * ON_SURFACE] {
        let sizes = sizes_at(&mut Features::new(0.1, 1e4), &s, &[start, 3e-8, 0.02, 0.05, LEAST_START, 1.0, 5.0, 0.05]);
        let expected = [1.0, 1.0, 1.0, 1.0, 1.0, 10.0, 50.0, 0.5];
        assert!(sizes.iter().zip(&expected).all(|(&a, &b)| near(a, b)), "from {start}: {sizes:?}");
        let sizes = sizes_at(&mut Features::new(0.1, 1e4), &s, &[start, 0.03, 0.06, 0.2]);
        assert!(near(sizes[2], 1.0) && near(sizes[3], 2.0), "from {start}: {sizes:?}");
    }
    // Toward it before it has been that far off, it's in step, and back out to the furthest it had been its size again
    let sizes = sizes_at(&mut Features::new(0.1, 1e4), &s, &[0.0, 0.04, 0.01, 0.02, 0.04, 0.08, 0.02, 0.4]);
    let expected = [1.0, 1.0, 0.25, 0.5, 1.0, 1.0, 0.25, 4.0];
    assert!(sizes.iter().zip(&expected).all(|(&a, &b)| near(a, b)), "{sizes:?}");
    // Down onto it and up again before that, the size it had there
    let sizes = sizes_at(&mut Features::new(0.1, 1e4), &s, &[0.0, 0.01, 3e-8, 2e-8, 0.005, 0.01]);
    let expected = [1.0, 1.0, 0.1, 0.1, 0.5, 1.0];
    assert!(sizes.iter().zip(&expected).all(|(&a, &b)| near(a, b)), "{sizes:?}");
    // Taken over by another flight's features before that (a map loaded again), it goes on as it would have
    let mut f = Features::new(0.1, 1e4);
    sizes_at(&mut f, &s, &[0.0, 0.02]);
    let mut g = Features::new(0.1, 1e4);
    g.resume(&f, 1.0);
    let sizes = sizes_at(&mut g, &s, &[0.02, 0.05, 1.0]);
    assert!(near(sizes[1], 1.0) && near(sizes[2], 10.0), "{sizes:?}");
    // Flown along a floor from exactly on it, how far off it is only the rounding of its nearest point: its size kept.
    // (It shrank to the least the scale's limits let it, the floor's nearest point a thousandth as far off as before)
    let sizes = sizes_at(&mut Features::new(0.1, 1e4), &s, &[0.0, 5e-8, 3e-11, 2e-6, 0.0, 1e-13, 4e-7]);
    assert!(sizes.iter().all(|&a| near(a, 1.0)), "{sizes:?}");
    // (and its speed: the point a rounding ahead of it, each step was held short of that)
    let s_ahead = Settings { auto_scale: true, auto_scale_mesh: true, ..vacuum() };
    let mut floor = |p: [f64; 3]| Some(Target { nearest: Some([p[0] + 1e-7, p[1], 0.0]), ..target(0.0, 1) });
    let (mut f, mut p) = (Features::new(0.1, 1e4), Pose { position: [0.0; 3], ..pose() });
    let mut d = DroneState { velocity: [10.0, 0.0, 0.0], ..DroneState::default() };
    for _ in 0..100 {
        f.frame(&mut p, &mut d, &controls(), &s_ahead, STEP, &mut floor);
    }
    assert!(near(p.position[0], 10.0) && near(p.scale, 1.0), "{p:?}");
    // Selected from off it, however many times bigger the drone's meter is than that's far, it's in step from there
    let sizes = sizes_at(&mut Features::new(0.1, 1e4), &s, &[ON_SURFACE, 0.2, 0.05, 1e-6]);
    assert!(near(sizes[1], 200.0) && near(sizes[2], 50.0) && near(sizes[3], 1e-3), "{sizes:?}");
}

#[test]
fn max_distance_from_the_start_holds_a_drone_that_starts_on_a_surface() {
    // From the Start, the drone exactly on what it measures to at the start, or a hair off it: it grows no bigger than
    // it started however far it flies, and flown back in it shrinks as if it had started LEAST_START off. (The cap was
    // never taken from exactly on it, so nothing held the drone; a hair off it, it was the hair, and the drone kept its
    // size right down to the surface.)
    let s = Settings { auto_scale: true, auto_scale_max_at_start: true, ..settings() };
    for start in [0.0, 1e-9] {
        let mut f = Features::new(0.1, 1e4);
        let sizes = sizes_at(&mut f, &s, &[start, 3e-8, 0.07, 1.0, 300.0, 1.0, 0.05, 0.001, 0.05, 300.0]);
        let expected = [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.01, 0.5, 1.0];
        assert!(sizes.iter().zip(&expected).all(|(&a, &b)| near(a, b)), "from {start}: {sizes:?}");
    }
    // Auto scale's Mesh switched on, from exactly on the object's surface with its origin 5 away, or from a hair off its
    // origin with its surface 5 away: measured to the surface from then on, the cap with it
    for (origin, surface) in [(5.0, 0.0), (1e-9, 5.0)] {
        let (mut f, mut d) = (Features::new(0.1, 1e4), DroneState::default());
        let mut p = Pose { position: [0.0; 3], ..pose() };
        for (mesh, away) in [(false, 0.0), (true, 0.0), (true, 1e-8), (true, 3.0), (true, 400.0)] {
            let s = Settings { auto_scale_mesh: mesh, ..s };
            let mut object =
                |_: [f64; 3]| Some(Target { nearest: Some([surface + away, 0.0, 0.0]), ..target(origin + away, 1) });
            f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut object);
            assert!(near(p.scale, 1.0), "{} at {away} from {surface}", p.scale);
        }
    }
}

#[test]
fn scale_limits_hold_back() {
    // Scaling up by hand past max_scale 1.5: held at it
    let s = Settings { max_scale: 1.5, ..settings() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    let c = Controls { scale: 4.0, ..controls() };
    for _ in 0..100 {
        f.frame(&mut p, &mut d, &c, &s, STEP, &mut sel(0.0, 1));
    }
    assert!(near(p.scale, 1.5), "{}", p.scale);
}

#[test]
fn a_scale_control_held_on_at_a_limit_is_felt_at_once_the_other_way() {
    // Held up at the most size or down at the least for three seconds, the drone 10 off what's selected: scaled the
    // other way, it changes from the first step on, as if the control had never been held on; and let go, auto scale
    // goes by the distance as before (at a limit the control's own share was kept as if auto scale owed it, a thousand
    // times here, and nothing changed the drone's size till that was worked off)
    let s = Settings { auto_scale: true, min_scale: 0.001, max_scale: 1.0, ..settings() };
    for (limit, on, back) in [(1.0, 6.0, 1.0 / 6.0), (0.001, 1.0 / 6.0, 6.0)] {
        let held = || {
            let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
            p.scale = limit;
            let c = Controls { scale: on, ..controls() };
            for _ in 0..300 {
                f.frame(&mut p, &mut d, &c, &s, STEP, &mut sel(0.0, 1));
            }
            assert!(near(p.scale, limit), "held on at {limit}: {}", p.scale);
            (f, p, d)
        };
        let (mut f, mut p, mut d) = held();
        f.frame(&mut p, &mut d, &Controls { scale: back, ..controls() }, &s, STEP, &mut sel(0.0, 1));
        assert!(near(p.scale / limit, back.powf(STEP)), "at {limit}, a step back: {}", p.scale / limit);
        let (mut f, mut p, mut d) = held();
        let nearer = 10f64.powi(if limit == 1.0 { -2 } else { 2 });
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(10.0 - 10.0 * nearer, 1));
        assert!(near(p.scale / limit, nearer), "at {limit}, the distance {nearer} times: {}", p.scale / limit);
    }
    // What auto scale owes itself is kept: from 4 times as far off, at the most size, with the control held on out
    // there, it's the same size back where it was
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    let still = controls();
    for (scale, away, steps) in [(1.0, 10.0, 1), (1.0, 40.0, 1), (6.0, 40.0, 300), (1.0, 10.0, 1), (1.0, 5.0, 1)] {
        for _ in 0..steps {
            f.frame(&mut p, &mut d, &Controls { scale, ..still }, &s, STEP, &mut sel(10.0 - away, 1));
        }
        assert!(near(p.scale, if away < 10.0 { 0.5 } else { 1.0 }), "{} at {away}", p.scale);
    }
}

#[test]
fn the_brake_thickens_the_air_while_the_throttle_is_at_zero() {
    // Moving at 10 m/s with no thrust: braked, it's down to under half the speed it coasts at after half a second
    // (the air 30 times thicker by then; drag grows with the square of the speed, so slow drones slow gently)
    let s = Settings { auto_brake: true, ..settings() };
    let (mut f, mut p) = (Features::new(0.1, 1e4), pose());
    let mut braked = DroneState { velocity: [10.0, 0.0, 0.0], ..DroneState::default() };
    for _ in 0..50 {
        f.frame(&mut p, &mut braked, &controls(), &s, STEP, &mut nothing());
    }
    let (mut g, mut q) = (Features::new(0.1, 1e4), pose());
    let mut coasting = DroneState { velocity: [10.0, 0.0, 0.0], ..DroneState::default() };
    for _ in 0..50 {
        g.frame(&mut q, &mut coasting, &controls(), &settings(), STEP, &mut nothing());
    }
    assert!(braked.velocity[0] < 0.5 * coasting.velocity[0], "{} against {}", braked.velocity[0], coasting.velocity[0]);
}

#[test]
fn lens_clip_stops_short_of_the_clip_end() {
    // An object past the clip end (4 times as far), the clip start pushed out for 10 s: it stops short of the clip end,
    // where it went on toward the object, and comes back as the control's turned
    let s = Settings { bounded: true, ..settings() };
    let (mut f, mut p, mut d) = (Features::new(0.5, 5e4), pose(), DroneState::default());
    let mut held = |f: &mut Features, effect: f64| {
        let c = Controls { lens_clip: effect, ..controls() };
        for _ in 0..600 {
            f.frame(&mut p, &mut d, &c, &s, 1.0 / 60.0, &mut sel(2e5, 1));
        }
    };
    held(&mut f, 8.0);
    assert!(f.clip_start > 0.9 * f.clip_end && f.clip_start < 0.995 * f.clip_end, "{}..{}", f.clip_start, f.clip_end);
    held(&mut f, 0.125);
    assert!(near(f.clip_start, 0.5) && near(f.clip_end, 5e4), "{}..{}", f.clip_start, f.clip_end);
}

#[test]
fn lens_clip_moves_the_clip_planes() {
    // Unbounded: both planes, 8 a second for a second
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    let c = Controls { lens_clip: 8.0, ..controls() };
    for _ in 0..100 {
        f.frame(&mut p, &mut d, &c, &settings(), STEP, &mut sel(0.0, 1));
    }
    assert!(near(f.clip_start, 0.8) && near(f.clip_end, 8e4), "{} {}", f.clip_start, f.clip_end);
    // Bounded: the clip start pushed out only to a little short of what auto scale measures to (10 away)
    let s = Settings { bounded: true, ..settings() };
    let (mut f, mut p, mut d) = (Features::new(1.0, 1e4), pose(), DroneState::default());
    for _ in 0..100 {
        f.frame(&mut p, &mut d, &c, &s, STEP, &mut sel(0.0, 1));
    }
    assert!(f.clip_start > 1.0 && f.clip_start <= 9.9 + 1e-9, "{}", f.clip_start);
}

/// Nothing selected, and the host's floor 0.1 off a surface at the origin
struct Floored;

impl Surroundings for Floored {
    fn measure(&mut self, _p: [f64; 3]) -> Option<Target> {
        None
    }

    fn floor(&mut self, _p: [f64; 3]) -> Option<([f64; 3], f64)> {
        Some(([0.0; 3], 0.1))
    }
}

#[test]
fn the_hosts_floor_keeps_the_drone_off_the_surface() {
    // Flying at a surface 1 away, at 50 m/s, the host's floor 0.1, nothing selected: held 0.1 off it, its speed into
    // it gone
    let (mut f, mut p) = (Features::new(0.1, 1e4), Pose { position: [1.0, 0.0, 0.0], ..pose() });
    let mut d = DroneState { velocity: [-50.0, 0.0, 0.0], ..DroneState::default() };
    for _ in 0..10 {
        f.frame(&mut p, &mut d, &controls(), &settings(), STEP, &mut Floored);
    }
    assert!(near(p.position[0], 0.1) && d.velocity[0] >= 0.0, "{p:?} {d:?}");
}

#[test]
fn the_pose_shown_is_between_the_last_two_steps() {
    // Zooming in 2x a second about the origin: a step and a half flown, the pose shown is halfway through the step
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    let zooming = Controls { zoom: 2.0, ..controls() };
    let mut origin = sel(0.0, 1);
    assert_eq!(f.frame(&mut p, &mut d, &zooming, &settings(), 1.5 * STEP, &mut origin).steps, 1);
    let shown = f.shown(&p);
    assert!(near(p.scale, 2f64.powf(STEP)));
    assert!(near(shown.scale, 2f64.powf(0.5 * STEP)), "the scale by half the step's ratio: {}", shown.scale);
    assert!(near(shown.position[0], 10.0 + 0.5 * (p.position[0] - 10.0)), "the position halfway: {:?}", shown.position);
    // The host's units made 2x bigger about (1, 0, 0) (a map's loop): what's shown moves with them, no jump
    let offset = [1.0, 0.0, 0.0];
    p.position = [offset[0] + 2.0 * p.position[0], 2.0 * p.position[1], 2.0 * p.position[2]];
    p.scale *= 2.0;
    f.rescale(2.0, offset);
    let again = f.shown(&p);
    assert!(near(again.position[0], 1.0 + 2.0 * shown.position[0]) && near(again.scale, 2.0 * shown.scale));
    assert!(near(f.clip_start, 2.0 * 0.1 * 2f64.powf(STEP)), "the clip planes with them: {}", f.clip_start);
    // Moved by the host itself: shown where it is
    f.hold();
    assert_eq!(f.shown(&p).position, p.position);
}

/// A vector turned by a quaternion (the core's rotation matrix)
fn turned(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let m = eternal_tide_core::physics::rotation_matrix(q);
    [0, 1, 2].map(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}

/// A world vector in the frame's own axes
fn in_frame(frame: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    turned([frame[0], -frame[1], -frame[2], -frame[3]], v)
}

#[test]
fn orbit_turns_the_drone_about_the_selected_object() {
    // The orbit switch on, yawing at 1 rad/s for a second about the world's axes, the camera looking ahead: the drone
    // goes a radian round the object, the same distance away, its frame turned with it, and the drone turned by the
    // orbit alone (the sticks don't turn it in place as well)
    let s = vacuum();
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    let c = Controls { orbit: 1.0, commands: Commands { yaw_rate: 1.0, ..Commands::default() }, ..controls() };
    for _ in 0..100 {
        f.frame(&mut p, &mut d, &c, &s, STEP, &mut sel(0.0, 1));
    }
    let (sin, cos) = (-1f64).sin_cos();
    assert!(near(p.position[0], 10.0 * cos) && near(p.position[1], 10.0 * sin), "{:?}", p.position);
    let x = turned(p.frame, [1.0, 0.0, 0.0]);
    assert!(near(x[0], cos) && near(x[1], sin), "the frame turned with it: {x:?}");
    let ahead = turned(p.orientation, [1.0, 0.0, 0.0]);
    assert!(near(ahead[0], cos) && near(ahead[1], sin), "turned by the orbit alone: {ahead:?}");
}

#[test]
fn an_orbit_round_a_big_globe_is_shown_at_the_drones_height() {
    // Round a globe from a hundred to a trillion times the drone's height in radius, flying on as it orbits, the world
    // brought back under the drone every frame as the hosts do: shown between two steps, the drone is at the height it
    // flies at. In a straight line between them it was R x angle^2 / 8 under it, 4,000 heights at a radius of a billion
    let s = vacuum();
    for radius in [3e2, 3e6, 3e9, 3e12] {
        let mut center = [0.0, 0.0, -radius];
        let (mut f, mut d) =
            (Features::new(0.5, 5e4), DroneState { velocity: [0.0, 2.0, 0.0], ..DroneState::default() });
        let mut p = Pose { position: [0.0, 0.0, 3.0], ..pose() };
        let c = Controls { orbit: 1.0, commands: Commands { pitch_rate: 1.0, ..Commands::default() }, ..controls() };
        let height = |at: [f64; 3], center: [f64; 3]| distance(at, center) - radius;
        let mut between = 0;
        for _ in 0..48 {
            let globe = Target { origin: center, ..target(0.0, 1) };
            f.frame(&mut p, &mut d, &c, &s, 1.0 / 24.0, &mut |_: [f64; 3]| Some(globe));
            let (shown, flown) = (f.shown(&p), height(p.position, center));
            assert!(
                (height(shown.position, center) - flown).abs() < 0.02 + 1e-15 * radius,
                "radius {radius:e}: shown {} up, flown {flown}",
                height(shown.position, center)
            );
            between += usize::from(distance(shown.position, p.position) > 1e-4 * radius);
            let offset = shown.position.map(|x| -x);
            f.rescale(1.0, offset);
            for k in 0..3 {
                p.position[k] += offset[k];
                center[k] += offset[k];
            }
            // (and the pose shown went with it)
            assert!(distance(f.shown(&p).position, [0.0; 3]) < 1e-9 + 1e-15 * radius, "{:?}", f.shown(&p).position);
        }
        assert!(between > 10, "frames shown between two steps: {between}");
    }
}

#[test]
fn zoom_and_orbit_deep_in_a_map_hold_the_height_over_its_ground() {
    // A map so deep that its center is a quadrillion units and more away: turned or scaled about it, the drone's height
    // went in float64's rounding (3 up, it was moved by eighths of a unit, then by thousands). They go about the
    // ground straight below instead; tidal lock without its Mesh setting still keeps the way to the center
    let s = Settings { tidal_lock: true, ..vacuum() };
    for depth in [1e9, 1e15, 1e19, 1e35] {
        let ground = |p: [f64; 3]| {
            let (nearest, surface_only) = (Some([p[0], p[1], 0.0]), true);
            Some(Target { origin: [0.0, 0.0, -depth], nearest, surface_only, ..target(0.0, 1) })
        };
        let start = Pose { position: [0.0, 0.0, 3.0], ..pose() };
        let fly = |c: Controls| {
            let (mut f, mut p, mut d) = (Features::new(0.5, 5e4), start, DroneState::default());
            f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { ground });
            for _ in 0..50 {
                f.frame(&mut p, &mut d, &c, &s, STEP, &mut { ground });
            }
            p
        };
        let zoomed = fly(Controls { zoom: 0.25, ..controls() });
        if depth > 1e12 {
            assert!((zoomed.position[2] - 1.5).abs() < 1e-9, "depth {depth:e}: zoomed to {:?}", zoomed.position);
            let c =
                Controls { orbit: 1.0, commands: Commands { pitch_rate: 0.5, ..Commands::default() }, ..controls() };
            let orbited = fly(c);
            assert!((orbited.position[2] - 3.0).abs() < 0.01, "depth {depth:e}: orbited to {:?}", orbited.position);
            let same: f64 = (0..4).map(|k| start.orientation[k] * orbited.orientation[k]).sum();
            assert!(near(same, 0.125f64.cos()), "depth {depth:e}: turned with it, {:?}", orbited.orientation);
        } else {
            // (within reach, about the center: half the way to it in half a second)
            assert!((zoomed.position[2] / (-0.5 * depth) - 1.0).abs() < 1e-6, "zoomed to {:?}", zoomed.position);
        }
    }
}

#[test]
fn an_orbit_carried_or_scaled_by_its_host_is_shown_carried() {
    // Two drones orbit a globe, one of them carried half a step on (what it rides on turned, grew and moved) and its
    // world's units made 4 times smaller: it's shown where the other is, moved as they moved it
    let (s, globe) = (vacuum(), Target { origin: [0.0, 0.0, -1e6], ..target(0.0, 1) });
    let c = Controls { orbit: 1.0, commands: Commands { pitch_rate: 1.0, ..Commands::default() }, ..controls() };
    let mut still = (Features::new(0.5, 5e4), pose(), DroneState::default());
    still.0.frame(&mut still.1, &mut still.2, &c, &s, 1.5 * STEP, &mut |_: [f64; 3]| Some(globe));
    let mut ridden = still.clone();
    let (turn, size, offset) = (yaw(std::f64::consts::FRAC_PI_2), 2.0, [5.0, -1.0, 0.5]);
    ridden.0.carry(&mut ridden.1, &mut ridden.2, turn, size, offset);
    let (at, now) = (still.0.shown(&still.1).position, ridden.0.shown(&ridden.1).position);
    let to = [offset[0] - size * at[1], offset[1] + size * at[0], offset[2] + size * at[2]];
    assert!(distance(at, still.1.position) > 1e3, "shown between two steps");
    assert!(distance(now, to) < 1e-7, "carried: shown {now:?}, not {to:?}");
    ridden.0.rescale(0.25, [1.0, 2.0, 3.0]);
    let moved = |p: [f64; 3]| [1.0 + 0.25 * p[0], 2.0 + 0.25 * p[1], 3.0 + 0.25 * p[2]];
    ridden.1.position = moved(ridden.1.position);
    let again = ridden.0.shown(&ridden.1).position;
    assert!(distance(again, moved(now)) < 1e-7, "scaled: shown {again:?}, not {:?}", moved(now));
}

#[test]
fn tidal_lock_keeps_the_object_at_the_same_angle() {
    // Flying past the object at 10 m/s: from the first step on, the way to it and the drone's velocity stay the same
    // in the drone's frame (it turns with its flight around the object)
    let s = Settings { tidal_lock: true, ..vacuum() };
    let (mut f, mut p) = (Features::new(0.1, 1e4), pose());
    let mut d = DroneState { velocity: [0.0, 10.0, 0.0], ..DroneState::default() };
    let way = |p: &Pose| {
        let v = in_frame(p.frame, [-p.position[0], -p.position[1], -p.position[2]]);
        let n = distance(v, [0.0; 3]);
        v.map(|x| x / n)
    };
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    let (first, velocity) = (way(&p), in_frame(p.frame, d.velocity));
    for _ in 0..50 {
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    }
    let (now, v) = (way(&p), in_frame(p.frame, d.velocity));
    assert!(distance(first, now) < 1e-9, "the way to it: {first:?} then {now:?}");
    assert!(distance(velocity, v) < 1e-9, "the velocity: {velocity:?} then {v:?}");
}

#[test]
fn gravity_pulls_toward_the_selected_object() {
    // Gravity -9.81 with the object 10 away along -x: after a second the drone falls toward it at about 9.81 m/s (the
    // first step, before anything was measured, pulled down the frame's Z)
    let s = Settings { gravity: -9.81, ..vacuum() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    for _ in 0..100 {
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    }
    assert!(d.velocity[0] < -9.5 && d.velocity[0] > -9.9, "{:?}", d.velocity);
    assert!(
        d.velocity[2] < 0.0 && d.velocity[2] > -9.81 * STEP - 1e-12,
        "the first step's fall, then pulled back up toward the object: {:?}",
        d.velocity
    );
}

#[test]
fn wrap_jumps_by_whole_ranges_and_the_readouts_leave_it_out() {
    // 10 m/s along x, wrapping at +-10 about the origin: a step past 10 comes back in at -10, and what's shown jumps
    // with it; the speed reads 10 m/s, the jump of 20 m left out
    let wrap = Wrap { ranges: [Some((-10.0, 10.0)); 3], rotation: NO_TURN, pivot: Some([0.0; 3]) };
    let s = Settings { wrap: Some(wrap), ..vacuum() };
    let (mut f, mut p) = (Features::new(0.1, 1e4), Pose { position: [9.95, 0.0, 0.0], ..pose() });
    let mut d = DroneState { velocity: [10.0, 0.0, 0.0], ..DroneState::default() };
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    assert!((p.position[0] + 9.95).abs() < 1e-9, "{:?}", p.position);
    assert!((f.shown(&p).position[0] + 10.05).abs() < 1e-9, "shown a step back, jumped too: {:?}", f.shown(&p));
    for _ in 1..READ_STEPS {
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    }
    let r = f.readings.expect("read after READ_STEPS steps");
    assert!((r.speed.unwrap() - 1.0).abs() < 1e-9, "log10 of 10 m/s: {r:?}");
    assert!((r.altitude.unwrap() - p.position[0].abs().log10()).abs() < 1e-9 && r.scale == 0.0, "{r:?}");
}

#[test]
fn a_loop_keeps_the_scale_within_its_limits() {
    // Zooming in at 4 a second for two seconds, looping by 4 at scales 0.5 and 2: the drone stays within them, as far
    // from the object for its size as it was
    let s = Settings { min_scale: 0.5, max_scale: 2.0, loop_factor: Some(4.0), ..vacuum() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    let c = Controls { zoom: 0.25, ..controls() };
    for _ in 0..200 {
        f.frame(&mut p, &mut d, &c, &s, STEP, &mut sel(0.0, 1));
        assert!((0.5..=2.0).contains(&p.scale), "{}", p.scale);
    }
    assert!(near(p.position[0] / p.scale, 10.0), "{p:?}");
    assert!(near(f.clip_start / p.scale, 0.1), "the clip planes loop with it: {}", f.clip_start);
}

#[test]
fn stop_at_surface_takes_back_a_step_through_a_plane() {
    // Auto scale on Z alone measures to the plane z = 0; a step at 500 m/s from 1 above it would end 4 below: it's
    // taken back to halfway to the plane instead
    let z_only = SplitAxes { axes: [false, false, true], rotation: NO_TURN };
    let s = Settings { auto_scale: true, auto_scale_axes: Some(z_only), ..vacuum() };
    let (mut f, mut p) = (Features::new(0.1, 1e4), Pose { position: [0.0, 0.0, 1.0], ..pose() });
    let mut d = DroneState::default();
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    d.velocity = [0.0, 0.0, -500.0];
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    assert!(near(p.position[2], 0.5), "{:?}", p.position);
}

#[test]
fn a_long_orbit_stays_a_rotation() {
    // Orbiting about the camera's axes for 30 s with the zoom scene's camera on its drone (a quaternion a hair off unit
    // length): the drone's quaternions stay unit, its distance from the object kept
    let c = [4.371138828673793e-08, -1.0, 6.716431288222727e-17, -6.716431288222727e-17];
    let view = [0.5209147930145264, 0.38184893131256104, -0.45135077834129333, -0.6157284379005432];
    let orientation = eternal_tide_core::physics::quat_multiply(view, [c[0], -c[1], -c[2], -c[3]]);
    let s = Settings { orbit_axes: OrbitAxes::Drone, camera: c, ..vacuum() };
    let (mut f, mut d) = (Features::new(1.0, 1e5), DroneState::default());
    let mut p = Pose { position: [27.5, 0.0, 0.0], orientation, frame: NO_TURN, scale: 10.0 };
    let k = Controls {
        orbit: 1.0,
        commands: Commands { yaw_rate: 3.0, pitch_rate: 1.0, ..Commands::default() },
        ..controls()
    };
    for _ in 0..3000 {
        f.frame(&mut p, &mut d, &k, &s, STEP, &mut sel(0.0, 1));
    }
    let norm = |q: [f64; 4]| (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    assert!((norm(p.orientation) - 1.0).abs() < 1e-12 && (norm(p.frame) - 1.0).abs() < 1e-12, "{p:?}");
    assert!((distance(p.position, [0.0; 3]) - 27.5).abs() < 1e-9, "{p:?}");
}

#[test]
fn new_scale_limits_take_hold_at_once() {
    // At scale 1, the limits become 4 to 16 (a click's config) with a loop by 8: looped up to 8 at once, as far from
    // the object for its size as before; without the loop, held at the nearer limit, in place
    let s = Settings { min_scale: 4.0, max_scale: 16.0, loop_factor: Some(8.0), ..vacuum() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    assert!(near(p.scale, 8.0) && near(p.position[0], 80.0), "{p:?}");
    let s = Settings { loop_factor: None, ..s };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    assert!(near(p.scale, 4.0) && near(p.position[0], 10.0), "{p:?}");
    // With nothing selected too (the add-on's fit_scale_range() holds it whatever's selected), not at the next scaling
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut nothing());
    assert!(near(p.scale, 4.0) && near(p.position[0], 10.0), "{p:?}");
    assert!(near(f.clip_start, 0.4), "the clip planes with it: {}", f.clip_start);
}

#[test]
fn finite_limits_hold_a_long_flight_without_a_loop() {
    // A float32 host's limits (Blender's: Live::set_hold_limits() in the flight crate passes them on), no loop. The
    // scale control held down (1/6 a second) for a minute with nothing selected: held at min_scale, the clip planes
    // with it; with no limits (a float64 host's), it goes on shrinking, as Blender's float32 drone can't follow
    let held = Settings { min_scale: 1e-3, max_scale: 1e3, ..vacuum() };
    let down = Controls { scale: 1.0 / 6.0, ..controls() };
    for (s, limited) in [(held, true), (vacuum(), false)] {
        let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
        for _ in 0..6000 {
            f.frame(&mut p, &mut d, &down, &s, STEP, &mut nothing());
        }
        if limited {
            assert!(near(p.scale, 1e-3) && near(f.clip_start / p.scale, 0.1), "held at min_scale: {p:?}");
        } else {
            assert!(p.scale < 1e-40, "unlimited, it shrinks on: {}", p.scale);
        }
    }
    // Zooming in about the selected object for 20 s: held at min_scale, its place scaled about the object as far as the
    // limit let it (10 away at scale 1, so 1e-2 away at 1e-3)
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    let zoom_in = Controls { zoom: 0.25, ..controls() };
    for _ in 0..2000 {
        f.frame(&mut p, &mut d, &zoom_in, &held, STEP, &mut sel(0.0, 1));
    }
    assert!(near(p.scale, 1e-3) && near(p.position[0], 1e-2), "{p:?}");
    // Auto scale's owed share: the object comes 5 times nearer (scale 0.2 wanted, held at min_scale 0.5, 0.4 owed),
    // then back out by 2.5 (the owed share paid: still 0.5) and by 2 more: back at scale 1 where it started, not 2.5
    let s = Settings { auto_scale: true, min_scale: 0.5, max_scale: 1e3, ..vacuum() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    for (x, scale) in [(0.0, 1.0), (8.0, 0.5), (5.0, 0.5), (0.0, 1.0)] {
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(x, 1));
        assert!(near(p.scale, scale), "the object at {x}: scale {} (wanted {scale})", p.scale);
    }
}

/// A plane at z = 0 as a host measures it: a surface it always measures to (a surface map's; a sphere's at the
/// drone's size), a step down through it crossing it (stop at surface) if `crossing`, else with no crossing() given
struct Floor {
    crossing: bool,
}

impl Surroundings for Floor {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        let below = [p[0], p[1], 0.0];
        Some(Target {
            origin: [0.0, 0.0, -1e3],
            nearest: Some(below),
            surface_only: true,
            rotation: NO_TURN,
            selection: 1,
        })
    }

    fn crossing(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
        (self.crossing && a[2] > 0.0 && b[2] <= 0.0).then_some((a[2], b[2]))
    }
}

#[test]
fn a_fast_drone_never_flies_through_what_auto_scale_measures_to() {
    // Straight down at a plane (a surface measured to, with stop at surface's crossing() and without) or at an origin,
    // from 10 of its meters (where a surface map starts it) or 0.25 (grown up to it by hand), at 30 N to 10 kN (a
    // gamepad's full throttle is 100 N: a 0.5 kg drone's top speed 71 m/s, 0.71 of its meters a step), in frames of
    // 1/60 and 1/20 s: it comes in and shrinks, never reaching it. Auto scale shrinks it after each step by the distance
    // the step left; a step longer than the distance (from 0.25 m at 30 N on) came out on the far side.
    let s = Settings { auto_scale: true, auto_brake: true, ..settings() };
    for thrust in [30.0, 100.0, 300.0, 1000.0, 10_000.0] {
        for dt in [1.0 / 60.0, 1.0 / 20.0] {
            for meters in [10.0, 0.25] {
                for kind in ["surface", "surface with no crossing()", "origin"] {
                    let mut world: Box<dyn Surroundings> = match kind {
                        "surface" => Box::new(Floor { crossing: true }),
                        "origin" => Box::new(sel(0.0, 1)),
                        _ => Box::new(Floor { crossing: false }),
                    };
                    // Upside down (its thrust straight down), 10 units up and that many of its meters
                    let upside_down = [0.0, 1.0, 0.0, 0.0];
                    let scale = 10.0 / meters;
                    let mut p = Pose { position: [0.0, 0.0, 10.0], orientation: upside_down, frame: NO_TURN, scale };
                    let (mut f, mut d) = (Features::new(0.1, 1e4), DroneState::default());
                    // (a step at rest first: the distance taken where it was selected)
                    f.frame(&mut p, &mut d, &controls(), &s, STEP, world.as_mut());
                    let c = Controls { commands: Commands { thrust, ..Commands::default() }, ..controls() };
                    let mut flown = 0.0;
                    while flown < 3.0 {
                        f.frame(&mut p, &mut d, &c, &s, dt, world.as_mut());
                        flown += dt;
                        assert!(
                            p.position[2] > 0.0,
                            "{kind}, {thrust} N, frames of {dt:.3} s, from {meters} m: through after {flown:.3} s: {p:?}"
                        );
                    }
                    assert!(
                        p.scale < 0.01 * scale,
                        "{kind}, {thrust} N, {dt:.3} s, from {meters} m: not coming in: {p:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_host_move_through_the_surface_is_never_shown_under_it() {
    // The host moves the drone itself (free flight, a test's jump) from 1 over a plane to 4 under it, and the next
    // frame's step takes it back out (stop at surface: halfway to the plane from where the last step left it): shown
    // where that step ended, not between there and where the host put it (the Earth's drone drawn 90 m under the ground
    // for a frame: deselect_through.gd, 19 December 2026). The frames a step and a half: the step, and half the next.
    let s = Settings { auto_scale: true, ..vacuum() };
    let mut world = Floor { crossing: true };
    let (mut f, mut d) = (Features::new(0.1, 1e4), DroneState::default());
    let mut p = Pose { position: [0.0, 0.0, 1.0], ..pose() };
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut world);
    p.position[2] = -4.0;
    f.hold();
    f.frame(&mut p, &mut d, &controls(), &s, 1.5 * STEP, &mut world);
    assert!(near(p.position[2], 0.5), "taken back halfway to the plane: {p:?}");
    let shown = f.shown(&p);
    assert!(shown.position[2] > 0.0, "shown under the plane: {shown:?}");
    // The steps after it shown between as ever: climbing at 10 m/s, the pose shown half a step back
    d.velocity = [0.0, 0.0, 10.0];
    let was = p.position[2];
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut world);
    assert!(near(f.shown(&p).position[2], (was + p.position[2]) / 2.0), "{:?} {p:?}", f.shown(&p));
}

/// A floor at Z = 0, selected (a surface map's: auto scale measures to the point below), with a fold of it standing
/// across the way at X = 0.5: a step past it crosses the surface (the host's crossing()), though the point below is
/// still the floor's
struct Fold;

impl Surroundings for Fold {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        Some(Target {
            origin: [0.0; 3],
            nearest: Some([p[0], p[1], 0.0]),
            surface_only: true,
            rotation: NO_TURN,
            selection: 1,
        })
    }

    fn crossing(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
        ((a[0] - 0.5) * (b[0] - 0.5) < 0.0).then(|| (0.5 - a[0], 0.5 - b[0]))
    }
}

#[test]
fn a_step_stopped_at_the_surface_is_measured_from_where_it_stopped() {
    // Skimming the floor 0.01 over it at 100 m/s, across the way to a fold: the step (1 long) crosses the fold, and
    // stop at surface takes the drone back to where it started (no nearer than half the lower bound, 1). Auto scale
    // measured where the step had ended, 1 away along the floor, and grew the drone 100 times for it; the next step,
    // 100 times as long, was measured from 100 away, and the drone grew without end, frozen in place: the user's
    // smooth monkey, 12 December 2026, flown at the floor (a scale of 10^42 in a second and a half, then not a number)
    let s = Settings { auto_scale: true, auto_scale_mesh: true, default_clip_start: 2.0, ..vacuum() };
    let (mut f, mut p) = (Features::new(0.1, 1e4), Pose { position: [0.0, 0.0, 0.01], ..pose() });
    let mut d = DroneState::default();
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Fold);
    d.velocity = [100.0, 0.0, 0.0];
    for _ in 0..10 {
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Fold);
    }
    assert!(p.scale <= 1.0 + 1e-9, "the drone grew {} times", p.scale);
    assert!(p.position[0] < 0.5, "stopped short of the fold: {:?}", p.position);
}

/// A floor at Z = 0 and a wall across it at X = 1, one surface, selected: the nearer of the two is measured to, and a
/// step through either crosses it
struct Corner;

impl Surroundings for Corner {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        let nearest = if (1.0 - p[0]).abs() < p[2].abs() { [1.0, p[1], p[2]] } else { [p[0], p[1], 0.0] };
        Some(Target { origin: [0.0; 3], nearest: Some(nearest), surface_only: true, rotation: NO_TURN, selection: 1 })
    }

    fn crossing(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
        let through = |a: f64, b: f64| (a * b < 0.0).then_some((a, b));
        through(1.0 - a[0], 1.0 - b[0]).or(through(a[2], b[2]))
    }
}

#[test]
fn a_drone_grown_too_big_flies_on_at_what_it_would_fly_through() {
    // Over the floor at the wall, 100 m/s, grown to where the clip start is far longer than the way there: it nears the
    // wall, smaller with it, and is never through. Held half the lower bound off (5 here), it was put back where each
    // step began, and stood still in front of the wall till it was shrunk (the Cantor Cubes and the Sierpinski
    // tetrahedron, 26 December 2026)
    let s = Settings { auto_scale: true, auto_scale_mesh: true, default_clip_start: 1.0, ..vacuum() };
    let big = Pose { position: [0.0, 0.0, 0.3], scale: 10.0, ..pose() };
    let fly = |s: &Settings, steps: usize| {
        let (mut f, mut p, mut d) = (Features::new(1.0, 1e4), big, DroneState::default());
        f.frame(&mut p, &mut d, &controls(), s, STEP, &mut Corner);
        d.velocity = [100.0, 0.0, 0.0];
        for step in 0..steps {
            let left = 1.0 - p.position[0];
            f.frame(&mut p, &mut d, &controls(), s, STEP, &mut Corner);
            assert!(p.position[0] < 1.0, "through the wall at step {step}: {p:?}");
            assert!(1.0 - p.position[0] <= 0.6 * left || s.min_scale == big.scale, "stood still at step {step}: {p:?}");
        }
        p
    };
    let p = fly(&s, 12);
    // (in step with how near the wall is, as big for it as it was for the floor)
    assert!(near(p.scale / (1.0 - p.position[0]), 10.0 / 0.3), "{p:?}");
    // As small as it may be already, and in a scene that doesn't loop, it can't be made to fit: it's stopped
    let p = fly(&Settings { min_scale: 10.0, ..s }, 12);
    assert!(p.position[0] == 0.0 && p.scale == 10.0, "{p:?}");
}

/// A selection measured as not a number from a step on (any host's bad measure)
struct Broken(u32);

impl Surroundings for Broken {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        self.0 += 1;
        let nearest = if self.0 > 3 { [f64::NAN; 3] } else { [p[0], p[1], 0.0] };
        Some(Target { origin: [0.0; 3], nearest: Some(nearest), surface_only: true, rotation: NO_TURN, selection: 1 })
    }
}

#[test]
fn a_step_out_of_the_numbers_range_is_undone() {
    // Auto scale measuring to a point that isn't a number: the drone held where it was, stopped, its scale and clip
    // planes as they were, and flown on from there once the measure is a number again
    let s = Settings { auto_scale: true, auto_scale_mesh: true, ..vacuum() };
    let (mut f, mut p) = (Features::new(0.1, 1e4), Pose { position: [0.0, 0.0, 10.0], ..pose() });
    let mut d = DroneState { velocity: [1.0, 0.0, 0.0], ..DroneState::default() };
    let mut world = Broken(0);
    for _ in 0..10 {
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut world);
    }
    let finite = |v: &[f64]| v.iter().all(|x| x.is_finite());
    assert!(finite(&p.position) && p.scale.is_finite() && p.scale > 0.0, "{p:?}");
    assert!(f.clip_start.is_finite() && f.clip_end.is_finite(), "{} {}", f.clip_start, f.clip_end);
    assert_eq!(d.velocity, [0.0; 3], "stopped");
    world.0 = 0;
    d.velocity = [1.0, 0.0, 0.0];
    let was = p.position;
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut world);
    assert!(p.position[0] > was[0], "flown on: {:?} from {was:?}", p.position);
}

/// A point at the origin that can't be measured from farther than 50 away
struct NearOnly;

impl Surroundings for NearOnly {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        let origin = if distance(p, [0.0; 3]) > 50.0 { [f64::NAN; 3] } else { [0.0; 3] };
        Some(Target { origin, nearest: None, surface_only: false, rotation: NO_TURN, selection: 1 })
    }
}

#[test]
fn a_step_that_looped_and_went_out_of_range_is_undone_whole() {
    // Shrunk by the scale control to the Min Scale of a scene that loops by 8: the loop takes the drone 8 times as
    // far out, where the measure isn't a number (orbit turns it about that), and the step is undone: the drone where it was and the size it
    // was, its clip planes as they were. The pose was taken back to the loop's far side, 8 times the size its clip
    // planes were for.
    let s = Settings { auto_scale: true, min_scale: 1.0, max_scale: 8.0, loop_factor: Some(8.0), ..settings() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), Pose { scale: 1.001, ..pose() }, DroneState::default());
    // (orbit on: it turns the drone about what's measured after the loop)
    let c =
        Controls { commands: Commands { yaw_rate: 1.0, ..Commands::default() }, scale: 0.5, orbit: 1.0, ..controls() };
    let mut steps = 0;
    loop {
        let (was, clip) = (p, f.clip_start);
        f.frame(&mut p, &mut d, &c, &s, STEP, &mut NearOnly);
        steps += 1;
        assert!(steps < 100, "never looped: {p:?}");
        if p.scale >= was.scale {
            assert_eq!((p.position, p.scale, f.clip_start), (was.position, was.scale, clip), "after {steps} steps");
            assert_eq!(f.shown(&p).position, was.position, "shown there too");
            break;
        }
    }
}

#[test]
fn scale_limits_the_wrong_way_round_hold_nothing_up() {
    // A Max Scale under the Min Scale (the panel sets each alone): auto scale and the scale control go on, where the
    // most auto scale may owe was clamped between crossed bounds, a panic out through the host's call
    let s = Settings { auto_scale: true, min_scale: 1e4, max_scale: 1e3, ..settings() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(5.0, 1));
    f.frame(&mut p, &mut d, &Controls { scale: 2.0, ..controls() }, &s, STEP, &mut sel(5.0, 1));
    assert!(p.scale.is_finite() && p.scale > 0.0, "{}", p.scale);
}

#[test]
fn the_hosts_rescale_leaves_the_speed_as_it_was() {
    // 10 m/s along x, the host's world made 1024 times bigger in the middle of a readout's window (a Mandelbrot
    // floor's loop): the speed reads 10 m/s still. The stretch after it was counted in the old unit, 1024 times over.
    let (mut f, mut p) = (Features::new(0.1, 1e4), pose());
    let mut d = DroneState { velocity: [10.0, 0.0, 0.0], ..DroneState::default() };
    let s = vacuum();
    for step in 0..2 * READ_STEPS {
        if step == READ_STEPS + READ_STEPS / 2 {
            f.rescale(1024.0, [0.0; 3]);
            (p.position, p.scale) = (p.position.map(|x| x * 1024.0), p.scale * 1024.0);
        }
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut nothing());
    }
    let r = f.readings.expect("read after READ_STEPS steps");
    assert!((r.speed.unwrap() - 1.0).abs() < 1e-6, "log10 of 10 m/s: {r:?}");
}

/// A ball of radius 100 about the origin as a host measures a surface: always measured to, the point below the drone
struct Ball;

impl Surroundings for Ball {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        let far = distance(p, [0.0; 3]);
        Some(Target {
            origin: [0.0; 3],
            nearest: Some(p.map(|x| x * 100.0 / far)),
            surface_only: true,
            rotation: NO_TURN,
            selection: 1,
        })
    }
}

#[test]
fn a_zoom_over_a_surface_leaves_auto_scale_nothing_to_catch_up() {
    // 10 over a ball of radius 100, zoomed in about its center to 0.95 of the way: 4.5 over it, the drone 0.95 its
    // size. The zoom let go, auto scale holds it there: its reference went by the height's change, as the add-on's
    // (by the zoom's, 9.5, the drone was halved in the first step after)
    let s = Settings { auto_scale: true, ..settings() };
    let (mut f, mut p, mut d) =
        (Features::new(0.1, 1e4), Pose { position: [110.0, 0.0, 0.0], ..pose() }, DroneState::default());
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Ball);
    while p.position[0] > 104.5 {
        f.frame(&mut p, &mut d, &Controls { zoom: 0.5, ..controls() }, &s, STEP, &mut Ball);
    }
    let zoomed = p.scale;
    assert!(near(zoomed, p.position[0] / 110.0), "{p:?}");
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Ball);
    assert!(near(p.scale, zoomed), "after the zoom {}, a step on {}", zoomed, p.scale);
}

/// The drone's height over Ball in its own lengths, after zoom held for a second and let go for a step: `flown`
/// moves it before each step held, given its height
fn lengths_after_zoom(from: f64, zoom: f64, flown: impl Fn(f64) -> f64) -> f64 {
    let s = Settings { auto_scale: true, ..settings() };
    let (mut f, mut p, mut d) = (
        Features::new(0.1, 1e4),
        Pose { position: [100.0 + from, 0.0, 0.0], scale: from / 10.0, ..pose() },
        DroneState::default(),
    );
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Ball);
    for _ in 0..100 {
        p.position[0] = 100.0 + flown(p.position[0] - 100.0);
        f.frame(&mut p, &mut d, &Controls { zoom, ..controls() }, &s, STEP, &mut Ball);
    }
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Ball);
    (p.position[0] - 100.0) / p.scale
}

#[test]
fn a_zoom_held_while_flying_leaves_the_drone_the_size_the_zoom_alone_does() {
    // Zoomed from 10 over the ball, a second at 0.95 and at 1.05: alone, and flown down to a tenth over it and held
    // there, or flown up. Let go, the drone is as many of its lengths from the surface as without the flight (by the
    // height's share of change each step, thousands of times off)
    for zoom in [0.95, 1.05] {
        let alone = lengths_after_zoom(10.0, zoom, |h| h);
        for (what, flown) in
            [("down", (|h| (0.8 * h).max(0.1)) as fn(f64) -> f64), ("up", |h| 1.02 * h), ("a little", |h| 0.9999 * h)]
        {
            let after = lengths_after_zoom(10.0, zoom, flown);
            assert!((after / alone - 1.0).abs() < 1e-6, "zoom {zoom}, flown {what}: {after} lengths, alone {alone}");
        }
    }
}

#[test]
fn a_zoom_without_flight_near_or_far_leaves_auto_scale_nothing_to_catch_up() {
    // Zoomed in without flying from 10 lengths over the ball to under a length and to under a tenth, and out from 1 to
    // over 5: let go, the drone keeps its size (held to a quarter of its 10 lengths, it shrank to 0.36 and 0.04 of it in
    // that step: the review of 22 December 2026)
    for (from, zoom, to) in [(10.0, 0.99, 0.9), (10.0, 0.99, 0.09), (1.0, 1.01, 5.0)] {
        let s = Settings { auto_scale: true, ..settings() };
        let start = Pose { position: [100.0 + from, 0.0, 0.0], ..pose() };
        let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), start, DroneState::default());
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Ball);
        while ((p.position[0] - 100.0) / p.scale > to) == (from > to) {
            f.frame(&mut p, &mut d, &Controls { zoom, ..controls() }, &s, STEP, &mut Ball);
        }
        let zoomed = p.scale;
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Ball);
        assert!((p.scale / zoomed - 1.0).abs() < 1e-6, "from {from} to {to} lengths: {} of its size", p.scale / zoomed);
    }
}

#[test]
fn a_zoom_into_a_surface_leaves_the_drone_a_size_to_fly_by() {
    // From 1 over the ball, a second's zoom at a half would go far into it: the drone kept out of it by its flight, it's
    // left a quarter of its lengths from the surface, no less
    let after = lengths_after_zoom(1.0, 0.5, |h| h.max(1.0));
    assert!(near(after, 2.5), "{after}");
}

#[test]
fn a_measure_switched_in_flight_is_no_flight() {
    // An object's origin 1000 away, its surface 1 away. Auto scale's Mesh switched on: the drone keeps its size (held
    // against the origin's reference it shrank a thousand times in a step)
    let both = |_: [f64; 3]| {
        Some(Target {
            origin: [-990.0, 0.0, 0.0],
            nearest: Some([10.0, 1.0, 0.0]),
            surface_only: false,
            rotation: NO_TURN,
            selection: 1,
        })
    };
    let mut s = Settings { auto_scale: true, ..settings() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    for _ in 0..3 {
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { both });
    }
    s.auto_scale_mesh = true;
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { both });
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { both });
    assert!(near(p.scale, 1.0), "Mesh switched on: {}", p.scale);
}

#[test]
fn a_measure_switched_in_flight_takes_max_distance_from_the_start_with_it() {
    // The object's origin 5 up and to the side; auto scale's Split Axes on Y alone at the start: 5 away. Off, it's about
    // 100: flown in to a tenth of that the drone is a tenth its size (held at the start's 5, it kept its size), and out
    // again past where it was, no bigger than it started
    let object = [100.0, 5.0, 0.0];
    let at = |_: [f64; 3]| {
        Some(Target { origin: object, nearest: None, surface_only: false, rotation: NO_TURN, selection: 1 })
    };
    let y = SplitAxes { axes: [false, true, false], rotation: NO_TURN };
    let mut s = Settings { auto_scale: true, auto_scale_max_at_start: true, auto_scale_axes: Some(y), ..settings() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), Pose { position: [0.0; 3], ..pose() }, DroneState::default());
    let from = |share: f64| object.map(|x| x * (1.0 - share));
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { at });
    s.auto_scale_axes = None;
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { at });
    assert!(near(p.scale, 1.0), "Split Axes switched off: {}", p.scale);
    for (share, scale) in [(0.1, 0.1), (3.0, 1.0)] {
        p.position = from(share);
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { at });
        assert!(near(p.scale, scale), "at {share} of the way out: {}", p.scale);
    }
    // Flown in to a tenth and switched there: it grows back to its starting size, not held at the size it was then
    p.position = from(0.1);
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { at });
    s.auto_scale_axes = Some(y);
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { at });
    for (share, scale) in [(0.5, 0.5), (3.0, 1.0)] {
        p.position = from(share);
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { at });
        assert!(near(p.scale, scale), "back along Y, at {share} of the way out: {}", p.scale);
    }
}

#[test]
fn tidal_locks_measure_switched_in_flight_turns_nothing() {
    // The same object, the way to its surface a quarter turn from the way to its origin: tidal lock's Mesh switched
    // on, the drone isn't turned by the angle between the two
    let both = |_: [f64; 3]| {
        Some(Target {
            origin: [-990.0, 0.0, 0.0],
            nearest: Some([10.0, 1.0, 0.0]),
            surface_only: false,
            rotation: NO_TURN,
            selection: 1,
        })
    };
    let mut s = Settings { tidal_lock: true, ..settings() };
    let (mut f, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
    for _ in 0..3 {
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { both });
    }
    let turned_by = |p: &Pose| distance(turned(p.frame, [1.0, 0.0, 0.0]), [1.0, 0.0, 0.0]);
    s.tidal_lock_mesh = true;
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { both });
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut { both });
    assert!(turned_by(&p) < 1e-12, "tidal lock's Mesh switched on: the frame {:?}", p.frame);
}

#[test]
fn a_flight_taken_over_deep_down_climbs_out_as_it_would_have() {
    // The drone set along X: in to a thousandth of its first distance, the host's world relabeled on the way (a loop:
    // units 8 times bigger), then out past where it began. At the deepest, other features take the flight over in units
    // 3 times bigger, as a map loaded again does: from there on the drone is as big in the world as the one flown
    // straight through, by Max Distance From the Start, by a Max Distance, and by the scale's limits (held at a tenth, it
    // grows only once it's back out where it got there); and so is the scale read out
    let from_start = Settings { auto_scale: true, auto_scale_max_at_start: true, ..settings() };
    let by_number = Settings { auto_scale: true, auto_scale_max_distance: 5.0, ..settings() };
    let limited = Settings { min_scale: 0.1, max_scale: 100.0, ..from_start };
    let along_x = SplitAxes { axes: [true, false, false], rotation: NO_TURN };
    let split = Settings { auto_scale_axes: Some(along_x), ..from_start };
    let all = [("from the start", from_start), ("by a number", by_number), ("limited", limited), ("split", split)];
    for (name, s) in all {
        // (off to the side of what Split Axes measures along)
        let y = if name == "split" { 50.0 } else { 0.0 };
        let (mut through, mut p, mut d) = (Features::new(0.1, 1e4), pose(), DroneState::default());
        let step = |f: &mut Features, p: &mut Pose, d: &mut DroneState, x: f64| {
            p.position = [x, y, 0.0];
            f.frame(p, d, &controls(), &s, STEP, &mut sel(0.0, 1));
        };
        for x in [10.0, 1.0, 0.1] {
            step(&mut through, &mut p, &mut d, x);
        }
        let looped = if name == "limited" { 1.0 } else { 8.0 };
        through.rescale(looped, [0.0; 3]);
        p.scale *= looped;
        step(&mut through, &mut p, &mut d, 0.01 * looped);
        let mut after = Features::new(0.1, 1e4);
        after.resume(&through, 3.0);
        let mut q = Pose { position: p.position.map(|x| 3.0 * x), scale: 3.0 * p.scale, ..p };
        let mut e = d;
        let mut wide = s;
        // (the host's limits in its own units)
        (wide.min_scale, wide.max_scale) = (3.0 * s.min_scale, 3.0 * s.max_scale);
        let mut grown = 0;
        for x in [0.01, 0.03, 0.3, 2.0, 7.0, 10.0, 200.0, 4.0] {
            let was = p.scale;
            for _ in 0..12 {
                step(&mut through, &mut p, &mut d, x * looped);
                q.position = [3.0 * x * looped, 3.0 * y, 0.0];
                after.frame(&mut q, &mut e, &controls(), &wide, STEP, &mut sel(0.0, 1));
            }
            assert!(near(q.scale / 3.0, p.scale), "{name}, {x} away: {} for {}", q.scale / 3.0, p.scale);
            grown += (p.scale > was) as u32;
        }
        assert!(grown >= 3, "{name}: grown {grown} times");
        let (a, b) = (through.readings.unwrap().scale, after.readings.unwrap().scale);
        assert!(near(a, b), "{name}: the scale read out {b}, not {a}");
    }
}

#[test]
fn a_flight_taken_over_never_stands_still() {
    // Flown at a steady speed in frames of a third of a step, then taken over by other features from the pose shown, as
    // a map loaded again does: the drone shown moves as far in each frame after as before (but for the air's drag)
    let s = settings();
    let (dt, speed) = (STEP / 3.0, 2.0);
    let mut d = DroneState { velocity: [speed, 0.0, 0.0], ..DroneState::default() };
    let (mut before, mut p) = (Features::new(0.1, 1e4), pose());
    let mut fly = |f: &mut Features, p: &mut Pose| {
        let from = f.shown(p).position[0];
        f.frame(p, &mut d, &controls(), &s, dt, &mut nothing());
        (f.shown(p).position[0] - from) / dt
    };
    for k in 0..20 {
        let moved = fly(&mut before, &mut p);
        assert!(k < 6 || (moved - speed).abs() < 0.05 * speed, "frame {k}: {moved}");
    }
    let mut p = before.shown(&p);
    let mut after = Features::new(0.1, 1e4);
    after.hold();
    after.frame(&mut p, &mut DroneState::default(), &controls(), &s, STEP, &mut nothing());
    after.owe_step();
    for k in 0..20 {
        let moved = fly(&mut after, &mut p);
        assert!((moved - speed).abs() < 0.05 * speed, "frame {k} after: {moved}");
    }
}

/// A wall from x = 0 to x = 1 with a slit through it, open where -half < y < half, selected: a map whose camera is made to
/// fit where the drone is (Surroundings::close(): CLOSE of its own meters)
struct Slit {
    half: f64,
}

const CLOSE: f64 = 0.23;

impl Slit {
    /// The nearest point of the wall's two parts
    fn nearest(&self, p: [f64; 3]) -> [f64; 3] {
        let x = p[0].clamp(0.0, 1.0);
        let (over, under) = ([x, p[1].max(self.half), p[2]], [x, p[1].min(-self.half), p[2]]);
        if distance(p, over) < distance(p, under) { over } else { under }
    }
}

impl Surroundings for Slit {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        let nearest = Some(self.nearest(p));
        Some(Target { origin: [0.5, 0.0, 0.0], nearest, surface_only: true, rotation: NO_TURN, selection: 1 })
    }

    fn crossing(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
        // Where the way goes into either part: past its last near side, before its first far one
        let into = |low: f64, high: f64| {
            let (mut first, mut last) = (0.0_f64, 1.0_f64);
            for (k, low, high) in [(0, 0.0, 1.0), (1, low, high)] {
                let way = b[k] - a[k];
                if way == 0.0 && (a[k] <= low || a[k] >= high) {
                    return None;
                }
                if way != 0.0 {
                    let (s, e) = ((low - a[k]) / way, (high - a[k]) / way);
                    (first, last) = (first.max(s.min(e)), last.min(s.max(e)));
                }
            }
            (first < last).then_some(first)
        };
        let met = into(self.half, 1e9).into_iter().chain(into(-1e9, -self.half)).reduce(f64::min)?;
        let long = distance(a, b);
        Some((met * long, (1.0 - met) * long))
    }

    fn close(&self) -> Option<f64> {
        Some(CLOSE)
    }
}

/// A drone in or before the slit, and what it flies by: a surface map's settings, with auto scale or not
fn by_the_slit(at: [f64; 3], scale: f64, velocity: [f64; 3], auto_scale: bool) -> (Settings, Pose, DroneState) {
    let s = Settings { auto_scale, auto_scale_mesh: true, bounded: true, default_clip_start: 0.1, ..vacuum() };
    (s, Pose { position: at, scale, ..pose() }, DroneState { velocity, ..DroneState::default() })
}

#[test]
fn a_drone_grown_between_two_walls_stays_where_it_is() {
    // In a slit 0.02 wide, nearer one side: grown by hand from a thousandth of it to 50,000 times it, and shrunk again,
    // it doesn't move, and its size is what the control made it (it was kept a share of its size off each wall: they
    // threw it from one to the other, auto scale growing it for how far, and it was gone in a second)
    let mut world = Slit { half: 0.01 };
    for auto_scale in [true, false] {
        let at = [0.5, 0.004, 0.0];
        let (s, mut p, mut d) = by_the_slit(at, 1e-5, [0.0; 3], auto_scale);
        let mut f = Features::new(1e-6, 1e4);
        for (scale, wanted) in [(1e2, 1e3), (1.0, 1e3), (1e-2, 1e-5)] {
            for _ in 0..400 {
                f.frame(&mut p, &mut d, &Controls { scale, ..controls() }, &s, STEP, &mut world);
            }
            assert!(p.position == at && (p.scale / wanted - 1.0).abs() < 1e-6, "{auto_scale} {scale}: {p:?}");
        }
    }
}

#[test]
fn a_drone_far_too_big_for_a_gap_flies_through_it() {
    // A slit whose sides are 50 times nearer its middle than the drone was kept off them, flown at from 1 away by one 0.5,
    // 5 and 20 units a meter, at 2 of its meters a second, to the side of the middle and a little aslant: out on the other
    // side, as fast and as big as with no wall there
    for auto_scale in [true, false] {
        for scale in [0.5, 5.0, 20.0] {
            let half = 0.02 * CLOSE * scale;
            let (from, to) = ([-1.0, 0.1 * half, 0.0], [2.0, 0.1 * half, 0.0]);
            let (s, mut p, mut d) = by_the_slit(from, scale, to, auto_scale && scale > 4.0);
            let mut f = Features::new(0.1 * scale, 1e4);
            while p.position[0] < 1.0 {
                f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Slit { half });
                assert!(d.velocity == to && near(p.scale, scale), "{auto_scale} {scale}: {p:?} {d:?}");
            }
            let line = from[1] + (p.position[0] - from[0]) * to[1] / to[0];
            assert!((p.position[1] - line).abs() < 1e-12, "{auto_scale} {scale}: {p:?}, not {line}");
        }
    }
}

#[test]
fn a_drone_too_big_for_its_place_stops_at_what_it_flies_into() {
    // Head on at the wall beside the slit, from 1 away at 10 and 1000 m/s, 10 units a meter (too big from 2.3), with auto
    // scale off, or on and the drone as small as it may be: stopped short of it, still, its size as it was, and so it is
    // up to 45 degrees aslant; more aslant, it goes on along the wall at the speed it has that way less what it lost into
    // it, on over the slit too, and flown away again it's free
    let off = 0.05 * CLOSE * 10.0;
    for auto_scale in [true, false] {
        for speed in [10.0, 1000.0] {
            for aslant in [0.0, -0.5, -3.0] {
                let (mut s, mut p, mut d) =
                    by_the_slit([-1.0, 5.0, 0.0], 10.0, [speed, aslant * speed, 0.0], auto_scale);
                s.min_scale = if auto_scale { 10.0 } else { 0.0 };
                let mut f = Features::new(1.0, 1e4);
                let mut slit = Slit { half: 0.01 };
                let mut far = 0.0;
                for step in 1..=100 {
                    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut slit);
                    // (what's along the way to the wall isn't rubbed: 0.885 of the 1 from the wall)
                    let whole = aslant * speed * 10.0 * STEP * step as f64;
                    let there = aslant * (1.0 - off).min(speed * 10.0 * STEP * step as f64);
                    far = there + (whole - there) * (1.0 + 1.0 / aslant.min(-1.0));
                    assert!(p.position[0] < -0.8 * off && near(p.scale, 10.0), "{auto_scale} {speed} {aslant}: {p:?}");
                }
                let what = format!("{auto_scale} {speed} {aslant}: {p:?} {d:?}");
                assert!(p.position[0] >= -1.01 * off && d.velocity[0].abs() < 1e-9 * speed, "{what}");
                assert!((p.position[1] - 5.0 - far).abs() < 1e-6 * (1.0 + far.abs()), "{what}, not {far} on");
                assert!(near(d.velocity[1], (aslant + 1.0).min(0.0) * speed), "{what}");
                d.velocity = [-10.0, 0.0, 0.0];
                f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut slit);
                assert!(near(d.velocity[0], -10.0) && p.position[0] < -1.0, "away again: {p:?} {d:?}");
            }
        }
    }
}

#[test]
fn a_drone_goes_into_no_place_a_hundred_times_too_narrow() {
    // Along a slit it takes ten steps through, with auto scale off: into one 50 times narrower than it's too big from and
    // out again, and not into one 200 times narrower
    for (half, through) in [(0.02 * CLOSE, true), (0.005 * CLOSE, false)] {
        let (s, mut p, mut d) = by_the_slit([-0.05, 0.0, 0.0], 1.0, [10.0, 0.0, 0.0], false);
        let mut f = Features::new(0.1, 1e4);
        for _ in 0..20 {
            f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Slit { half });
        }
        let off = distance(p.position, Slit { half }.nearest(p.position)) / CLOSE;
        assert!(
            if through { p.position[0] > 1.0 } else { p.position[0] < 0.0 && (0.01..0.0112).contains(&off) },
            "{p:?}"
        );
    }
}

/// A solid up to x = -1, nothing to measure to inside it, and full of cracks from there up to x = 0: wherever the drone is
/// among them a wall is a millionth off
struct Cracked;

impl Surroundings for Cracked {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        let nearest = Some(if p[0] < 0.0 { [p[0], p[1] + 1e-6, p[2]] } else { [0.0, p[1], p[2]] });
        let target = Target { origin: [0.0; 3], nearest, surface_only: true, rotation: NO_TURN, selection: 1 };
        (p[0] >= -1.0).then_some(target)
    }

    fn crossing(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
        let long = distance(a, b);
        let met = match a[0] {
            x if x < -1.0 => 0.0,
            x if x < 0.0 => 1e-6,
            x => x / (x - b[0]).max(0.0) * long,
        };
        (met < long).then_some((met, long - met))
    }

    fn close(&self) -> Option<f64> {
        Some(CLOSE)
    }
}

#[test]
fn a_drone_inside_a_solid_flies_free_till_it_is_out() {
    // One that let go of a solid and flew into it, selected again there or in one of the cracks on it: out of them as with
    // nothing there (each step met the surface where it began, or a crack's), and kept out of it as ever once it's out
    for (auto_scale, from) in [(true, -3.0), (false, -3.0), (true, -0.5), (false, -0.5)] {
        let (s, mut p, mut d) = by_the_slit([from, 0.0, 0.0], 1.0, [10.0, 0.0, 0.0], auto_scale);
        let mut f = Features::new(0.1, 1e4);
        for _ in 0..40 {
            f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Cracked);
        }
        assert!(p.position[0] > 0.5 && near(d.velocity[0], 10.0), "{auto_scale} {from}: not out: {p:?} {d:?}");
        d.velocity = [-10.0, 0.0, 0.0];
        for _ in 0..100 {
            f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Cracked);
        }
        let stopped = d.velocity[0].abs() < 1e-6;
        assert!(p.position[0] > 0.0 && stopped != auto_scale, "{auto_scale} {from}: in it again: {p:?} {d:?}");
    }
}

/// A solid out to 1 from the middle each way, nothing to measure to inside it, but for a room HALF of a unit each way
struct Closed;

const HALF: f64 = 0.2 * CLOSE;

impl Surroundings for Closed {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        let far = p.iter().fold(0.0, |far: f64, x| far.max(x.abs()));
        let side = if far < HALF { HALF } else { 1.0 };
        let nearest = Some(p.map(|x| if x.abs() == far { side * x.signum() } else { x }));
        let target = Target { origin: [0.0; 3], nearest, surface_only: true, rotation: NO_TURN, selection: 1 };
        (far < HALF || far >= 1.0).then_some(target)
    }

    fn crossing(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
        // Out of the room, or into the solid from out of it (from right before a side of it, as it's flown at here)
        let long = distance(a, b);
        let side = if a.iter().all(|x| x.abs() < HALF) { HALF } else { 1.0 };
        let met = |k: usize| {
            let (way, toward) = (b[k] - a[k], if side == HALF { (b[k] - a[k]).signum() } else { a[k].signum() });
            let met = (toward * side - a[k]) / way;
            (way != 0.0 && met >= 0.0 && (side == HALF || a[k].abs() >= 1.0)).then_some(met)
        };
        let met = (0..3).filter_map(met).reduce(f64::min)?;
        (met < 1.0).then_some((met * long, (1.0 - met) * long))
    }

    fn close(&self) -> Option<f64> {
        Some(CLOSE)
    }
}

#[test]
fn a_drone_shut_in_a_room_too_small_for_it_gets_out() {
    // Selected in a room of a solid that's 0.4 as wide as it's too big within, by one of its walls, with auto scale off:
    // pushed at that wall for five seconds it stays in, stopped, and pushed this way and that it's out of the solid within
    // two, and is stopped by it from out there again. (It was held in there for good, or, in ever narrower places between
    // a fractal's walls, where each push moved it by a millionth of its size. 27 December 2026)
    let (s, mut p, mut d) = by_the_slit([0.9 * HALF, 0.0, 0.0], 1.0, [0.0; 3], false);
    let mut f = Features::new(0.1, 1e4);
    let mut push = |ways: &[[f64; 3]], steps: usize| {
        for way in ways {
            for _ in 0..steps {
                d.velocity = *way;
                f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut Closed);
            }
        }
        p.position
    };
    let at = push(&[[10.0, 0.0, 0.0], [10.0, 1.0, 0.0]], 250);
    assert!(at.iter().all(|x| x.abs() < HALF), "through the wall it was pushed at: {at:?}");
    let at = push(&[[-10.0, 0.0, 0.0], [10.0, 2.0, 0.0]].repeat(5), 20);
    assert!(at.iter().any(|x| x.abs() >= 1.0), "held in the room: {at:?}");
    let at = push(&[at.map(|x| -10.0 * x)], 500);
    assert!(at.iter().any(|x| x.abs() >= 1.0), "into the solid again: {at:?}");
}

#[test]
fn a_drone_out_of_a_tight_place_is_in_step_from_where_it_fits() {
    // At a wall, 100 times too big for where it is: flown away, it keeps its size till it's as far as it's big (CLOSE of
    // its meters), and grows with its distance from there; back again, it shrinks with it, on past the size it had there
    let mut wall = Slit { half: 1e-9 };
    let (s, mut p, mut d) = by_the_slit([-0.0023, 5.0, 0.0], 1.0, [-1.0, 0.0, 0.0], true);
    let mut f = Features::new(0.1, 1e4);
    for speed in [-1.0, 1.0] {
        for _ in 0..200 {
            d.velocity = [speed, 0.0, 0.0];
            f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut wall);
            let wanted = (-p.position[0] / CLOSE).max(if speed < 0.0 { 1.0 } else { 0.0 });
            assert!((p.scale / wanted - 1.0).abs() < 0.05, "{p:?}: not {wanted}");
        }
        assert!(speed > 0.0 || p.scale > 10.0, "not flown out: {p:?}");
    }
    assert!(p.scale < 0.5, "held off the wall: {p:?}");
}

#[test]
fn a_dive_goes_on_however_big_the_drone_is_made_in_it() {
    // At a wall, straight and up to 60 degrees aslant, from where the drone's nearly too big for how far off it is: grown
    // sixfold a second all the way, it nears the wall by the same share each step from where it's too big on, as fast as
    // one just that big, its size in step with the way left, its speed its own. (It was stopped a twentieth of that far
    // off the wall, or wherever it was grown to, still, till it was shrunk again: the user's flight in the Menger sponge,
    // 26 December 2026.) Shrunk by hand it slows down at once, and flown away it's free
    for (aslant, speed) in [(0.0, 5.0), (1.0, 5.0), (1.732, 5.0), (0.0, 38.8), (1.732, 38.8), (0.0, 1000.0)] {
        let mut wall = Slit { half: 1e-9 };
        let long = f64::hypot(1.0, aslant);
        let velocity = [speed / long, aslant * speed / long, 0.0];
        let (s, mut p, mut d) = by_the_slit([-1.0, 0.1, 0.0], 0.9 / CLOSE, [0.0; 3], true);
        let mut f = Features::new(0.1, 1e4);
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut wall);
        d.velocity = velocity;
        let grown = Controls { scale: 6.0, ..controls() };
        // (as fast as one that just fits, or as near as a step may come)
        let pace = (speed * STEP / CLOSE).min(0.5);
        let mut reached = 0;
        for step in 0..30 {
            let (way, scale) = (-p.position[0] * long, p.scale);
            f.frame(&mut p, &mut d, &grown, &s, STEP, &mut wall);
            let left = -p.position[0] * long / way;
            let what = format!("{aslant} {speed}, step {step}: {left} of the way left, {p:?}");
            assert!(left > 0.0 && d.velocity == velocity, "{what}");
            reached += usize::from(CLOSE * scale > way);
            if reached > 2 {
                assert!((1.0 - left - pace).abs() < 1e-3, "{what}, not {}", 1.0 - pace);
                assert!((p.scale * CLOSE / (way * left) / 6f64.powf(STEP) - 1.0).abs() < 1e-3, "{what}: its size");
            }
        }
        assert!(reached > 10, "{aslant} {speed}: never too big");
        let shrunk = Controls { scale: 1e-30, ..controls() };
        for _ in 0..10 {
            f.frame(&mut p, &mut d, &shrunk, &s, STEP, &mut wall);
        }
        let way = -p.position[0];
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut wall);
        assert!(-p.position[0] / way > 1.0 - 0.1 * pace, "{aslant} {speed}: no slower for being shrunk: {p:?}");
        d.velocity = velocity.map(|x| -x);
        for _ in 0..100 {
            f.frame(&mut p, &mut d, &grown, &s, STEP, &mut wall);
        }
        assert!(-p.position[0] > 1.001 * way && d.velocity[0] < 0.0, "{aslant} {speed}: held: {p:?}");
    }
}

/// A solid step: a floor under y = 0 from x = 0 on, and a wall from x = 1 on. Nothing to measure to in it, or nearer to it
/// than finest, as a solid fractal tells it (a ten thousandth of the drone's meter as it was a frame ago)
struct Ledge {
    finest: f64,
}

impl Ledge {
    fn nearest(&self, p: [f64; 3]) -> Option<[f64; 3]> {
        let floor = if p[1] < 0.0 { [0.0, p[1], p[2]] } else { [p[0].max(0.0), 0.0, p[2]] };
        let wall = [1.0, p[1], p[2]];
        let nearest = if distance(p, floor) < distance(p, wall) { floor } else { wall };
        let out = p[0] < 1.0 && (p[0] < 0.0 || p[1] > 0.0);
        (out && distance(p, nearest) > self.finest).then_some(nearest)
    }
}

impl Surroundings for Ledge {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        let nearest = Some(self.nearest(p)?);
        Some(Target { origin: [0.0; 3], nearest, surface_only: true, rotation: NO_TURN, selection: 1 })
    }

    fn crossing(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
        let to = |k: usize, at: f64| (at - a[k]) / (b[k] - a[k]);
        let wall = Some(to(0, 1.0)).filter(|_| b[0] >= 1.0);
        let floor =
            Some(to(1, 0.0).max(if a[0] < 0.0 { to(0, 0.0) } else { 0.0 })).filter(|_| b[1] <= 0.0 && b[0] >= 0.0);
        let met = wall.into_iter().chain(floor).reduce(f64::min)?;
        let long = distance(a, b);
        Some((met * long, (1.0 - met) * long))
    }

    fn close(&self) -> Option<f64> {
        Some(CLOSE)
    }
}

#[test]
fn a_fast_drone_never_ends_up_in_the_wall_ahead() {
    // Over a floor that's nearer than the wall ahead, as big as just fits there or smaller, at up to 60 m/s, more than half
    // of its meters a step: each ends short of the wall, on and on (with nothing to measure to where it ended, in the
    // wall, it was as good as let go of, and flew on through the solid: the sponge at some frame rates, 26 December 2026)
    for speed in [30.0, 45.0, 60.0] {
        for size in [1.0, 0.7, 0.3] {
            for ahead in 0..50 {
                let over = 0.1;
                let (from, scale) = ([-0.02 * f64::from(ahead) + 0.9, over, 0.0], size * over / CLOSE);
                let (s, mut p, mut d) = by_the_slit(from, scale, [speed, 0.0, 0.0], true);
                let (mut f, mut ledge) = (Features::new(0.1, 1e4), Ledge { finest: 0.0 });
                for step in 0..100 {
                    ledge.finest = 1e-4 * p.scale;
                    let was = p;
                    let distance = f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut ledge).distance;
                    let what = format!("{speed} {size} {ahead}, step {step}: {was:?} to {p:?}");
                    // (the first step has nothing to go by yet)
                    if step == 0 && p.position[0] >= 1.0 {
                        break;
                    }
                    // (as near as a number near 1 tells)
                    if p.position[0] > 1.0 - 1e-9 && p.position[0] < 1.0 {
                        break;
                    }
                    assert!(distance.is_some() && p.position[0] < 1.0 && p.position[0] > was.position[0], "{what}");
                }
            }
        }
    }
}

#[test]
fn a_drone_flies_on_past_what_it_all_but_touches() {
    // Along a floor a millionth of the way to the wall ahead over it, by a drone that just fits before the floor begins: made
    // small enough for its place to be told from the floor, no smaller than a hundredth of what fits there needs, it flies
    // on (nearer than the host tells, it was as good as let go of, and flew into the wall)
    for over in [1e-3, 1e-6, 1e-9] {
        let (s, mut p, mut d) = by_the_slit([-1.0, over, 0.0], 1.0 / CLOSE, [40.0, 0.0, 0.0], true);
        let (mut f, mut ledge) = (Features::new(0.1, 1e4), Ledge { finest: 0.0 });
        let most = over / (0.01 * CLOSE);
        let mut on = 0;
        for step in 0..2000 {
            ledge.finest = 1e-4 * p.scale;
            let was = p;
            let distance = f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut ledge).distance;
            let what = format!("{over}, step {step}: {was:?} to {p:?}");
            assert!(distance.is_some() && d.velocity == [40.0, 0.0, 0.0] && p.position[1] == over, "{what}");
            assert!(p.position[0] < 1.0 && p.position[0] >= was.position[0], "{what}");
            if p.position[0] > 0.5 {
                break;
            }
            if p.position[0] > over {
                assert!(p.scale < 1.001 * most && p.scale > 0.1 * most.min(1.0), "{what}, not up to {most}");
                on += usize::from(p.position[0] - was.position[0] > 0.3 * was.scale);
            }
        }
        assert!(on > 1000 || p.position[0] > 0.5, "{over}: {on} steps on, {p:?}");
    }
}

/// All of x > 0 solid, which zoom scales about the nearest point of, as about a fractal's
struct Wall;

impl Surroundings for Wall {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        let nearest = [0.0, p[1], p[2]];
        let target =
            Target { origin: nearest, nearest: Some(nearest), surface_only: true, rotation: NO_TURN, selection: 1 };
        (p[0] < 0.0).then_some(target)
    }

    fn crossing(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
        let long = distance(a, b);
        let met = -a[0] / (b[0] - a[0]) * long;
        (b[0] >= 0.0).then_some((met, long - met))
    }

    fn close(&self) -> Option<f64> {
        Some(CLOSE)
    }
}

#[test]
fn a_dive_with_the_zoom_held_leaves_nothing_owed() {
    // At a wall, too big for its place, zoomed in or out on the way: let go of the zoom, it's as big as it was for how far
    // off the wall is, and goes on so (it had shrunk with the way it flew, and shrank by all of that again)
    for (zoom, aslant) in [(0.3, 0.0), (0.3, 38.8), (3.0, 0.0), (3.0, 38.8)] {
        let (s, mut p, mut d) = by_the_slit([-1.0, 0.0, 0.0], 3.0 / CLOSE, [38.8, aslant, 0.0], true);
        let mut f = Features::new(0.1, 1e4);
        for step in 0..60 {
            let held = Controls { zoom: if (10..30).contains(&step) { zoom } else { 1.0 }, ..controls() };
            assert!(f.frame(&mut p, &mut d, &held, &s, STEP, &mut Wall).distance.is_some(), "{zoom} {aslant}: {step}");
            // (at the most a step ahead of auto scale, half of the way, while the zoom is held)
            let fits = p.scale * CLOSE / -p.position[0];
            assert!(step < 5 || (0.9..2.1).contains(&fits), "{zoom} {aslant}, step {step}: {fits} of what fits, {p:?}");
        }
        assert!(-p.position[0] < 1e-3, "{zoom} {aslant}: {p:?}");
    }
}

/// A globe of radius 1000 about the origin, whose floor puts a drone under the ground back over it (sphere.rs's)
struct Globe {
    size: f64,
}

impl Globe {
    const RADIUS: f64 = 1000.0;
}

impl Surroundings for Globe {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        let nearest = Some(p.map(|x| x * Self::RADIUS / length(p)));
        Some(Target { origin: [0.0; 3], nearest, surface_only: true, rotation: NO_TURN, selection: 1 })
    }

    fn crossing(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
        // (between the heights of its ends, straight enough here)
        let (a, b) = (length(a) - Self::RADIUS, length(b) - Self::RADIUS);
        (a * b <= 0.0).then_some((a, b))
    }

    fn close(&self) -> Option<f64> {
        Some(CLOSE)
    }

    fn floor(&mut self, p: [f64; 3]) -> Option<([f64; 3], f64)> {
        let (far, keep) = (length(p), CLOSE * self.size);
        let under = 2.0 * (Self::RADIUS - far) + keep;
        (far <= Self::RADIUS).then(|| (p.map(|x| x * (Self::RADIUS - under) / far), under + keep))
    }
}

#[test]
fn zoomed_about_a_globes_center_the_drone_stays_over_the_ground() {
    // Near the ground, zoomed for a third of a second and let go: over the ground at the end of every step, and as big as it
    // was let go of from there on (it ended each of them far under the ground, and let go of there, it stayed, half as
    // deep and half as big each step)
    for (height, size) in [(1.0, 0.3), (1.0, 3.0), (0.01, 0.05), (0.01, 1e-3)] {
        let (s, mut p, mut d) = by_the_slit([Globe::RADIUS + height, 0.0, 0.0], size, [0.0; 3], true);
        let mut f = Features::new(0.1, 1e4);
        let mut left = 0.0;
        for step in 0..100 {
            let held = Controls { zoom: if (5..35).contains(&step) { 0.3 } else { 1.0 }, ..controls() };
            let mut globe = Globe { size: p.scale };
            f.frame(&mut p, &mut d, &held, &s, STEP, &mut globe);
            assert!(length(p.position) > Globe::RADIUS, "{height} {size}, step {step}: {p:?}");
            if step == 40 {
                left = p.scale;
            }
        }
        assert!((p.scale / left - 1.0).abs() < 1e-6 && left > 0.3 * size, "{height} {size}: {p:?}, was {left}");
    }
}

/// Balls (center, radius) and walls facing +X (where), as a host measures a surface; what's asked of it counted
#[derive(Clone, Default)]
struct Things {
    balls: Vec<([f64; 3], f64)>,
    walls: Vec<f64>,
    measured: u32,
    looked: u32,
}

impl Things {
    fn nearest(&self, p: [f64; 3]) -> Target {
        let of_ball = |&(c, r): &([f64; 3], f64)| [0, 1, 2].map(|k| c[k] + (p[k] - c[k]) * r / distance(p, c));
        let points = self.balls.iter().map(of_ball).chain(self.walls.iter().map(|&x| [x, p[1], p[2]]));
        let nearest = points.min_by(|&a, &b| distance(a, p).total_cmp(&distance(b, p)));
        Target { origin: [0.0; 3], nearest, surface_only: true, rotation: NO_TURN, selection: 1 }
    }

    fn inside(&self, p: [f64; 3]) -> bool {
        self.balls.iter().any(|&(c, r)| distance(p, c) <= r) || self.walls.iter().any(|&x| p[0] <= x)
    }
}

impl Surroundings for Things {
    fn measure(&mut self, p: [f64; 3]) -> Option<Target> {
        self.measured += 1;
        Some(self.nearest(p))
    }

    /// None in one, as a solid's host has it
    fn look(&mut self, p: [f64; 3]) -> Option<Target> {
        self.looked += 1;
        (!self.inside(p)).then(|| self.nearest(p))
    }

    fn crossing(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
        if distance(a, self.nearest(a).nearest?) > distance(a, b) {
            return None;
        }
        let met = (1..=1000).find(|&k| self.inside([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k as f64 / 1000.0)))?;
        let met = (met - 1) as f64 / 1000.0;
        Some((met * distance(a, b), (1.0 - met) * distance(a, b)))
    }
}

/// Auto scale to the surface with Ahead First (on), flown with no air
fn to_surface(on: bool) -> Settings {
    Settings { auto_scale: true, auto_scale_mesh: true, auto_scale_ahead_first: on, ..vacuum() }
}

/// A drone coasting from a place at a velocity (its own meters a second), 8 of its meters from what's nearest: its pose
/// at each step
fn coasted(world: &mut Things, s: &Settings, from: [f64; 3], velocity: [f64; 3], steps: usize) -> Vec<Pose> {
    let scale = distance(from, world.nearest(from).nearest.unwrap()) / 8.0;
    let (mut f, mut p) = (Features::new(0.5 * scale, 1e4 * scale), Pose { position: from, scale, ..pose() });
    let mut d = DroneState { velocity, ..DroneState::default() };
    (0..steps)
        .map(|_| {
            f.frame(&mut p, &mut d, &controls(), s, STEP, world);
            p
        })
        .collect()
}

/// How often the drone's size is halved, or doubled, before it goes the other way
fn swings(poses: &[Pose]) -> usize {
    let (mut turns, mut way, mut low, mut high) = (0, 0, poses[0].scale, poses[0].scale);
    for p in poses {
        (low, high) = (low.min(p.scale), high.max(p.scale));
        if way <= 0 && p.scale >= 2.0 * low {
            (turns, way, high) = (turns + 1, 1, p.scale);
        } else if way >= 0 && p.scale <= high / 2.0 {
            (turns, way, low) = (turns + 1, -1, p.scale);
        }
    }
    turns
}

#[test]
fn ahead_first_a_straight_dive_and_a_climb_straight_out_are_as_without_it() {
    for (velocity, steps) in [(-16.0, 400), (-160.0, 60), (16.0, 300)] {
        let mut wall = Things { walls: vec![0.0], ..Things::default() };
        let [as_ever, ahead] =
            [false, true].map(|on| coasted(&mut wall, &to_surface(on), [8.0, 0.0, 0.0], [velocity, 0.0, 0.0], steps));
        for (a, b) in as_ever.iter().zip(&ahead) {
            // (as many of its own meters from the wall: 8, or what the first step left of them)
            let off = (b.position[0] / b.scale) / (a.position[0] / a.scale);
            assert!((off - 1.0).abs() < 0.12, "at {velocity} m/s: {off} times as far off, {b:?}, without it {a:?}");
        }
        let (a, b) = (as_ever[steps - 1].scale.ln(), ahead[steps - 1].scale.ln());
        assert!((b / a - 1.0).abs() < 0.05, "at {velocity} m/s the size e^{b}, without it e^{a}");
    }
}

#[test]
fn ahead_first_what_the_drone_flies_past_hardly_changes_its_size() {
    // Along a row of balls 3 off its way, every 60, toward a wall far on
    let row = Things {
        balls: (0..20).map(|k| ([-60.0 * k as f64, 4.0, 0.0], 1.0)).collect(),
        walls: vec![-1e5],
        ..Things::default()
    };
    let flown = |on, smoothing| {
        let s = Settings { auto_scale_side_smoothing: smoothing, ..to_surface(on) };
        coasted(&mut row.clone(), &s, [30.0, 0.0, 0.0], [-16.0, 0.0, 0.0], 3000)
    };
    let (as_ever, ahead, slowest) = (flown(false, 12.0), flown(true, 12.0), flown(true, 60.0));
    assert!(swings(&as_ever) >= 10, "{}", swings(&as_ever));
    let small = |poses: &[Pose]| poses.iter().map(|p| p.scale).fold(f64::INFINITY, f64::min);
    let big = |poses: &[Pose]| poses.iter().map(|p| p.scale).fold(0.0, f64::max);
    assert!(swings(&ahead) <= 2 && swings(&slowest) <= 1, "{} and {}", swings(&ahead), swings(&slowest));
    assert!(big(&ahead) / small(&ahead) < big(&as_ever) / small(&as_ever) / 2.0);
    let later = |poses: &[Pose]| big(&poses[1500..]) / small(&poses[1500..]);
    assert!(later(&slowest) < 1.0 + 0.5 * (later(&ahead) - 1.0), "{} and {}", later(&slowest), later(&ahead));
    // And it isn't nearer anything than two clip starts
    for p in &ahead {
        let off = distance(p.position, row.nearest(p.position).nearest.unwrap()) / p.scale;
        assert!(off > 0.99, "{off} m: {p:?}");
    }
}

#[test]
fn ahead_first_turned_at_a_wall_it_passed_the_drone_is_small_enough_before_it_gets_there() {
    // Grown between two rows, then turned straight at something near: slow and fast, it never gets through it, and comes
    // as near as without
    for speed in [5.0, 50.0, 500.0] {
        let mut world = Things { walls: vec![0.0], ..Things::default() };
        let s = to_surface(true);
        let (mut f, mut p) = (Features::new(0.5, 1e4), Pose { position: [8.0, 0.0, 0.0], ..pose() });
        let mut d = DroneState { velocity: [0.0, speed, 0.0], ..DroneState::default() };
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut world);
        // (beside a thing that's come up as near as it lets it)
        world.walls = vec![p.position[0] - 1.1 * p.scale];
        f.resume(&f.clone(), 1.0);
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut world);
        d.velocity = [-speed, 0.0, 0.0];
        let wall = world.walls[0];
        for step in 0..600 {
            f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut world);
            assert!(p.position[0] > wall && p.scale > 0.0, "at {speed} m/s, step {step}: {p:?}");
        }
        let off = (p.position[0] - wall) / p.scale;
        assert!(speed < 50.0 || (0.9..1.3).contains(&off), "at {speed} m/s: {off} m");
    }
}

#[test]
fn ahead_first_switched_off_the_drones_soon_as_big_as_without_it() {
    // Past a ball it's bigger than auto scale would have it; switched off there, it's in step within a few heights, with no
    // jump, and for good: 8 of its meters from what's nearest
    let mut world = Things { balls: vec![([0.0, 4.0, 0.0], 1.0)], walls: vec![-1e5], ..Things::default() };
    let (on, off) = (to_surface(true), to_surface(false));
    let (mut f, mut p) = (Features::new(0.5, 1e4), Pose { position: [40.0, 0.0, 0.0], scale: 4.9, ..pose() });
    let mut d = DroneState { velocity: [-16.0, 0.0, 0.0], ..DroneState::default() };
    let meters = |p: &Pose, world: &Things| distance(p.position, world.nearest(p.position).nearest.unwrap()) / p.scale;
    f.frame(&mut p, &mut d, &controls(), &off, STEP, &mut world);
    let kept = meters(&p, &world);
    while p.position[0] > 0.0 {
        f.frame(&mut p, &mut d, &controls(), &on, STEP, &mut world);
    }
    assert!(meters(&p, &world) < kept / 2.0, "{}", meters(&p, &world));
    let mut before = p.scale;
    for step in 0..400 {
        f.frame(&mut p, &mut d, &controls(), &off, STEP, &mut world);
        assert!((p.scale / before).ln().abs() < 0.15, "step {step}: {} times", p.scale / before);
        before = p.scale;
    }
    assert!(near(meters(&p, &world), kept), "{} m, {kept} before", meters(&p, &world));
}

#[test]
fn ahead_first_what_moves_by_itself_changes_the_drones_size_at_once() {
    // As without it: still, or flying past
    let s = Settings { auto_scale: true, auto_scale_ahead_first: true, ..vacuum() };
    assert_eq!(sizes_at(&mut Features::new(0.1, 1e4), &s, &[10.0, 5.0, 40.0]), [1.0, 0.5, 4.0]);
    let mut p = Pose { position: [0.0; 3], ..pose() };
    let mut d = DroneState { velocity: [0.0, 1.0, 0.0], ..DroneState::default() };
    let mut f = Features::new(0.1, 1e4);
    for x in [10.0, 5.0, 40.0] {
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(x, 1));
        assert!((p.scale / (x / 10.0) - 1.0).abs() < 0.01, "{x} off: {p:?}");
    }
}

#[test]
fn ahead_first_what_it_is_ahead_of_auto_scale_already_isnt_added_to_a_things_move() {
    // Past a ball, bigger than auto scale would have it, which then goes: no bigger than the far wall has it, nor than it
    // started at with Max Distance From the Start
    let mut world = Things { balls: vec![([0.0, 4.0, 0.0], 1.0)], walls: vec![-100.0], ..Things::default() };
    let s = Settings { auto_scale_max_at_start: true, ..to_surface(true) };
    let (mut f, mut p) = (Features::new(0.5, 1e4), Pose { position: [40.0, 0.0, 0.0], scale: 4.9, ..pose() });
    let mut d = DroneState { velocity: [-16.0, 0.0, 0.0], ..DroneState::default() };
    while p.position[0] > 0.0 {
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut world);
    }
    let in_step =
        4.9 * 3.0 / world.clone().nearest([40.0, 0.0, 0.0]).nearest.map_or(0.0, |n| distance(n, [40.0, 0.0, 0.0]));
    assert!(p.scale > 1.5 * in_step && p.scale < 4.9, "{p:?}, in step {in_step}");
    world.balls.clear();
    f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut world);
    assert!((p.scale / 4.9 - 1.0).abs() < 0.02, "{p:?}");
}

#[test]
fn ahead_first_a_step_of_many_heights_makes_the_drone_no_smaller_than_whats_ahead_needs() {
    // 4 heights a step, along a wall, to a ball 0.9 heights off: 0.9 times its size, not e^-4
    let world = Things { balls: vec![([8.0, 72.2, 0.0], 1.0)], walls: vec![0.0], ..Things::default() };
    let flown = |on| coasted(&mut world.clone(), &to_surface(on), [8.0, 0.0, 0.0], [0.0, 3200.0, 0.0], 2);
    let (as_ever, ahead) = (flown(false)[1].scale, flown(true)[1].scale);
    assert!((as_ever - 0.9).abs() < 0.01 && (ahead / as_ever - 1.0).abs() < 0.05, "{ahead}, without it {as_ever}");
}

#[test]
fn ahead_first_goes_on_through_the_hosts_rescales_and_the_limits_loops() {
    // The same flight past balls, its units made 4 times bigger halfway; and looped at the scale's limits, the world's
    // balls about one place
    let world = Things { balls: vec![([0.0, 4.0, 0.0], 1.0), ([-60.0, 4.0, 0.0], 1.0)], ..Things::default() };
    let s = to_surface(true);
    let start = || {
        let p = Pose { position: [40.0, 0.0, 0.0], scale: 4.0, ..pose() };
        (Features::new(0.5, 1e4), p, DroneState { velocity: [-16.0, 0.0, 0.0], ..DroneState::default() })
    };
    let (mut f, mut p, mut d) = start();
    let (mut g, mut q, mut e) = start();
    let (mut here, mut there) = (world.clone(), world);
    for step in 0..400 {
        if step == 150 {
            g.rescale(4.0, [7.0, 0.0, 0.0]);
            let moved = |x: [f64; 3]| [7.0 + 4.0 * x[0], 4.0 * x[1], 4.0 * x[2]];
            (q.position, q.scale) = (moved(q.position), 4.0 * q.scale);
            there.balls.iter_mut().for_each(|(c, r)| (*c, *r) = (moved(*c), 4.0 * *r));
        }
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut here);
        g.frame(&mut q, &mut e, &controls(), &s, STEP, &mut there);
        let by = if step < 150 { 1.0 } else { 4.0 };
        assert!((q.scale / p.scale / by - 1.0).abs() < 1e-9, "step {step}: {q:?}, {p:?}");
    }
    let looping = Settings { min_scale: 0.01, max_scale: 1.0, loop_factor: Some(100.0), ..s };
    let (mut f, mut p) = (Features::new(0.5, 1e4), Pose { position: [8.0, 0.0, 0.0], ..pose() });
    let mut d = DroneState { velocity: [-16.0, 0.0, 0.0], ..DroneState::default() };
    let mut wall = Things { walls: vec![0.0], ..Things::default() };
    for step in 0..1000 {
        f.frame(&mut p, &mut d, &controls(), &looping, STEP, &mut wall);
        let off = p.position[0] / p.scale;
        assert!((off / 8.0 - 1.0).abs() < 0.05 && (0.01..=1.0).contains(&p.scale), "step {step}: {off} m, {p:?}");
    }
    assert!(f.jumps >= 3, "{}", f.jumps);
}

#[test]
fn ahead_first_the_host_is_asked_of_the_way_ahead_apart_and_seldom() {
    // Once a step where the drone is, as without it; ahead, a dozen times at most, half that as a rule
    let mut world = Things { balls: vec![([0.0, 4.0, 0.0], 1.0), ([-60.0, 1.0, 0.0], 2.0)], ..Things::default() };
    coasted(&mut world, &to_surface(true), [20.0, 0.0, 0.0], [-16.0, 0.0, 0.0], 300);
    assert!(world.measured == 300 && (100..1800).contains(&world.looked), "{} looks", world.looked);
    let looked = world.looked;
    coasted(&mut world, &to_surface(false), [20.0, 0.0, 0.0], [-16.0, 0.0, 0.0], 300);
    assert_eq!(world.looked, looked);
}

#[test]
fn ahead_first_the_drone_grown_by_hand_beside_a_wall_stays_so() {
    // Flown along a wall 8 m off, grown by hand till it's 0.5 m off it: nearer than Ahead First lets it grow by itself, and
    // it's left there
    let mut wall = Things { walls: vec![0.0], ..Things::default() };
    let s = to_surface(true);
    let (mut f, mut p) = (Features::new(0.5, 1e4), Pose { position: [8.0, 0.0, 0.0], ..pose() });
    let mut d = DroneState { velocity: [0.0, 4.0, 0.0], ..DroneState::default() };
    while p.scale < 16.0 {
        f.frame(&mut p, &mut d, &Controls { scale: 8.0, ..controls() }, &s, STEP, &mut wall);
    }
    let grown = p.scale;
    for _ in 0..500 {
        f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut wall);
    }
    assert!((p.scale / grown - 1.0).abs() < 1e-6, "{grown} times as big by hand, then {}", p.scale);
}

#[test]
fn ahead_first_lengths_past_the_numbers_range_are_no_panic() {
    let s = Settings { auto_scale: true, auto_scale_ahead_first: true, ..vacuum() };
    for scale in [1e160, 1e300, 1e-300] {
        let (mut f, mut p) = (Features::new(0.1, 1e4), Pose { position: [10.0 * scale, 0.0, 0.0], scale, ..pose() });
        let mut d = DroneState { velocity: [1e9, 1e9, 0.0], ..DroneState::default() };
        for _ in 0..20 {
            f.frame(&mut p, &mut d, &controls(), &s, STEP, &mut sel(0.0, 1));
            assert!(p.scale.is_finite() && p.scale > 0.0, "{p:?}");
        }
    }
}
