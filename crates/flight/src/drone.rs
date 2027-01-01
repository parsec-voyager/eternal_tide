//! The drone as the core flies it, for any host (a Godot node, Blender's thin caller): its pose (where its camera is,
//! which way it and its physics' frame are turned, how big it is: world or map units, f64) and the core's flight
//! features (eternal_tide_core::features: the physics in fixed 0.01 s steps, the brake, auto scale, the scale and
//! zoom controls, lens clip, stop at surface, tidal lock, gravity, orbit, wrap, loop and the readouts), flown by the
//! controller's raw axes as the scene maps and converts them (the flight sticks through its rates, the feature controls
//! through convert_control()). The scale's limits apply only where the scene loops at them, or where a float32 host
//! holds them (Live::set_hold_limits()). The camera sits on the
//! drone as the scene's rig has it; the host shows the pose between the last two steps (shown()). A follower (the
//! spectator view) sets it to a pilot's as drawn (state(), follow()) and flies nothing. Moved here from the Godot host
//! (its drone.rs), 10 December 2026; the host's own parts (Godot's axes and Basis, its clock, the HUD's dictionary)
//! stay there.

use crate::V3;
use crate::look::Look;
use crate::scene::{Features as SceneFeatures, Flight};
use eternal_tide_core::features::{
    Controls, Features, Frame, MOST_FRAME, Pose, Readings, Settings, Surroundings, Target, conj, control_position,
    convert_control, turned,
};
use eternal_tide_core::physics::{Quat, quat_multiply, rotation_matrix};
use eternal_tide_core::rates::{FlightMode, Sticks, flight_mode_params, sticks_to_commands};
use eternal_tide_core::{Commands, DroneParams, DroneState};

/// A surface map's drone starts this high over the surface in its own meters (auto scale keeps it there)
pub const DRONE_HEIGHT: f64 = 10.0;

/// The most a followed drone's size changes from one state to the next (jumped()): the fastest dives' states, a tenth
/// of a second apart, are some 2^8 apart
const MOST_GROWN: f64 = 4096.0;

/// Whether a followed drone has jumped rather than flown to where it is `now` from where the last state had it, and
/// how big (`was`, in the world of this one; None: the first state followed, or one from a standing start): states
/// lost or late. The host forgets the drone's motion then, which its map builds ahead by. A jump has it more than
/// DRONE_HEIGHT of its meters away, the meters the bigger of the two states' (a dive that shrinks it: in the user's
/// torus flight of 11 December, 75 loops a second, each state a tenth of a second on was some 8 levels down, the drone
/// some 250 times smaller and many of its new heights from where it was: every state taken for a jump, the motion
/// forgotten, and the frames followed so built no level ahead of the dive, 4.7 s of 120 behind). By those meters a
/// jump straight up or down is never far, so one that changes its size by more than MOST_GROWN counts as well
pub fn jumped(was: Option<(V3, f64)>, now: &Pose) -> bool {
    !was.is_some_and(|(at, size)| {
        let apart = (0..3).map(|a| (now.position[a] - at[a]).powi(2)).sum::<f64>().sqrt();
        let grown = now.scale / size;
        apart <= DRONE_HEIGHT * now.scale.max(size) && (1.0 / MOST_GROWN..=MOST_GROWN).contains(&grown)
    })
}

/// How far the lens clip reaches over its clip start (its corners' distance, about)
pub const CLIP_CORNER: f64 = 2.3;

/// The most a thrust given outright asks for (newtons: a gamepad's or the Quest controllers', the "thrust" override),
/// the most a map's Maximum Thrust can be set to: what throttle() is a share of while one flies (bindings.gd's
/// THRUST_FULL)
const THRUST_FULL: f64 = 100.0;

pub struct Drone {
    pub pose: Pose,
    state: DroneState,
    pub features: Features,
    /// The host's own clip start (drone meters; None: the scene's), in place of the scene's Clip Start (Bounded's lower
    /// bound) and the clip start it starts with: Godot's depth buffer on the screen tells apart a millionth of the
    /// distance with the near plane at 0.1, where Blender's flickered below the scenes' 0.5 (the Quest's can't: there
    /// it is 1, tests/xr_depth.gd)
    host_clip_start: Option<f64>,
    /// The scene's Clip Start (drone meters) as last flown, or as the drone was made: lens clip's rest without the
    /// host's own (clip_rest())
    scene_clip_start: f64,
    /// The scene's clip end (drone meters): where the view ends with lens clip untouched (lens_clip())
    scene_clip_end: f64,
    /// The drone camera's own size on the drone (the add-on's Drone_Camera scale, the Camera control's): the view is
    /// drawn as from a camera this many times the drone's size (view_scale()), the drone's own size, speed and
    /// flight as they are. In the headset that is the viewer's size: the world looks this many times smaller
    pub camera_scale: f64,
    /// The share of that size the camera is drawn at, to fit where the drone is (fit_camera(); 1: all of it)
    fit: f64,
    /// What orbit turns the drone about, while its switch is on with something selected (the selected object's
    /// origin as the host measures it; world units): the HUD's Orbit Pivot marker
    pivot: Option<V3>,
    /// While the host's panel has the controller (hold_controls()): the flight sticks' commands as they were when it
    /// took them, worked out then by the settings then (None till the first frame held), the drone flown by them and
    /// every feature control at rest. The user's, 12 December 2026: the panel held the raw sticks and read them anew
    /// each frame by the settings as they were being changed, and a control held as the panel opened went on (a lens
    /// clip pushed out to 23 billion units on the smooth knot); "i dont want the changed controls to apply until you
    /// exit the ui"
    holding: bool,
    held: Option<(Commands, f64)>,
    /// The throttle flown by last (throttle())
    throttle: f64,
    /// The beginner's view, while the drone's flown by it (frame()'s "look_x"), and whether the last frame was
    look: Look,
    easy: bool,
    /// The camera's turn on the drone as last flown (Camera Tilt's: Flight::camera), or as the pilot followed has it
    camera: Quat,
    /// Whether it has flown a frame since it was made, or started over: till then it stands under the view its flight
    /// starts with, whatever the camera's tilt is set to (mount())
    flown: bool,
}

impl Default for Drone {
    fn default() -> Self {
        Drone::new(None, [0.0; 3], 1.0)
    }
}

impl Drone {
    /// At position, scale world units a drone meter, turned as the scene's camera looks (its rotation less its own on
    /// the drone), its clip planes the scene's at that size. Level is how it's turned there (Pose::frame), as in the
    /// add-on, where it's how the Drone object is turned: Horizon and Angle bring the drone back to the view it started
    /// with, and with nothing selected gravity pulls down its own Z. (Level was the map's axes, whatever the camera's
    /// own turn on the drone: hands off, the two modes swung the view off the map within a second)
    pub fn new(flight: Option<&Flight>, position: V3, scale: f64) -> Drone {
        let camera = flight.map_or([1.0, 0.0, 0.0, 0.0], |f| f.camera);
        let orientation = flight
            .and_then(|f| f.camera_rotation)
            .map_or([1.0, 0.0, 0.0, 0.0], |view| quat_multiply(view, conj(camera)));
        let clip = flight.map(|f| f.clip).unwrap_or([0.1, 1e4]);
        Drone {
            pose: Pose { position, orientation, frame: orientation, scale },
            state: DroneState::default(),
            features: Features::new(clip[0] * scale, clip[1] * scale),
            host_clip_start: None,
            scene_clip_start: flight.map_or(clip[0], |f| f.features.default_clip_start),
            scene_clip_end: clip[1],
            camera_scale: 1.0,
            fit: 1.0,
            pivot: None,
            holding: false,
            held: None,
            throttle: 0.0,
            look: Look::default(),
            easy: false,
            camera,
            flown: false,
        }
    }

    /// The drone put somewhere else, its camera there turned as `view`: level is that view from here on, as a new
    /// drone's (Drone::new())
    pub fn stand(&mut self, position: V3, view: Quat) {
        self.pose.position = position;
        self.pose.orientation = quat_multiply(view, conj(self.camera));
        self.pose.frame = self.pose.orientation;
    }

    /// The camera's turn on the drone as its flight has it now: a change of Camera Tilt tilts the view, the drone
    /// flying on as it was. But the view a flight starts with is the scene's camera's at any tilt, and a beginner's
    /// (easy) is where the hand has turned it: there it's the drone that turns, under the camera.
    fn mount(&mut self, camera: Quat, easy: bool) {
        if camera == self.camera {
            return;
        }
        if easy || !self.flown {
            let view = quat_multiply(self.pose.orientation, self.camera);
            let turn = quat_multiply(quat_multiply(view, conj(camera)), conj(self.pose.orientation));
            self.features.look(&mut self.pose, turn);
            if !self.flown {
                self.pose.frame = self.pose.orientation;
            }
        }
        self.camera = camera;
    }

    /// The controls held (the host's panel has the controller) or given back: held, the flight sticks fly on as they
    /// are at the next frame, by the settings then, whatever the axes or the settings after, and every feature
    /// control rests; given back, the controller's own again, by the settings then.
    pub fn hold_controls(&mut self, on: bool) {
        self.holding = on;
        if !on {
            self.held = None;
        }
    }

    /// The host's clip start (drone meters; None: the scene's) from here on, and the clip start now with it
    pub fn set_host_clip_start(&mut self, drone_meters: Option<f64>) {
        self.host_clip_start = drone_meters;
        if let Some(c) = drone_meters {
            // (at the camera's own size, the Camera control's: as frame()'s lower bound has it. Without, a camera a
            // hundredth its size had its clip start a hundred times too far, everything nearer cut away)
            self.features.clip_start = c * self.camera_scale * self.pose.scale;
        }
    }

    /// A frame of dt flown by the controller's raw axes (as many as it has; NaN for one that hasn't reported yet: at
    /// rest) and the keyboard's overrides (a control's
    /// effect by name, -1 to 1, one-way ones 0 to 1, as if its stick were moved that way: the scene's inverts don't
    /// apply to it), with the scene's settings, through what the host knows of its surroundings (world: the selected
    /// object measured, a surface crossed)
    pub fn frame(
        &mut self,
        flight: &Flight,
        features: &SceneFeatures,
        axes: &[f64],
        overrides: &dyn Fn(&str) -> Option<f64>,
        dt: f64,
        world: &mut dyn Surroundings,
    ) -> Frame {
        // (a beginner's flight, below)
        let easy = overrides("look_x").is_some();
        self.mount(flight.camera, easy);
        self.flown = true;
        let s = &flight.settings;
        let three_d = s.mode == FlightMode::ThreeD;
        // A control's raw position: the keyboard's (made to read as the stick would, inverts and all), its axis's, or
        // its rest (one-way controls at the bottom of their stick, the 3D throttle at its middle)
        let raw = |name: &str, axis: Option<i64>, invert: bool, one_way: bool| -> f64 {
            let flip = |x: f64| if invert { -x } else { x };
            if let Some(effect) = overrides(name) {
                return flip(if one_way { 2.0 * effect - 1.0 } else { effect });
            }
            // An axis the controller hasn't reported yet (NaN) or doesn't have is at rest too
            axis.and_then(|a| axes.get(a as usize).copied())
                .filter(|x| x.is_finite())
                .unwrap_or_else(|| flip(if one_way { -1.0 } else { 0.0 }))
        };
        let [ta, ya, pa, ra] = flight.axes;
        let sticks = Sticks {
            throttle: raw("throttle", ta, s.invert.throttle, !three_d && !s.throttle_centered),
            yaw: raw("yaw", ya, s.invert.yaw, false),
            pitch: raw("pitch", pa, s.invert.pitch, false),
            roll: raw("roll", ra, s.invert.roll, false),
        };
        let mut commands: Commands = sticks_to_commands(&sticks, s);
        // A thrust given outright (newtons: a gamepad's, thirds of the most a map can set by its bumper and triggers,
        // whatever the map's Maximum Thrust): in place of the throttle stick's. Backward only in 3D mode, as the
        // stick's.
        let outright = overrides("thrust");
        if let Some(thrust) = outright {
            commands.thrust = if three_d { thrust } else { thrust.max(0.0) };
        }
        // The thrust pointed ("thrust_x", "thrust_y", "thrust_z" among the overrides: a way in the drone camera's own
        // axes, right, up and back, as Godot's and Blender's cameras both have them; its length doesn't matter): a hand's
        // in the headset, whose room the camera carries, so it's the same way on the drone however that turns. One that
        // points nowhere (a controller not tracked) pushes nowhere, not the drone's own way.
        if let (Some(x), Some(y), Some(z)) = (overrides("thrust_x"), overrides("thrust_y"), overrides("thrust_z")) {
            let r = rotation_matrix(flight.camera);
            commands.thrust_direction = Some(r.map(|row| row[0] * x + row[1] * y + row[2] * z));
            if commands.validate().is_err() {
                (commands.thrust, commands.thrust_direction) = (0.0, None);
            }
        }
        let full = if outright.is_some() { THRUST_FULL } else { s.max_thrust };
        self.throttle = if full > 0.0 { (commands.thrust / full).clamp(-1.0, 1.0) } else { 0.0 };
        // (held: as they were at the first frame held, by the settings then)
        if self.holding {
            (commands, self.throttle) = *self.held.get_or_insert((commands, self.throttle));
        }
        let holding = self.holding;
        let position = |name: &str| -> Option<f64> {
            let (_, c) = flight.controls.iter().find(|(n, _)| n == name)?;
            // (a centered one-way control rests at its stick's middle and reads its upper half, as the throttle's:
            // a key's or a trigger's 0 to 1 is that half, where taken for the whole stick a half-pulled trigger braked
            // nothing)
            Some(control_position(
                raw(name, c.axis, c.invert, c.one_way && !c.centered),
                c.invert,
                c.one_way,
                c.centered,
                c.deadzone,
            ))
        };
        let control = |name: &str| -> f64 {
            // (at rest while held)
            if holding {
                return 1.0;
            }
            let Some((_, c)) = flight.controls.iter().find(|(n, _)| n == name) else { return 1.0 };
            convert_control(
                raw(name, c.axis, c.invert, c.one_way && !c.centered),
                c.invert,
                c.one_way,
                c.centered,
                c.deadzone,
                c.factor,
            )
        };
        // The Camera control (the add-on's scale_camera()): the camera's own size, not the drone's, about the camera
        // itself (the eyes: the view is drawn about it), its clip planes with it with Scale Lens Clip with Camera.
        // The user's, 8 December 2026: "i want it to change the percieved scale of the user in vr, without changing
        // the drone scale or speed"
        let camera = control("camera");
        if camera != 1.0 && camera.is_finite() && camera > 0.0 && dt > 0.0 {
            // (no more of a long frame than the flight takes of it: a second's stall with the control held doubled
            // the camera's size at once)
            let k = camera.powf(dt.min(MOST_FRAME));
            self.camera_scale *= k;
            if features.scale_lens_clip_with_camera {
                self.features.clip_start *= k;
                self.features.clip_end *= k;
            }
        }
        let controls = Controls {
            commands,
            scale: control("scale"),
            zoom: control("zoom"),
            lens_clip: control("lens_clip"),
            brake: control("brake"),
            orbit: if holding { 0.0 } else { position("orbit").unwrap_or(0.0) },
        };
        // A beginner's flight ("look_x" and "look_y" among the overrides: the view turned so far this frame, rad, right
        // and up; "up_x", "up_y", "up_z": the way up off the ground below, Godot's axes; "tip_most": how far the view
        // may tip from level, rad): the view is turned outright and kept level over the ground (look.rs), so what else
        // levels or turns it rests (the flight mode's leveling, tidal lock), and so does gravity; and the auto brake is on:
        // let go, it stops and hovers. What a pilot's modes call level after it is the view it's handed over with, as at
        // a flight's start: kept from there, it was upside down once the drone had been flown round to a globe's far
        // side (tidal lock, which takes level round with the ground, rests too)
        if easy {
            let by = ["look_x", "look_y"].map(|name| overrides(name).unwrap_or(0.0));
            let ground = match (overrides("up_x"), overrides("up_y"), overrides("up_z")) {
                (Some(x), Some(y), Some(z)) => Some([x, -z, y]),
                _ => None,
            };
            let most = overrides("tip_most").unwrap_or(std::f64::consts::FRAC_PI_2);
            let camera = quat_multiply(self.pose.orientation, flight.camera);
            let turn = self.look.turn(camera, by, ground, most, dt);
            self.features.look(&mut self.pose, turn);
        } else {
            self.look = Look::flown();
            if self.easy {
                self.pose.frame = self.pose.orientation;
            }
        }
        self.easy = easy;
        let (level, limit) = if easy { (0.0, None) } else { flight_mode_params(s) };
        let f = features;
        self.scene_clip_start = f.default_clip_start;
        // The scale's limits only where the scene loops at them, or where the host holds them (a float32 host's:
        // Live::set_hold_limits(); the core holds finite limits wherever there's no loop): a float64 host needs none of
        // its own.
        let held = f.loop_on || f.hold_limits;
        let (min_scale, max_scale) = if held { (f.min_scale, f.max_scale) } else { (0.0, f64::INFINITY) };
        let settings = Settings {
            auto_scale: f.auto_scale,
            auto_scale_mesh: f.auto_scale_mesh,
            auto_scale_max_distance: f.auto_scale_max_distance,
            auto_scale_max_at_start: f.auto_scale_max_at_start,
            auto_scale_ahead_first: f.auto_scale_ahead_first,
            auto_scale_side_smoothing: f.auto_scale_side_smoothing,
            auto_scale_axes: f.auto_scale_axes.get(),
            bounded: f.bounded,
            default_clip_start: self.clip_rest() * self.camera_scale,
            scale_lens_clip: f.scale_lens_clip,
            scale_lens_clip_zoom: f.scale_lens_clip_zoom,
            scale_camera: f.scale_camera,
            scale_camera_zoom: f.scale_camera_zoom,
            auto_brake: f.auto_brake || easy,
            brake_factor: f.brake_factor,
            min_scale,
            max_scale,
            loop_factor: f.looping(),
            loops_go_deeper: false,
            tidal_lock: f.tidal_lock && !easy,
            tidal_lock_mesh: f.tidal_lock_mesh,
            tidal_lock_axes: f.tidal_lock_axes.get(),
            gravity_mesh: f.gravity_mesh,
            orbit_axes: f.orbit_axes,
            camera: flight.camera,
            camera_tilt: f.camera_tilt,
            wrap: f.wrap.get(),
            unit_log2: f.unit_log2,
            physics: DroneParams {
                mass: flight.mass,
                gravity: [0.0; 3],
                drag_coefficient: flight.drag_coefficient,
                air_density: flight.air_density,
                reference_area: flight.reference_area,
                ground_z: None,
                auto_level_strength: level,
                angle_limit: limit,
            },
            gravity: if easy { 0.0 } else { flight.gravity },
        };
        // The host's own move of the drone this frame ("shift_x", "shift_y", "shift_z" among the overrides: world
        // units, Godot's axes; the headset's Head Moves Drone, the head's own steps). Before the frame's steps, so
        // the first of them takes it as it takes the flight's: stop at surface holds a lean through the selected
        // object's surface as it holds a flight through it, and auto scale shrinks the drone as it nears
        if let (Some(x), Some(y), Some(z)) = (overrides("shift_x"), overrides("shift_y"), overrides("shift_z"))
            && [x, y, z].iter().all(|v| v.is_finite())
        {
            for (p, d) in self.pose.position.iter_mut().zip([x, -z, y]) {
                *p += d;
            }
        }
        let frame = self.features.frame(&mut self.pose, &mut self.state, &controls, &settings, dt, world);
        self.camera_scale *= frame.camera;
        self.pivot = if controls.orbit > 0.0 { world.measure(self.pose.position).map(|t| t.origin) } else { None };
        frame
    }

    /// Where orbit's pivot is from the camera shown (world units, the map's axes; None with orbit off or nothing
    /// selected): what the HUD marks
    pub fn pivot_from_camera(&self) -> Option<V3> {
        let (pivot, c) = (self.pivot?, self.shown().position);
        Some([pivot[0] - c[0], pivot[1] - c[1], pivot[2] - c[2]])
    }

    /// The HUD's readouts as the add-on writes them (its readouts.py), those the scene shows, a line each; Date and
    /// Time by the host's clock (its local time as YYYY-MM-DD Www HH:MM:SS)
    pub fn readouts_with(&self, flight: &Flight, clock: &dyn Fn() -> String) -> String {
        let Some(r) = self.features.readings else { return String::new() };
        let Readings { altitude, below, speed, scale, scale_speed } = r;
        flight
            .features
            .readouts
            .iter()
            .filter_map(|name| {
                Some(match name.as_str() {
                    "Altitude" => format!("Altitude: {}", length(altitude, "m", below)),
                    "Speed" => format!("Speed: {}", length(speed, "m/s", false)),
                    // (the camera's size, as the add-on's readout reads the drone camera's world scale)
                    "Scale" => format!("Scale: {}", factor(scale + self.camera_scale.log10(), "x")),
                    "Scale Speed" => format!("Scale Speed: {}", factor(scale_speed, "x/s")),
                    "Date and Time" => clock(),
                    _ => return None,
                })
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The readouts with the Altitude a host's own measure, meters (an Earth's: to its tiles' nearest ground, where
    /// auto scale measures the drone's height over the valley), negative under the ground
    pub fn readouts_over_with(&self, flight: &Flight, altitude: Option<f64>, clock: &dyn Fn() -> String) -> String {
        let all = self.readouts_with(flight, clock);
        let Some(meters) = altitude.filter(|m| m.is_finite()) else { return all };
        let line = format!("Altitude: {}", length((meters != 0.0).then(|| meters.abs().log10()), "m", meters < 0.0));
        all.lines().map(|l| if l.starts_with("Altitude:") { line.as_str() } else { l }).collect::<Vec<_>>().join("\n")
    }

    /// The drone's velocity (world or map axes, drone meters a second)
    pub fn velocity(&self) -> V3 {
        self.state.velocity
    }

    /// How hard the drone is thrusting, as last flown: its thrust as a share of the most its controls can ask for, -1 to
    /// 1 (under 0: backward). What the host's sound follows.
    pub fn throttle(&self) -> f64 {
        self.throttle
    }

    /// The drone's velocity set (a test's: a followed flight flown on from where it was, at its speed then)
    pub fn set_velocity(&mut self, velocity: V3) {
        self.state.velocity = velocity;
    }

    /// What the HUD's horizon is level with, from the camera shown (the add-on's get_horizon_level()), in the map's or
    /// Blender's axes: toward the selected object (target: its origin and its nearest surface point; with Horizon's
    /// Mesh the point, else the origin, a surface map's center) along auto scale's Split Axes, or with nothing selected
    /// the way the drone's gravity pulls (down the frame's Z at its strength); None while hidden or with no down. From
    /// the camera moved by offset (world units: the headset's eyes, off the camera by however the head leans, so the
    /// dot lies on the pivot as the eyes see it)
    pub fn horizon_down(
        &self,
        flight: &Flight,
        features: &SceneFeatures,
        target: Option<(V3, Option<V3>)>,
        offset: V3,
    ) -> Option<V3> {
        if !features.horizon {
            return None;
        }
        let down = match target {
            Some((origin, nearest)) => {
                let point = if features.horizon_mesh { nearest.unwrap_or(origin) } else { origin };
                let c = self.shown().position;
                let c = [c[0] + offset[0], c[1] + offset[1], c[2] + offset[2]];
                let way = [point[0] - c[0], point[1] - c[1], point[2] - c[2]];
                features.auto_scale_axes.get().map_or(way, |a| a.project(way))
            }
            None if flight.gravity != 0.0 => {
                // (a way alone, with nothing it points at: as far as FAR, which is as good as no distance)
                let r = rotation_matrix(self.shown().frame);
                [r[0][2] * flight.gravity * FAR, r[1][2] * flight.gravity * FAR, r[2][2] * flight.gravity * FAR]
            }
            None => return None,
        };
        // Its length is how far the point is (world units): the headset stands the horizon's down dot there, where
        // both eyes see it in one place. Held to FAR: a float32's squares overflow past 10^19, and Godot's Vector3
        // of a map's center 10^30 units off normalized to nothing ("Vector3 cannot be normalized")
        let length = (down[0] * down[0] + down[1] * down[1] + down[2] * down[2]).sqrt();
        if !(length > 0.0) {
            return None;
        }
        let k = if length > FAR { FAR / length } else { 1.0 };
        Some([k * down[0], k * down[1], k * down[2]])
    }

    /// The pose to show now (between the last two steps)
    pub fn shown(&self) -> Pose {
        self.features.shown(&self.pose)
    }

    /// The camera's own size at the pose drawn now (camera_scale is after the last step, which the scale control moves
    /// with Scale Camera off)
    pub fn shown_camera_scale(&self) -> f64 {
        self.camera_scale * self.features.shown_camera()
    }

    /// The velocity at the time of the pose drawn now (Features::shown_velocity(): the world's axes, drone meters a
    /// second)
    pub fn shown_velocity(&self) -> V3 {
        self.features.shown_velocity(&self.state)
    }

    /// The clip planes at the pose shown (world units), the camera made to fit its place (fit_camera())
    pub fn shown_clip(&self) -> (f64, f64) {
        let (start, end) = self.own_clip();
        (start * self.fit, end * self.fit)
    }

    /// The clip planes at the pose shown, the camera its own size: the features' are the last step's, and drawn with the
    /// shown pose's scale they went back and forth by the step's scaling every other frame (the clip end 50,000 then
    /// 49,714 drone m: things at either plane flickered)
    fn own_clip(&self) -> (f64, f64) {
        let k = if self.pose.scale > 0.0 { self.shown().scale / self.pose.scale } else { 1.0 };
        (self.features.clip_start * k, self.features.clip_end * k)
    }

    /// The camera made to fit where the drone is shown, each frame once the host knows how far the nearest surface is
    /// (near, world units; None: its own size again): so near that the near plane would cut it, the camera is drawn as
    /// much smaller as that takes, with all of its view: the clip planes and the fog, and in the headset how far apart the
    /// eyes are and how far a lean goes. The drone's own size and speed stay as they are. So a drone of any size goes
    /// through any gap, and no wall is cut open or stands between the eyes; it sees as much, drawn at the same cost, as
    /// the drone that fits there would. Made longer, the lens cuts by as much as it did.
    pub fn fit_camera(&mut self, near: Option<f64>) {
        let k = if self.pose.scale > 0.0 { self.shown().scale / self.pose.scale } else { 1.0 };
        let reach = self.clip_reach() * k * CLIP_CORNER;
        let fit = near.filter(|&d| d > 0.0 && d < reach).map_or(1.0, |d| d / reach);
        self.fit = if fit > 0.0 { fit } else { 1.0 };
    }

    /// The camera moved by the host itself (free flight)
    pub fn moved(&mut self, d: V3) {
        for (p, d) in self.pose.position.iter_mut().zip(d) {
            *p += d;
        }
        self.features.hold();
    }

    /// The drone made k times its size where it is, standing still (the host put it somewhere else: a place to look
    /// from), its clip planes with it
    pub fn rescale_about_camera(&mut self, k: f64) {
        if k.is_finite() && k > 0.0 {
            self.pose.scale *= k;
            self.features.clip_start *= k;
            self.features.clip_end *= k;
        }
        self.state = DroneState::default();
        self.features.hold();
    }

    /// The host's units made s times bigger, its origin moved to offset (a surface map's loop or recenter): the pose
    /// and the features with them
    pub fn rescale(&mut self, s: f64, offset: V3) {
        let p = self.pose.position;
        self.pose.position = [offset[0] + s * p[0], offset[1] + s * p[1], offset[2] + s * p[2]];
        self.pose.scale *= s;
        self.features.rescale(s, offset);
    }

    /// Another drone's flight taken over from where this one follows it (follow()), this host's units however many
    /// times bigger its scale here is: its lens clip, of this scene's own clip end, what its features kept of the
    /// flight (Features::resume()), and whether it's a beginner's
    pub fn resume(&mut self, from: &Drone) {
        self.easy = from.easy;
        self.set_lens_clip(from.lens_clip());
        self.features.resume(&from.features, self.pose.scale / from.shown().scale);
    }

    /// A flight taken over flown on with no stop (Features::owe_step())
    pub fn owe_step(&mut self) {
        self.features.owe_step();
    }

    /// The drone moved with what it rides on (a Blender drone parented to another object, that object moved): every
    /// point p fixed to that is now offset + s * p turned by turn. Its pose, its velocity's way and its clip planes go
    /// with it, nothing shown between; what its features measured in the world stays, so a ride counts as flight
    /// (Features::carry())
    pub fn carry(&mut self, turn: Quat, s: f64, offset: V3) {
        self.features.carry(&mut self.pose, &mut self.state, turn, s, offset);
    }

    /// Lens clip now: how many times as far the view ends as the scene has it at the drone's size (1 untouched; the
    /// Lens Clip control without Bounded, or the drone scaled without Scale Lens Clip, move it)
    pub fn lens_clip(&self) -> f64 {
        let rest = self.scene_clip_end * self.pose.scale;
        if rest > 0.0 && rest.is_finite() { self.features.clip_end / rest } else { 1.0 }
    }

    /// Lens clip set to so many times the scene's own clip end at the drone's size now (lens_clip()'s)
    pub fn set_lens_clip(&mut self, clip: f64) {
        self.features.clip_end = clip * self.scene_clip_end * self.pose.scale;
    }

    /// The view's size: world units a meter of the viewer's (the drone's shown scale times the camera's own,
    /// camera_scale, made to fit its place: fit_camera()): what the host draws the map at one over
    pub fn view_scale(&self) -> f64 {
        self.shown().scale * self.shown_camera_scale() * self.fit
    }

    /// The fog's distance now (world units) for a scene's (drone meters): the same share of the way to where the
    /// view ends as in the scene at rest, so the fog always hides that edge. With lens clip untouched that is the
    /// scene's at the drone's scale, growing and shrinking with the drone; the clip end pulled in or pushed out
    /// (lens_clip()) takes the fog with it. (At the drone's scale alone, a lens clip pulled in to see things up
    /// close ended the view short of the fog: the far side of a map cut off sharp. The user's, 7 December 2026:
    /// "have the fog follow the lens clip"; the add-on's fog the same, its solid_sky.fog_distance().)
    pub fn fog_distance(&self, scene: f64) -> f64 {
        if self.scene_clip_end > 0.0 {
            scene * self.shown_clip().1 / self.scene_clip_end
        } else {
            scene * self.shown().scale * self.fit
        }
    }

    /// The clip start's rest (drone meters): the host's own, else the scene's Clip Start. Lens clip pushes the clip
    /// start out from it, and Bounded holds it there at the least.
    pub fn clip_rest(&self) -> f64 {
        self.host_clip_start.unwrap_or(self.scene_clip_start)
    }

    /// The clip start the drone's place is measured by (world units): as it is, but never past its rest at the camera's
    /// and the drone's sizes. The floor goes by it, the clip start by the drone's size and auto scale by the drone's
    /// height, so held out to most of the height it had the floor lift the drone, auto scale grow it for that and the clip
    /// start with it (the user's Earth flight of 14 December 2026: 2.8 km in 1.3 s). Made longer, the lens cuts into the
    /// ground, as it's meant to.
    pub fn clip_reach(&self) -> f64 {
        self.features.clip_start.min(self.clip_rest() * self.camera_scale * self.pose.scale)
    }

    /// How near a surface (drone meters) the drone is too big for its place (Surroundings::close()): where the near plane
    /// of a camera its own size would cut it. From nearer than that it keeps its size, a point that only what it flies
    /// at is in the way of: with auto scale it gets smaller as it nears that, without it stops there. (It was kept that
    /// far off every surface till 25 December 2026: in a gap narrower than twice that, each wall threw it at the other,
    /// auto scale growing it for how far it was thrown, till it was out of the map or inside it.)
    pub fn close(&self) -> f64 {
        self.clip_rest() * CLIP_CORNER
    }

    /// The drone as drawn now, for a follower (the spectator view): its pose as shown (where the camera is, the
    /// drone's and its frame's turns, its scale), the camera's own turn on it, the clip planes as shown (world units)
    /// and the clip start's rest (drone meters: the follower keeps the pilot's lens clip by it, its own clip start being
    /// another), for the HUD its velocity and readouts, and for the sound its throttle. Every float exact (exact()).
    pub fn state(&self) -> serde_json::Value {
        use serde_json::json;
        let p = self.shown();
        // (its own, as its camera's size is: a follower's camera is made to fit by what that one draws)
        let (start, end) = self.own_clip();
        let r = self.features.readings;
        let readings = r.map_or(serde_json::Value::Null, |r| {
            json!({"altitude": r.altitude.map(exact), "below": r.below, "speed": r.speed.map(exact),
                   "scale": exact(r.scale), "scale_speed": exact(r.scale_speed)})
        });
        json!({
            "position": p.position.map(exact), "orientation": p.orientation.map(exact), "frame": p.frame.map(exact),
            "camera": self.camera.map(exact), "scale": exact(p.scale),
            "clip": [exact(start), exact(end)], "clip_rest": exact(self.clip_rest()),
            "camera_scale": exact(self.shown_camera_scale()), "jumps": self.features.jumps,
            "velocity": self.state.velocity.map(exact), "readings": readings, "throttle": exact(self.throttle),
        })
    }

    /// The drone set to a pilot's (state()) and held there: shown() is then exactly the pilot's pose, nothing between
    /// steps, and no step is flown. The clip end the pilot's; the clip start the pilot's lens clip (its clip start over
    /// its rest) times this host's own rest, so a follower whose clip start differs (the Mac's 0.1 drone m, the
    /// headset's 1) draws as near as its own depth buffer is made for, pushed out by the pilot's lens clip alike.
    pub fn follow(&mut self, state: &serde_json::Value) -> Result<(), String> {
        let pose = Pose {
            position: floats(state, "position")?,
            orientation: floats(state, "orientation")?,
            frame: floats(state, "frame")?,
            scale: float(state, "scale")?,
        };
        let [start, end] = floats(state, "clip")?;
        let rest = float(state, "clip_rest")?;
        if !(pose.scale > 0.0 && pose.scale.is_finite() && pose.position.iter().all(|x| x.is_finite())) {
            return Err(format!("a drone of scale {} at {:?}", pose.scale, pose.position));
        }
        // (nothing of the drone set before here: a state refused leaves it as it was)
        self.camera_scale = float(state, "camera_scale").unwrap_or(1.0);
        // (flights logged before 25 December 2026 don't have the camera's turn: it was always as the map came with it,
        // which the drone was made with)
        self.camera = floats(state, "camera").unwrap_or(self.camera);
        self.flown = true;
        self.features.jumps = state.get("jumps").and_then(|j| j.as_u64()).unwrap_or(0);
        self.pose = pose;
        self.features.hold();
        self.features.clip_end = end;
        // (by the rests' ratio, 1 exactly where they're the same: the pilot's clip start to the last bit)
        self.features.clip_start = if rest > 0.0 { start * (self.clip_rest() / rest) } else { start };
        // (the HUD's: its velocity marker, its readouts; the sound's throttle, which flights logged before 23 December
        // 2026 don't have)
        self.state.velocity = floats(state, "velocity").unwrap_or([0.0; 3]);
        self.throttle = float(state, "throttle").unwrap_or(0.0);
        self.features.readings = state.get("readings").filter(|r| r.is_object()).and_then(|r| {
            let maybe = |k: &str| r.get(k).filter(|v| !v.is_null()).map(|_| float(r, k)).transpose();
            Some(Readings {
                altitude: maybe("altitude").ok()?,
                below: r.get("below")?.as_bool()?,
                speed: maybe("speed").ok()?,
                scale: float(r, "scale").ok()?,
                scale_speed: float(r, "scale_speed").ok()?,
            })
        });
        Ok(())
    }

    /// A followed drone's to fly again from where it is: its features as a flight's first step finds them. Kept from a
    /// flight before the following, auto scale's reference had the drone grow by as much as the ground had been nearer
    pub fn start_over(&mut self) {
        let jumps = self.features.jumps;
        self.features = Features::new(self.features.clip_start, self.features.clip_end);
        self.features.jumps = jumps;
        (self.flown, self.easy) = (false, false);
    }

    /// The camera's rotation (shown): the drone's, then the camera's own on it (a 3 x 3 matrix)
    pub fn camera_rotation(&self) -> [[f64; 3]; 3] {
        rotation_matrix(quat_multiply(self.shown().orientation, self.camera))
    }

    /// Which way the camera looks (shown), in the map's or Blender's axes (a unit vector)
    pub fn view(&self) -> V3 {
        let r = self.camera_rotation();
        [-r[0][2], -r[1][2], -r[2][2]]
    }
}

/// The furthest a point the HUD marks is told to be (world units): what's further is given this far the same way
/// (Godot's float32 Vector3 squares its numbers to measure it: past 10^19 they overflow)
pub const FAR: f64 = 1e15;

/// The flight states' version: a follower takes only its own
pub const STATE_VERSION: i64 = 1;

/// A map node's flight state (each node's flight_state(), the spectator view's): one line of JSON, the same frame on
/// every node kind: the version, the node's kind ("surface", "scene", ...), the map's name, the drone as drawn
/// (Drone::state()), the world the drone's pose is in, as the node's own exact text or value (null: one that never
/// changes), and the selection: the selected object's name (null: nothing selected) and whether Auto Deselect let go,
/// the scene's default config applied ("released": a follower applies it too, scene::selection_of())
pub fn flight_state(
    kind: &str,
    map: &str,
    drone: &Drone,
    world: serde_json::Value,
    selected: (Option<&str>, bool),
) -> String {
    state_frame(kind, map, drone, world, selected).to_string()
}

/// flight_state()'s frame as a value, for a node kind whose frames are drawn by more than the frame holds: its own keys
/// put beside the frame's (a Mandelbrot floor's look)
pub fn state_frame(
    kind: &str,
    map: &str,
    drone: &Drone,
    world: serde_json::Value,
    selected: (Option<&str>, bool),
) -> serde_json::Value {
    serde_json::json!({
        "v": STATE_VERSION, "kind": kind, "map": map, "drone": drone.state(), "world": world,
        "selected": selected.0, "released": selected.1,
    })
}

/// A flight state read for a follower, a node of that kind flying that map: the state, or what's wrong with it for
/// this node
pub fn read_state(text: &str, kind: &str, map: &str) -> Result<serde_json::Value, String> {
    let state: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("a flight state unread: {e}"))?;
    let version = state.get("v").and_then(|v| v.as_i64());
    if version != Some(STATE_VERSION) {
        return Err(format!("a flight state of version {version:?}, not {STATE_VERSION}"));
    }
    let theirs = state.get("kind").and_then(|k| k.as_str()).unwrap_or("");
    if theirs != kind {
        return Err(format!("a {theirs} map's flight state, for a {kind} map"));
    }
    let flown = state.get("map").and_then(|m| m.as_str()).unwrap_or("");
    if flown != map {
        return Err(format!("the flight state of {flown}, not {map}"));
    }
    Ok(state)
}

/// A float as a flight state writes it: as text, the shortest that reads back as the same f64 (plain within
/// 1e-5..1e16, in powers of ten past them). Read back by Rust's own parse (float()), which is exact: serde_json's
/// rounds a number's 17 digits twice and lands an ulp off now and then, and its exact parser (float_roundtrip) is a
/// feature of the whole build, which would change how every map's numbers are read too.
pub fn exact(x: f64) -> serde_json::Value {
    let plain = x == 0.0 || (1e-5..1e16).contains(&x.abs());
    serde_json::Value::String(if plain { format!("{x}") } else { format!("{x:e}") })
}

/// The float written as exact() writes it under key
pub fn float(value: &serde_json::Value, key: &str) -> Result<f64, String> {
    let text = value.get(key).and_then(|v| v.as_str()).ok_or_else(|| format!("{key}: missing"))?;
    text.parse().map_err(|_| format!("{key}: {text} isn't a number"))
}

/// N floats written as exact() writes them, a list under key
pub fn floats<const N: usize>(value: &serde_json::Value, key: &str) -> Result<[f64; N], String> {
    let list = value.get(key).and_then(|v| v.as_array()).filter(|l| l.len() == N);
    let list = list.ok_or_else(|| format!("{key}: not {N} numbers"))?;
    let mut out = [0.0; N];
    for (x, v) in out.iter_mut().zip(list) {
        let text = v.as_str().ok_or_else(|| format!("{key}: not text"))?;
        *x = text.parse().map_err(|_| format!("{key}: {text} isn't a number"))?;
    }
    Ok(out)
}

/// SI prefixes by thousands from yocto to yotta (the add-on's readouts.PREFIXES: ronto, quecto, ronna and quetta left
/// out, as "320 rm" reads as nothing)
const PREFIXES: [&str; 17] = ["y", "z", "a", "f", "p", "n", "µ", "m", "", "k", "M", "G", "T", "P", "E", "Z", "Y"];

/// A positive number given as its log10, to three significant figures: (its digits, the power of ten of the first)
fn figures(log10: f64) -> (f64, i32) {
    let mut power = log10.floor();
    let mut mantissa = 10f64.powf(log10 - power);
    // Rounded up to 10.0 (9.996), it's the next power's 1.00
    if (mantissa * 100.0).round() / 100.0 >= 10.0 {
        (power, mantissa) = (power + 1.0, 1.0);
    }
    (mantissa, power as i32)
}

/// mantissa x 10^power written out to three significant figures
fn plain(mantissa: f64, power: i32) -> String {
    format!("{:.*}", (2 - power).max(0) as usize, mantissa * 10f64.powi(power))
}

/// A length (or a speed, unit "m/s") from its log10 in meters with an SI prefix, to three figures (12.3 km); past the
/// prefixes in powers of ten (1.23e45 m); None is 0
fn length(log10: Option<f64>, unit: &str, negative: bool) -> String {
    let Some(log10) = log10 else { return format!("0 {unit}") };
    let (mantissa, power) = figures(log10);
    let thousands = power.div_euclid(3);
    let minus = if negative { "-" } else { "" };
    if (-8..=8).contains(&thousands) {
        let prefix = PREFIXES[(thousands + 8) as usize];
        return format!("{minus}{} {prefix}{unit}", plain(mantissa, power - 3 * thousands));
    }
    format!("{minus}{mantissa:.2}e{power} {unit}")
}

/// A factor (a scale, a scale's change a second) from its log10, to three figures: 0.0123x, 456x, 1.23e-15x
fn factor(log10: f64, unit: &str) -> String {
    let (mantissa, power) = figures(log10);
    if (-3..=4).contains(&power) {
        return format!("{}{unit}", plain(mantissa, power));
    }
    format!("{mantissa:.2}e{power}{unit}")
}

/// Where a flight state's world is in another state's, as a map's node works it out (its flight_between()): the
/// origin of the first in the second's units, and how many times bigger its units are there
pub type Placing = (V3, f64);

/// How far off (in the drone's sizes) a map's center is for a flight's curve to go round it (Moving::over()): nearer, the
/// straight lines it's made of are off an orbit's arc by less than a hundredth of the drone's size
const ROUND: f64 = 1000.0;

/// What of a flight state moves between two: the drone's pose, the camera's own turn on it, its clip planes and the
/// camera's own size on it, and its velocity (drone meters a second: the same in any world's units)
#[derive(Clone, Copy)]
struct Moving {
    pose: Pose,
    camera: Option<Quat>,
    sizes: [f64; 3],
    velocity: Option<V3>,
}

impl Moving {
    fn read(state: &serde_json::Value) -> Option<Moving> {
        let drone = state.get("drone")?;
        let pose = Pose {
            position: floats(drone, "position").ok()?,
            orientation: floats(drone, "orientation").ok()?,
            frame: floats(drone, "frame").ok()?,
            scale: float(drone, "scale").ok()?,
        };
        let [start, end] = floats(drone, "clip").ok()?;
        let sizes = [start, end, float(drone, "camera_scale").unwrap_or(1.0)];
        Some(Moving { pose, camera: floats(drone, "camera").ok(), sizes, velocity: floats(drone, "velocity").ok() })
    }

    fn write(&self, state: &mut serde_json::Value) -> Option<()> {
        let drone = state.get_mut("drone")?.as_object_mut()?;
        let [start, end, camera] = self.sizes;
        drone.insert("position".into(), self.pose.position.map(exact).to_vec().into());
        drone.insert("orientation".into(), self.pose.orientation.map(exact).to_vec().into());
        drone.insert("frame".into(), self.pose.frame.map(exact).to_vec().into());
        if let Some(camera) = self.camera {
            drone.insert("camera".into(), camera.map(exact).to_vec().into());
        }
        drone.insert("scale".into(), exact(self.pose.scale));
        drone.insert("clip".into(), [start, end].map(exact).to_vec().into());
        drone.insert("camera_scale".into(), exact(camera));
        if let Some(velocity) = self.velocity {
            drone.insert("velocity".into(), velocity.map(exact).to_vec().into());
        }
        Some(())
    }

    /// The same in another world's units
    fn placed(mut self, (offset, scale): Placing) -> Moving {
        self.pose.position = [0, 1, 2].map(|k| offset[k] + scale * self.pose.position[k]);
        self.pose.scale *= scale;
        self.sizes = [self.sizes[0] * scale, self.sizes[1] * scale, self.sizes[2]];
        self
    }

    /// A share t of the way from this to another, or past either end on the same course (t under 0, or over 1): the
    /// sizes by the same share of their ratios, the turns the shorter way round, and the position in a straight line
    /// at a speed that grows and shrinks with the drone. A dive's height over the ground then goes as the drone's
    /// size does, as auto scale has it: at an even speed the drone halfway through a tenth of a second that made it
    /// 100 times smaller was 10 times smaller and still half as high, 5 times too far up for its size. With the center of
    /// the map given, that line bent round it (over()).
    fn between(&self, to: &Moving, t: f64, center: Option<V3>) -> Moving {
        let share = |x: f64, y: f64| if x > 0.0 && y > 0.0 { x * (y / x).powf(t) } else { y };
        let mut pose = self.pose.between(&to.pose, t);
        let grown = (to.pose.scale / self.pose.scale).ln();
        let along = if grown.is_finite() && grown.abs() > 1e-9 { (t * grown).exp_m1() / grown.exp_m1() } else { t };
        let (p, q) = (self.pose.position, to.pose.position);
        pose.position = [0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * along);
        let size = self.pose.scale.max(to.pose.scale);
        if let Some(lifted) = center.and_then(|center| Self::over(center, p, q, along, ROUND * size)) {
            pose.position = lifted;
        }
        let camera = self.camera.zip(to.camera).map(|(from, to)| if from == to { to } else { turned(from, to, t) });
        let velocity = self.velocity.zip(to.velocity).map(|(v, w)| [0, 1, 2].map(|k| v[k] + (w[k] - v[k]) * t));
        Moving { pose, camera, sizes: [0, 1, 2].map(|k| share(self.sizes[k], to.sizes[k])), velocity }
    }

    /// The point a share t of the way from p to q on a line bent round a center: as far from it as the same share of the
    /// way from p's distance to q's. A straight line passes under the arc of an orbit about a globe's center by an eighth
    /// of the radius times its angle squared: from one of a log's states to the next, a few loops down, that is far under
    /// the ground. None with p or q nearer the center than so far.
    ///
    /// How far the line is under that is worked out from its length, not from the two distances, which are all but the
    /// same: by Stewart's theorem the line's own distance squared is t's share of the two's squared less
    /// t (1 - t) |q - p|^2. So the height holds to a float's last digits of the way flown, however big the globe.
    fn over(center: V3, p: V3, q: V3, t: f64, far: f64) -> Option<V3> {
        let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let from = |x: V3| [0, 1, 2].map(|k| x[k] - center[k]);
        let line = [0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * t);
        let ((a, b, c), way) = ((from(p), from(q), from(line)), [0, 1, 2].map(|k| q[k] - p[k]));
        let (first, last, now) = (dot(a, a).sqrt(), dot(b, b).sqrt(), dot(c, c).sqrt());
        if !(first.min(last) > far && now > 0.0) {
            return None;
        }
        let higher = dot(way, [0, 1, 2].map(|k| a[k] + b[k])) / (first + last);
        let meant = first + higher * t;
        let lift = t * (1.0 - t) * (dot(way, way) - higher * higher) / (meant + now);
        let lifted = [0, 1, 2].map(|k| line[k] + lift * c[k] / now);
        lifted.iter().all(|x| x.is_finite()).then_some(lifted)
    }
}

/// Which of a flight's kept states (each with its time, in order) is the nearest to a moment, the one before it and the
/// one after it; the one end's three times where there's none before or after
fn about(states: &[(f64, &str)], at: f64) -> Option<(usize, usize, usize)> {
    let after = states.iter().position(|(time, _)| *time > at).unwrap_or(states.len());
    if after == 0 || after == states.len() {
        let end = after.saturating_sub(1);
        return (end < states.len()).then_some((end, end, end));
    }
    let before = after - 1;
    let nearest = if at - states[before].0 < states[after].0 - at { before } else { after };
    Some((nearest, before, after))
}

/// The state of a flight's kept ones nearest to a moment: the one whose world state_between() puts them all into
pub fn nearest_state<'a>(states: &[(f64, &'a str)], at: f64) -> Option<&'a str> {
    about(states, at).map(|(nearest, _, _)| states[nearest].1)
}

/// The flight at a moment (at) between states kept of it (each with its time, in order: a log's, some 9 a second, or
/// two of a link's packets), as a state to follow: on a smooth curve through them, so a flight followed at more
/// pictures a second than it has states moves as evenly as it was flown. The curve passes through every state, with no
/// corner at any (a Catmull-Rom spline, by the pyramid of lines Barry and Goldman build one from: here of
/// Moving::between()): the two states either side of the moment and one more beyond each make it, where they're given.
///
/// Every state is first carried into the world of the one nearest the moment, by place (the first state's world in the
/// second's: Placing; given the seconds from the first to the second too), asked only where the two aren't in one world
/// already: a loop or a recenter between them, which leaves their numbers of different spaces, or a jump of the core's
/// (a wrap, a scene's loop) that moved the drone in its world. The nearest one's everything else is kept (the selection,
/// the readouts), but a floor's color clock, which goes on evenly too. States it can't place, of another map, or unread
/// are left out; with nothing to go between, the nearest as it is.
///
/// center: where the center of the map is in the nearest state's world (nearest_state()), for a map orbit goes round;
/// the curve then goes round it too, so an orbit keeps its height over a globe's ground.
pub fn state_between(
    states: &[(f64, &str)],
    at: f64,
    center: Option<V3>,
    place: &mut dyn FnMut(&serde_json::Value, &serde_json::Value, f64) -> Option<Placing>,
) -> String {
    use serde_json::Value;
    let Some((nearest, before, after)) = about(states, at) else { return String::new() };
    if before == after {
        return states[nearest].1.to_string();
    }
    let mut curve = || -> Option<String> {
        let read = |k: usize| serde_json::from_str::<Value>(states.get(k)?.1).ok();
        let mut state = read(nearest)?;
        // (a state's place on the curve: its time, and what moves of it in the nearest one's world)
        let mut knot = |k: usize| -> Option<(f64, Moving, Value)> {
            let other = read(k)?;
            if ["v", "kind", "map"].iter().any(|key| other.get(key) != state.get(key)) {
                return None;
            }
            // (the core's jumps by the states' counts of them; the first logs' states have none)
            let still = jumps(&state).is_some() && jumps(&other) == jumps(&state);
            let same = still && other.get("world") == state.get("world");
            let placing = if same { ([0.0; 3], 1.0) } else { place(&other, &state, states[nearest].0 - states[k].0)? };
            Some((states[k].0, Moving::read(&other)?.placed(placing), other))
        };
        let (a, b) = (knot(before)?, knot(after)?);
        let first = before.checked_sub(1).and_then(&mut knot);
        let last = knot(after + 1);
        // (on the line through two of a stage's, each with its time, at this moment)
        let line =
            |from: (f64, &Moving), to: (f64, &Moving)| from.1.between(to.1, (at - from.0) / (to.0 - from.0), center);
        let middle = line((a.0, &a.1), (b.0, &b.1));
        let left = first.map_or(middle, |f| line((f.0, &line((f.0, &f.1), (a.0, &a.1))), (b.0, &middle)));
        let right = last.map_or(middle, |l| line((a.0, &middle), (l.0, &line((b.0, &b.1), (l.0, &l.1)))));
        line((a.0, &left), (b.0, &right)).write(&mut state)?;
        let clock = |state: &Value| state.get("look").and_then(|look| float(look, "clock").ok());
        if let (Some(from), Some(to)) = (clock(&a.2), clock(&b.2)) {
            state["look"]["clock"] = exact(from + (to - from) * (at - a.0) / (b.0 - a.0));
        }
        Some(state.to_string())
    };
    curve().unwrap_or_else(|| states[nearest].1.to_string())
}

/// state_between()'s place for a scene's map, whose world never changes and whose jumps move the drone in it: told from
/// the two states, the seconds from the first to the second and the scene's settings. The drone flown on from the first
/// at the two's speeds should be at the second: of the loops that bring its size nearest the second's (and one more or
/// less), each with the wrap that then brings it nearest there, the one that leaves its size and its place the least to
/// have changed. (By its size alone, a drone twice as big in a tenth of a second had looped by 4 or not, as likely; and
/// by its place alone, at 30 meters a second it was over half a wrap of 5 on, and one wrap off.) States whose counts say
/// the drone jumped between them have a loop or a wrap; None with neither there. measure: the selected object, auto
/// scale's and the loops'.
pub fn scene_jump(
    features: &SceneFeatures,
    from: &serde_json::Value,
    to: &serde_json::Value,
    seconds: f64,
    measure: &mut dyn FnMut(V3) -> Option<Target>,
) -> Option<Placing> {
    let read = |state: &serde_json::Value| -> Option<(Pose, V3)> {
        let pose = Moving::read(state)?.pose;
        let velocity: V3 = floats(state.get("drone")?, "velocity").ok()?;
        Some((pose, velocity.map(|x| x * pose.scale)))
    };
    let ((before, began), (after, ended)) = (read(from)?, read(to)?);
    let jumped = jumps(from).zip(jumps(to)).is_some_and(|(before, after)| before != after);
    let target = measure(before.position);
    let about = target.map_or([0.0; 3], |target| target.point(features.auto_scale_mesh));
    // (in the second's space, the first's units scale of its: where the first is flown to, its space's origin at offset)
    let flown = |(offset, scale): Placing| {
        [0, 1, 2]
            .map(|k| offset[k] + scale * (before.position[k] + 0.5 * seconds * began[k]) + 0.5 * seconds * ended[k])
    };
    let far = |a: V3, b: V3| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    let looping = features.looping().filter(|_| target.is_some());
    let nearest = looping.map_or(0.0, |factor| ((after.scale / before.scale).ln() / factor.ln()).round());
    let mut best: Option<(f64, Placing)> = None;
    for loops in [nearest - 1.0, nearest, nearest + 1.0] {
        if !loops.is_finite() || (looping.is_none() && loops != 0.0) {
            continue;
        }
        let scale = looping.map_or(1.0, |factor| factor.powf(loops));
        let mut placing = (about.map(|x| x * (1.0 - scale)), scale);
        let wrap = features.wrap.get().map_or([0.0; 3], |wrap| wrap.between(flown(placing), after.position));
        placing.0 = [0, 1, 2].map(|k| placing.0[k] + wrap[k]);
        if jumped && loops == 0.0 && wrap == [0.0; 3] {
            continue;
        }
        let missed = far(flown(placing), after.position) / far(after.position, about);
        let changed = (after.scale / (scale * before.scale)).ln().abs() + missed;
        if best.is_none_or(|(least, _)| changed < least) {
            best = Some((changed, placing));
        }
    }
    let (_, (mut offset, scale)) = best?;
    // (a loop about the nearest of a surface is about where that was as it looped, unknown between the two: by how the
    // drone flew, then)
    if scale != 1.0 && !target.is_some_and(|target| target.fixed(features.auto_scale_mesh)) {
        let there = flown((offset, scale));
        offset = [0, 1, 2].map(|k| offset[k] + after.position[k] - there[k]);
    }
    Some((offset, scale))
}

/// How many times a flight state's drone has been jumped by the core (a wrap, a scene's loop), None in the first logs'
fn jumps(state: &serde_json::Value) -> Option<u64> {
    state.get("drone")?.get("jumps")?.as_u64()
}

/// A flight state a share t of the way from one (a) to the next (b), for a spectator's picture between two that came
/// (the pilot's frames and the spectator's don't fall together: shown as they come, a 72-a-second flight on a
/// 60-a-second screen stutters): state_between() the two. Two states of different worlds (a loop or a recenter
/// between them: their numbers aren't of one space), maps or kinds, or with a jump of the core's between them (a wrap,
/// a scene's loop: halfway through a loop of 64 the camera was 32 times as far and 8 times as big, a frame's view four
/// times zoomed out, at most of a scene map's loops on a spectator's screen), give the nearer as it is.
pub fn blend_states(a: &str, b: &str, t: f64) -> String {
    state_between(&[(0.0, a), (1.0, b)], t, None, &mut |_, _, _| None)
}
