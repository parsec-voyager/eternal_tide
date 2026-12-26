//! The Godot host's side of the drone (eternal_return_flight::drone: the drone as the core flies it, shared with
//! Blender's add-on): Godot's axes and Basis, its clock for the readouts, the HUD's dictionary, and the gdext class.

use crate::map::Flight;
use eternal_return_core::rates::FlightMode;
use eternal_return_engine::chart::V3;
pub use eternal_return_flight::drone::*;
use godot::prelude::*;

/// What the Godot host adds to the drone: its camera as a Basis in Godot's axes, and the readouts with Godot's clock
pub trait GodotDrone {
    fn camera_basis(&self) -> Basis;
    fn readouts(&self, flight: &Flight) -> String;
    fn readouts_over(&self, flight: &Flight, altitude: Option<f64>) -> String;
}

impl GodotDrone for Drone {
    /// The camera's rotation (shown) in Godot's axes: the drone's, then the camera's own on it
    fn camera_basis(&self) -> Basis {
        let r = self.camera_rotation();
        let column = |j: usize| godot_axes([r[0][j], r[1][j], r[2][j]]);
        Basis::from_cols(column(0), column(1), column(2))
    }

    fn readouts(&self, flight: &Flight) -> String {
        self.readouts_with(flight, &clock)
    }

    fn readouts_over(&self, flight: &Flight, altitude: Option<f64>) -> String {
        self.readouts_over_with(flight, altitude, &clock)
    }
}

/// A vector of the map's or Blender's axes (z up) in Godot's (y up): (x, z, -y)
pub fn godot_axes(v: V3) -> Vector3 {
    Vector3::new(v[0] as f32, v[2] as f32, -v[1] as f32)
}

/// A vector of Godot's axes in the map's or Blender's: (x, -z, y)
pub fn map_axes(v: Vector3) -> V3 {
    [v.x as f64, -v.z as f64, v.y as f64]
}

/// The keyboard's overrides as the fly script hands them (a control's name to its effect)
pub fn overrides(keys: &godot::prelude::VarDictionary) -> std::collections::BTreeMap<String, f64> {
    use godot::prelude::GString;
    keys.iter_shared()
        .filter_map(|(k, v)| Some((k.try_to::<GString>().ok()?.to_string(), v.try_to::<f64>().ok()?)))
        .collect()
}

/// This machine's date and time, local, as YYYY-MM-DD Www HH:MM:SS, the day of the week (Wed) between the date and the
/// time (Godot's Time: the system's clock and zone; its weekday counts from Sunday = 0)
fn clock() -> String {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let now = godot::classes::Time::singleton().get_datetime_dict_from_system_ex().utc(false).done();
    let part = |key: &str| now.get(key).and_then(|v| v.try_to::<i64>().ok()).unwrap_or(0);
    format!(
        "{:04}-{:02}-{:02} {} {:02}:{:02}:{:02}",
        part("year"),
        part("month"),
        part("day"),
        DAYS[part("weekday").rem_euclid(7) as usize],
        part("hour"),
        part("minute"),
        part("second")
    )
}

/// The HUD's settings for main.gd's hud.gd: its switches, the velocity marker's, and each gimbal axis's (0-3)
/// deadzone band (the stick positions the deadzone of the control on that axis takes in, low to high, NaN for none:
/// the add-on's hud.deadzone_band())
pub fn hud_dictionary(
    flight: &Flight,
    features: &crate::map::Features,
    drone: &Drone,
) -> godot::prelude::VarDictionary {
    use godot::prelude::{Array, ToGodot, Variant, Vector2};
    let mut out = godot::prelude::VarDictionary::new();
    let h = flight.hud;
    out.set("ring", h.ring);
    out.set("crosshairs", h.crosshairs);
    out.set("gimbals", h.gimbals);
    out.set("gimbal_values", h.gimbal_values);
    out.set("deadzones", h.deadzones);
    out.set("translucent", h.translucent);
    out.set("orbit_pivot", h.orbit_pivot);
    out.set("velocity", features.velocity);
    let mut bands: Array<Variant> = Array::new();
    for axis in 0..4 {
        let band = deadzone_band(flight, axis).unwrap_or((f64::NAN, f64::NAN));
        bands.push(&Vector2::new(band.0 as f32, band.1 as f32).to_variant());
    }
    out.set("bands", &bands);
    // Orbit's pivot from the camera (Godot's axes, world units; zero with orbit off or nothing selected): held within
    // FAR, the way to it kept
    let pivot = drone.pivot_from_camera().map_or(godot::prelude::Vector3::ZERO, |v| {
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let k = if length > FAR { FAR / length } else { 1.0 };
        godot_axes([k * v[0], k * v[1], k * v[2]])
    });
    out.set("pivot", pivot);
    out
}

/// The deadzone band of the control on controller axis `axis` (the add-on's hud.deadzone_band()): about the center,
/// or for a one-way control on its whole stick (a throttle not centered, outside 3D) at its resting end
fn deadzone_band(flight: &Flight, axis: i64) -> Option<(f64, f64)> {
    let s = &flight.settings;
    let three_d = s.mode == FlightMode::ThreeD;
    let sticks = [
        (flight.axes[0], s.deadzone.throttle, s.invert.throttle, !s.throttle_centered && !three_d),
        (flight.axes[1], s.deadzone.yaw, s.invert.yaw, false),
        (flight.axes[2], s.deadzone.pitch, s.invert.pitch, false),
        (flight.axes[3], s.deadzone.roll, s.invert.roll, false),
    ];
    // The add-on's order of controls: the sticks, then the rest (the click among them)
    let found = sticks
        .iter()
        .find(|(a, ..)| *a == Some(axis))
        .map(|&(_, d, i, w)| (d, i, w))
        .or_else(|| {
            flight
                .controls
                .iter()
                .find(|(_, c)| c.axis == Some(axis))
                .map(|(_, c)| (c.deadzone, c.invert, c.one_way && !c.centered))
        })
        .or_else(|| {
            (flight.click == Some(axis)).then_some((flight.click_deadzone, flight.click_invert, !flight.click_centered))
        });
    let (deadzone, invert, whole_stick) = found?;
    let deadzone = deadzone.min(1.0);
    if deadzone <= 0.0 {
        return None;
    }
    if whole_stick {
        let edge = 2.0 * deadzone - 1.0;
        return Some(if invert { (-edge, 1.0) } else { (-1.0, edge) });
    }
    Some((-deadzone, deadzone))
}

/// For link.gd, `ErFlight.blend(a, b, t)`, and for fly.gd's replay, `ErFlight.whole(states, at)`
#[derive(GodotClass)]
#[class(base = Object, no_init)]
pub struct ErFlight {}

#[godot_api]
impl ErFlight {
    /// blend_states(): the flight state a share t of the way from a to b
    #[func]
    fn blend(a: GString, b: GString, t: f64) -> GString {
        GString::from(blend_states(&a.to_string(), &b.to_string(), t.max(0.0)).as_str())
    }

    /// The state at a place in a flight's log as flight_state() told it (rooms::told::whole()); one that can't be made
    /// whole as it stands there, which follow() then says is wrong
    #[func]
    fn whole(states: PackedStringArray, at: i64) -> GString {
        let text = |k: usize| states.get(k).unwrap_or_default().to_string();
        crate::rooms::told::whole(at.max(0) as usize, text)
            .map_or_else(|_| states.get(at.max(0) as usize).unwrap_or_default(), |state| GString::from(state.as_str()))
    }
}

/// A map loaded again from its file while it's flown (reload.gd): what the new node asks of the one it takes the flight
/// over from (flight_funcs!'s follow_map())
pub trait Reloaded {
    /// Whether the map's file was read
    fn is_loaded(&self) -> bool;
    /// The map's name, as its file has it
    fn map_name(&self) -> &str;
    /// The flight of the node before (its flight_state()) as this map is to take it, where the file's change means more
    /// than another look: Err where the drone can't be where it was
    fn carried(&mut self, _from: &Self, state: serde_json::Value) -> Result<serde_json::Value, String> {
        Ok(state)
    }
}

/// The name a map's node keeps under what's wrong with its file (refused())
pub const PROBLEM: &str = "problem";

/// A map's file that can't be flown: why, in the log, and kept on its node for the game to say on the screen
/// (flight_funcs!'s problem())
pub fn refused(node: &mut Gd<Node3D>, class: &str, error: &str) {
    godot_error!("{class}: {error}");
    node.set_meta(PROBLEM, &error.to_variant());
}

/// The flight #[func]s every map class has alike (ErSurfaceMap, ErSphere, ErEarth, ErMandelbrot, ErScene),
/// written once as a second #[godot_api] block of the class's: each class has a `live` (map::Live), a `drone` and a
/// `host_clip_start`, a follow_state(), a placing(), and GodotDrone and godot's prelude in scope where it's called. (Six
/// copies of each had been edited one by one: the code review of 16 December 2026.) $center is where the map's center is
/// in a flight state's world, for a class whose maps have one that orbit goes round.
macro_rules! flight_funcs {
    ($class:ty) => {
        crate::drone::flight_funcs!($class, |_: &mut $class, _: &serde_json::Value| None);
    };
    ($class:ty, $center:expr) => {
        #[godot_api(secondary)]
        impl $class {
            /// The controller's controls held while the panel has it (fly.gd: on as it takes the radio, off as it
            /// gives it back): the drone flies on by the flight sticks as they were then, by the settings then, every
            /// feature control at rest, and changes made meanwhile apply to the controls once they're given back
            /// (Drone::hold_controls())
            #[func]
            fn hold_controls(&mut self, on: bool) {
                self.drone.hold_controls(on);
            }

            /// The map made to follow a pilot's flight state (flight_state()'s, the pilot's each frame): "" if it's
            /// taken, else what's wrong with it (the class's follow_state())
            #[func]
            fn follow(&mut self, state: GString) -> GString {
                GString::from(self.follow_state(&state.to_string()).err().unwrap_or_default().as_str())
            }

            /// The flight at a moment between states kept of it (flight_state()'s), each with its time, in order: a
            /// state to follow(), on a smooth curve through the two either side of the moment and one more beyond each,
            /// through whatever loops and recenters are between them (state_between(), the worlds placed by the class's
            /// placing())
            #[func]
            fn flight_between(&mut self, times: PackedFloat64Array, states: PackedStringArray, at: f64) -> GString {
                let texts: Vec<String> = states.as_slice().iter().map(|state| state.to_string()).collect();
                let states: Vec<(f64, &str)> =
                    times.as_slice().iter().copied().zip(texts.iter().map(String::as_str)).collect();
                let center = $crate::drone::nearest_state(&states, at)
                    .and_then(|state| serde_json::from_str(state).ok())
                    .and_then(|state| $center(self, &state));
                let mut place =
                    |from: &serde_json::Value, to: &serde_json::Value, seconds: f64| self.placing(from, to, seconds);
                GString::from($crate::drone::state_between(&states, at, center, &mut place).as_str())
            }

            /// Whether the map's file was read (one that can't be leaves a node with nothing in it, or part of it)
            #[func]
            fn loaded(&self) -> bool {
                $crate::drone::Reloaded::is_loaded(self) && !self.base().has_meta($crate::drone::PROBLEM)
            }

            /// Why the map's file can't be flown, for the screen (notice.gd), "" for one that can
            #[func]
            fn problem(&self) -> GString {
                let kept = self.base().get_meta_ex($crate::drone::PROBLEM).default(&GString::new().to_variant()).done();
                kept.try_to().unwrap_or_default()
            }

            /// This map's file loaded again: the flight of the node it was followed, as a pilot's is (follow()), by this
            /// map's own settings, whatever the file changed: "" if it's taken, else why the drone can't be where it was.
            /// take_flight() then flies on from there.
            #[func]
            fn follow_map(&mut self, from: Gd<$class>) -> GString {
                use $crate::drone::Reloaded;
                let from = from.bind();
                let taken = serde_json::from_str(&from.flight_state().to_string())
                    .map_err(|e| format!("the flight before unread: {e}"))
                    .and_then(|mut state: serde_json::Value| {
                        // (the map may have another name now)
                        state["map"] = self.map_name().into();
                        self.carried(&from, state)
                    })
                    .and_then(|state| self.follow_state(&state.to_string()));
                if taken.is_ok() {
                    self.drone.resume(&from.drone);
                }
                GString::from(taken.err().unwrap_or_default().as_str())
            }

            /// A followed flight flown on from here, the drone this map's to fly again from the pose and velocity
            /// followed last (a map loaded again, reload.gd's; a test's, fly.gd's --replay-fly). What its features measured
            /// in the last step starts over (a followed drone's are held; what they kept of the whole flight is
            /// follow_map()'s to give): a step at rest first has them measure from here, as the pilot's had from
            /// the step before, or the first step at the pilot's speed would be made whole, no nearer the surface than
            /// its share and never stopped at it (approach_share(), stop_at_surface(): from the last step's measure)
            #[func]
            fn take_flight(&mut self) {
                self.following = false;
                let velocity = self.drone.velocity();
                self.drone.set_velocity([0.0; 3]);
                self.fly_frame(&[], &std::collections::BTreeMap::new(), eternal_return_core::features::STEP);
                self.drone.set_velocity(velocity);
                self.drone.owe_step();
            }

            /// A followed drone's features as a flight's first step finds them, before take_flight(): this map's own
            /// flight begun again where it began (the start menu's, menu.gd; Drone::start_over())
            #[func]
            fn start_over(&mut self) {
                self.drone.start_over();
            }

            /// The controller axis a control is mapped to (a flight stick or a feature control), -1 for none
            #[func]
            fn stick_axis(&self, stick: GString) -> i64 {
                let Ok(f) = self.live.flight.as_ref() else { return -1 };
                let name = stick.to_string();
                $crate::util::stick_index(&name)
                    .and_then(|i| f.axes[i])
                    .or_else(|| f.controls.iter().find(|(n, _)| *n == name).and_then(|(_, c)| c.axis))
                    .unwrap_or(-1)
            }

            /// The camera's horizontal field of view (degrees: the scene's lens), 0 if the map has none
            #[func]
            fn fov(&self) -> f64 {
                self.live.flight.as_ref().ok().and_then(|f| f.fov).unwrap_or(0.0)
            }

            /// The click read from its axis's raw position (-1 to 1) as the scene converts it: pressed past half
            #[func]
            fn click_pressed(&self, raw: f64) -> bool {
                let Ok(f) = self.live.flight.as_ref() else { return false };
                eternal_return_core::features::control_position(
                    raw,
                    f.click_invert,
                    true,
                    f.click_centered,
                    f.click_deadzone,
                ) > 0.5
            }

            /// The click's controller axis, -1 for none
            #[func]
            fn click_axis(&self) -> i64 {
                self.live.flight.as_ref().ok().and_then(|f| f.click).unwrap_or(-1)
            }

            /// Whether the map came with a flight to fly (the scene's sticks and physics)
            #[func]
            fn has_flight(&self) -> bool {
                self.live.flight.is_ok()
            }

            /// The flight's settings as they are now (JSON: the scene's settings groups, by the add-on's names; ""
            /// for none)
            #[func]
            fn settings_json(&self) -> GString {
                GString::from(
                    if self.live.settings.is_null() { String::new() } else { self.live.settings.to_string() }.as_str(),
                )
            }

            /// The map's own settings, as exported (JSON, as settings_json()): what "reset to the map's defaults" goes
            /// back to
            #[func]
            fn defaults_json(&self) -> GString {
                GString::from(self.live.defaults().map(|d| d.to_string()).unwrap_or_default().as_str())
            }

            /// A setting of control_settings that selecting something, or letting go of it, leaves as it is, whatever
            /// the scaling config it applies says (map::Live::keep())
            #[func]
            fn keep_setting(&mut self, prop: GString) {
                self.live.keep(&prop.to_string());
            }

            /// The HUD's settings (drone::hud_dictionary())
            #[func]
            fn hud(&self) -> VarDictionary {
                self.live
                    .flight
                    .as_ref()
                    .map(|f| $crate::drone::hud_dictionary(f, &f.features, &self.drone))
                    .unwrap_or_default()
            }

            /// The drone's velocity (Godot's axes, drone meters a second): the HUD's velocity marker
            #[func]
            fn velocity(&self) -> Vector3 {
                $crate::drone::godot_axes(self.drone.velocity())
            }

            /// How hard the drone is thrusting, a share of the most, -1 to 1 (under 0: backward): what sound.gd's
            /// Drone Sound follows
            #[func]
            fn throttle(&self) -> f64 {
                self.drone.throttle()
            }

            /// The camera's rotation (Godot's axes): the drone's, then the camera's own on it
            #[func]
            fn camera_basis(&self) -> Basis {
                self.drone.camera_basis()
            }

            /// The drone's size: map units a drone meter (its shown pose's scale), what a VR host's world scale follows
            /// so a real meter of head movement is a meter of the drone's
            #[func]
            fn drone_scale(&self) -> f64 {
                self.drone.shown().scale
            }

            /// The view's size: world units a meter of the viewer's (the drone's times its camera's own, the Camera
            /// control's): the host draws the map at one over it
            #[func]
            fn view_scale(&self) -> f64 {
                self.drone.view_scale()
            }

            /// The camera's clip start at the pose shown (world units)
            #[func]
            fn clip_start(&self) -> f64 {
                self.drone.shown_clip().0
            }

            /// The camera's clip end at the pose shown (world units)
            #[func]
            fn clip_end(&self) -> f64 {
                self.drone.shown_clip().1
            }

            /// The host's clip start (drone meters, Godot's own: main.gd's Clip Start), in place of the scene's: its
            /// Clip Start (Bounded's lower bound) and the clip start now and whenever the drone starts over; the clip
            /// end as it is
            #[func]
            fn set_clip_start(&mut self, drone_meters: f64) {
                self.host_clip_start = (drone_meters > 0.0).then_some(drone_meters);
                self.drone.set_host_clip_start(self.host_clip_start);
            }
        }
    };
}
pub(crate) use flight_funcs;
