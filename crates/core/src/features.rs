//! The drone's flight features (the add-on's flight.py FlightFeatures): what the brake, auto scale, the scale and zoom
//! controls, lens clip, stop at surface, tidal lock, gravity, orbit, wrap and loop do to the drone, in the add-on's
//! order, applied to the drone's pose (where its camera is, which way it and its physics' frame are turned, how big it
//! is) in f64; and the HUD's readouts (the add-on's odometer.py: Altitude, Speed, Scale and Scale Speed in the world's
//! meters, jumps left out). Each feature reads what the one before left and the host writes the pose once a frame: one
//! rounding into a float32 host, the camera read off the pose, not worked out again.
//!
//! The physics steps in fixed STEPs (the add-on's 0.01 s tick) whatever the host's frame rate, so the drone flies the
//! same on a 60 Hz screen and a 120 Hz headset; the host shows the pose between the last two steps (shown()). Each step
//! measures the selected object once (Surroundings::measure(), after the physics moved the drone) and carries that
//! through its own moves, which scale about the camera or the pivot or turn about the pivot, and so change it in known
//! ways; only a zoom toward a surface (the Mesh setting), a wrap or a loop measures again. The physics flies in its own
//! frame, as the add-on's flies in the Drone object's space: tidal lock and orbit turn the frame, so the drone's
//! velocity and the way auto leveling levels turn with it. The scale limits are settings, held wherever they're finite
//! (the add-on's scale() and fit_scale_range()), looped at where the scene loops: a float64 host needs none, except
//! where a self-similar scene loops at them; a float32 host (Blender's) needs them held, looping or not, or its drone's
//! matrix rounds to a scale of 0 (the flight crate's Live::set_hold_limits() passes them on for it).

use crate::ahead::{Step, feel};
use crate::physics::{
    Commands, DroneParams, DroneState, Quat, Vec3, quat_from_euler_xyz, quat_multiply, rotation_matrix, step,
};

/// The fixed step (s): the add-on's tick
pub const STEP: f64 = 0.01;
/// At most this long a frame is stepped (s): a long gap (the computer asleep) isn't flown as one huge stretch
pub const MOST_FRAME: f64 = 0.1;
/// Lens clip (Bounded) keeps the clip start this share short of what auto scale measures to
const BOUNDED_BUFFER: f64 = 0.01;
/// With auto scale, a step's move carries the drone at most this share of the way to what auto scale measures to (as
/// stop at surface takes a step through it back to halfway): approach_share()
pub const MOST_APPROACH: f64 = 0.5;
/// Nearer than this (drone meters) to what auto scale measures to as it's selected, the drone is on it: how near is
/// only the rounding of a host's nearest point (Blender's is a float32's), or how near its floor lets it
pub const ON_SURFACE: f64 = 1e-3;
/// How far off auto scale starts for a drone on what it measures to (drone meters: about what the camera of a drone
/// standing on the ground is over it): it keeps its size out to there (auto_scale())
pub const LEAST_START: f64 = 0.1;
/// The least share of the drone's lengths from a surface a zoom held toward it leaves auto scale to keep, unless the
/// drone is nearer than that itself
const LEAST_ZOOMED: f64 = 0.25;
/// How far off (units, a drone's scale about 1) a map's center may be for zoom and orbit to go about it (Target::pivot()):
/// turned about a point this far, float64 still holds the drone's height to a ten-thousandth of a unit. Past it (a map
/// over 2^40 units deep) more and more of the height goes in the rounding, all of it some 14 levels on.
const PIVOT_REACH: f64 = 1e12;
/// The brake thickens the air up to this density (kg/m^3)
pub const MAX_DRAG: f64 = 33_000_000.0;
/// Tidal lock turns the drone by at most this much a step (rad): a bigger change of direction is a jump (the drone
/// flew through the object's center), not flight around it
pub const TIDAL_LOCK_MOST: f64 = std::f64::consts::FRAC_PI_2;
/// The readouts are measured over this many steps (0.1 s: the add-on's 6 frames at 60 fps)
pub const READ_STEPS: u32 = 10;

/// A drone too big for its place (Surroundings::close()), with auto scale off, stops this share of that far short of
/// what it flies into, or of how far it is from there to what's across from it, where that's less: in a room far smaller
/// than the drone it still goes from wall to wall. And as near as what's beside it there: in a passage it goes to its
/// end. It's how near it comes, not how far it's kept off: what it flies past may be nearer
const BUMP_OFF: f64 = 0.05;
/// What it flies into rubs it by this share of the speed into it that it loses: straighter on than 45 degrees it stops
/// there, else it goes on along it. (With no rub, pushed at a fractal's wall it slid to the wall's holes, into one, and so
/// on into ever smaller ones, and off a globe it's far bigger than)
const BUMP_RUB: f64 = 1.0;
/// The most surfaces a step is turned along (a wall, then the corner it meets there, then the floor): Features::bump()
const BUMPS: usize = 4;
/// A drone too big for its place doesn't go on into one narrower than this share of that far, nor, grown in one that is,
/// into one much narrower still (Features::stay_out()), and in no case nearer a surface than the other: from there on its
/// place has too few digits to move it by. (Pushed this way and that among a fractal's walls it finds ever smaller holes.)
const NARROWEST: f64 = 1e-2;
const NEAREST: f64 = 1e-6;
/// A drone selected between two surfaces nearer each other than this share of that far is in a crack of what it had let go
/// of, and flies out of it as from inside it (Features::inside())
const CRACK: f64 = 0.1;
/// A drone too big for its place that's stopped for so many steps, going this way and that, and hasn't come as far as it's
/// too big within (Surroundings::close()) all the while, is shut in, and flies out as from inside (Features::shut_in())
const SHUT_IN: u32 = 60;
/// The most steps the way into a place too narrow is looked along in, and the least of one (of how narrow it may be)
const NARROWING: usize = 32;
const NARROWING_BY: f64 = 0.1;
/// With auto scale, what the drone nears is still that a step later within this many times as far (Features::near())
const STILL_AHEAD: f64 = 1.5;
/// Which way a surface that's met faces is told from this share of the way to it
const BUMP_TOLD: f64 = 0.99;
/// How near the distance a drone is too big for its place at counts as it: auto scale has it there to rounding
const CLOSE_SAME: f64 = 1e-9;

/// Side Smoothing where nothing says (Settings::auto_scale_side_smoothing: heights)
pub const SIDE_SMOOTHING: f64 = 12.0;
/// With Ahead First, what's beside the drone comes no nearer than so many of its clip starts (or than it's too big for its
/// place at, and this share more: Surroundings::close()), or than auto scale would have it where that's nearer: nearer
/// than that it's as quick for it as for what's ahead
const BESIDE: f64 = 2.0;
const BESIDE_CLOSE: f64 = 1.05;
/// Ahead First switched off, the drone is as big as auto scale would have it again within so many heights flown (e-fold:
/// ahead.rs), and then, this near it, all of the way
const PAID_IN: f64 = 1.0;
const PAID: f64 = 1e-3;

/// The drone's pose: where its camera is (world or map units), the drone's orientation (the physics', in the world's
/// axes), the physics' frame (the add-on's Drone object's rotation: auto leveling levels to its Z, gravity pulls along
/// it with nothing selected; tidal lock and orbit turn it), and its scale (world units a drone meter)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub position: Vec3,
    pub orientation: Quat,
    pub frame: Quat,
    pub scale: f64,
}

/// The turn a share t of the way from one to another, the shorter way round
pub fn turned(from: Quat, mut to: Quat, t: f64) -> Quat {
    if from[0] * to[0] + from[1] * to[1] + from[2] * to[2] + from[3] * to[3] < 0.0 {
        to = to.map(|x| -x);
    }
    let q = [0, 1, 2, 3].map(|k| from[k] + (to[k] - from[k]) * t);
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    q.map(|x| x / n)
}

impl Pose {
    /// The pose a share t of the way from this one to another: positions in a straight line, the scale by the same
    /// share of its ratio, the turn the shorter way round
    pub fn between(&self, to: &Pose, t: f64) -> Pose {
        let p = |k: usize| self.position[k] + (to.position[k] - self.position[k]) * t;
        let scale =
            if self.scale > 0.0 && to.scale > 0.0 { self.scale * (to.scale / self.scale).powf(t) } else { to.scale };
        Pose {
            position: [p(0), p(1), p(2)],
            orientation: turned(self.orientation, to.orientation, t),
            frame: turned(self.frame, to.frame, t),
            scale,
        }
    }
}

/// A frame's controls: the flight's commands (the rates' sticks_to_commands()), the scale, zoom and lens clip
/// controls' factors a second and the brake's (each 1 at rest: convert_control()), and the orbit switch (0 to 1:
/// control_position(); past 0, the sticks' turns turn the drone about the selected object too)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Controls {
    pub commands: Commands,
    pub scale: f64,
    pub zoom: f64,
    pub lens_clip: f64,
    pub brake: f64,
    pub orbit: f64,
}

/// Split Axes: measured along the chosen axes only (of the world's, turned by rotation): to the line (two axes) or
/// plane (one axis) through the point measured to
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplitAxes {
    pub axes: [bool; 3],
    pub rotation: Quat,
}

/// The axes orbit turns about: the drone camera's, the selected object's, or the world's
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrbitAxes {
    Drone,
    Selected,
    World,
}

/// Wrap: the camera kept within each range (None: that axis doesn't wrap) along the world's axes turned by rotation,
/// measured from pivot (None: the selected object's origin, or with nothing selected the world's), by jumps of whole
/// ranges
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wrap {
    pub ranges: [Option<(f64, f64)>; 3],
    pub rotation: Quat,
    pub pivot: Option<Vec3>,
}

/// The scene's settings for the features:
/// - auto scale on, with its Mesh setting (to the selected object's surface, not its origin) and Split Axes; Bounded
///   (the scale control grows the drone, and lens clip pushes the clip start, only as far as what auto scale measures
///   to allows); the default clip start (drone meters: the lower bound); whether scaling and zooming scale the clip
///   planes too; Auto Brake and its factor
/// - the drone's scale's limits (0 and infinity for none: a float64 host's, unless the scene loops; finite ones are
///   always held, whatever's selected, so a float32 host gives its own here, the scene looping or not) and the loop's
///   factor (None: no loop, held at the limits), and whether a loop goes deeper into the world (a self-similar map's:
///   relabels its meters) or only jumps the drone (a plain mesh's)
/// - tidal lock, with its own Mesh setting and Split Axes; gravity's Mesh setting; the axes orbit turns about, the
///   camera's rotation on the drone and its tilt (past 45 degrees, orbit's yaw turns about the view)
/// - wrap; the meters a world unit is (log2: the scene's unit scale)
/// - the physics, and gravity: its strength (negative pulls toward the selected object, or down the frame's Z)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub auto_scale: bool,
    pub auto_scale_mesh: bool,
    /// Auto scale's Max Distance (world units where the object was selected: loops and the host's rescales carry it;
    /// 0 for none): past it, the distance auto scale keeps the drone in step with is held at it
    pub auto_scale_max_distance: f64,
    /// Max Distance From the Start: the cap is the distance auto scale first measured in the flight (where the drone
    /// started), carried as the world is relabeled and kept when another object is selected, in place of the number
    pub auto_scale_max_at_start: bool,
    /// Ahead First: what the drone flies straight at changes its size at once, what's beside it slowly, over so many heights
    /// flown (a height: as far off as auto scale would have a drone of its size): ahead.rs
    pub auto_scale_ahead_first: bool,
    pub auto_scale_side_smoothing: f64,
    pub auto_scale_axes: Option<SplitAxes>,
    pub bounded: bool,
    pub default_clip_start: f64,
    pub scale_lens_clip: bool,
    pub scale_lens_clip_zoom: bool,
    /// The camera scaled with the drone by the scale control, and by zoom (the add-on's Scale Camera). Off, its own size
    /// takes the drone's change back (Frame::camera), so it stays the size it was in the world
    pub scale_camera: bool,
    pub scale_camera_zoom: bool,
    pub auto_brake: bool,
    pub brake_factor: f64,
    pub min_scale: f64,
    pub max_scale: f64,
    pub loop_factor: Option<f64>,
    pub loops_go_deeper: bool,
    pub tidal_lock: bool,
    pub tidal_lock_mesh: bool,
    pub tidal_lock_axes: Option<SplitAxes>,
    pub gravity_mesh: bool,
    pub orbit_axes: OrbitAxes,
    pub camera: Quat,
    pub camera_tilt: f64,
    pub wrap: Option<Wrap>,
    pub unit_log2: f64,
    pub physics: DroneParams,
    pub gravity: f64,
}

/// The selected object to the drone, as the host measures it: its origin (what zoom and orbit scale and turn the drone
/// about, pivot(), and what auto scale, tidal lock and gravity measure to without their Mesh settings), the nearest point of its
/// surface (with their Mesh settings) if the host has one, whether it's always measured to its surface (a surface map:
/// its origin is its center), its rotation (orbit about its axes) and which selection it is (another starts auto
/// scale over)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub origin: Vec3,
    pub nearest: Option<Vec3>,
    pub surface_only: bool,
    pub rotation: Quat,
    pub selection: u64,
}

/// What the drone flies through, as the host knows it
pub trait Surroundings {
    /// The selected object measured from p (None: nothing selected)
    fn measure(&mut self, p: Vec3) -> Option<Target>;

    /// measure() from a place the drone isn't at (Ahead First's look along its way), for a host that keeps something of where
    /// it measured from last
    fn look(&mut self, p: Vec3) -> Option<Target> {
        self.measure(p)
    }

    /// Whether the straight move from a to b crosses the selected object's surface (stop at surface, with the Mesh
    /// setting or on a surface map): the signed distances of a and b from it if so
    fn crossing(&mut self, _a: Vec3, _b: Vec3) -> Option<(f64, f64)> {
        None
    }

    /// The host's own floor, selected or not: the nearest surface to p and how near the drone may come to it (a
    /// float32 host can't draw a face nearer than a share of its object's size); None for none
    fn floor(&mut self, _p: Vec3) -> Option<(Vec3, f64)> {
        None
    }

    /// On a map whose camera is made to fit where the drone is (the host's: the near plane never cuts the surface):
    /// how near the selected object's surface the drone is too big for its place, in its own meters. Nearer, it's a
    /// point of the size it has: auto scale leaves it that (Features::least) but for what it flies at, which it gets
    /// smaller to near (Features::near()), and with auto scale off is stopped by (Features::bump()). None: auto scale and
    /// stop at surface go on however near it is.
    fn close(&self) -> Option<f64> {
        None
    }
}

/// A measure alone (no surface to cross)
impl<F: FnMut(Vec3) -> Option<Target>> Surroundings for F {
    fn measure(&mut self, p: Vec3) -> Option<Target> {
        self(p)
    }
}

/// What a frame did: how many steps it flew, the last step's distance to what auto scale measures to, and how many
/// times its own size the camera on the drone is to be now (1 with Scale Camera on: Settings::scale_camera)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub steps: u32,
    pub distance: Option<f64>,
    pub camera: f64,
}

/// What a step's physics was given (Features::flown), in the frame's axes: the commands (the turns 0 while orbiting),
/// the parameters (gravity's pull and the brake's air among them) and the share of its move that was made
/// (approach_share()). A host that records the flight's inputs keeps these.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flown {
    pub commands: Commands,
    pub params: DroneParams,
    pub share: f64,
}

/// The HUD's readouts (the add-on's hud.set_readings()), as log10s: the altitude in meters (None at 0; below: under
/// the world's Z = 0, with nothing selected), the speed in meters a second (None standing still), the drone's true
/// scale and its change a second
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Readings {
    pub altitude: Option<f64>,
    pub below: bool,
    pub speed: Option<f64>,
    pub scale: f64,
    pub scale_speed: f64,
}

/// The path the drone flies, jumps left out, read every READ_STEPS steps
#[derive(Debug, Clone, Default)]
struct Odometer {
    /// Where the path was last added up to
    last: Option<Vec3>,
    /// The path since the window started, in meters times 2^-reference (the units of a window are a few loops apart at
    /// most, so it stays in range at any depth), and the unit the last stretch was in
    path: f64,
    reference: f64,
    unit: f64,
    /// The true scale (log2) when the window started, jumps' changes left out, and the steps since
    start_scale: f64,
    steps: u32,
}

impl Odometer {
    /// The first window, from p, a unit 2^unit meters, the true scale (log2) scale
    fn start(&mut self, p: Vec3, unit: f64, scale: f64) {
        (self.last, self.reference, self.unit, self.start_scale) = (Some(p), unit, unit, scale);
    }

    fn add(&mut self, p: Vec3) {
        if let Some(last) = self.last {
            self.path += length(sub(p, last)) * (self.unit - self.reference).exp2();
        }
        self.last = Some(p);
    }

    /// A jump from before to after (a wrap, a loop): the flight up to it counts, the move doesn't, nor the true
    /// scale's change (scale_change, log2)
    fn jump(&mut self, before: Vec3, after: Vec3, unit: f64, scale_change: f64) {
        self.add(before);
        self.last = Some(after);
        self.unit = unit;
        self.start_scale += scale_change;
    }

    /// The end of a step at p: once READ_STEPS have gone by, (log10 of the speed in meters a second, or None; the true
    /// scale's change a second as a log10)
    fn read(&mut self, p: Vec3, unit: f64, scale: f64) -> Option<(Option<f64>, f64)> {
        self.add(p);
        self.unit = unit;
        self.steps += 1;
        if self.steps < READ_STEPS {
            return None;
        }
        let seconds = self.steps as f64 * STEP;
        let log2 = std::f64::consts::LOG10_2;
        let speed = (self.path > 0.0).then(|| self.path.log10() + self.reference * log2 - seconds.log10());
        let scale_speed = (scale - self.start_scale) * log2 / seconds;
        (self.path, self.reference, self.start_scale, self.steps) = (0.0, unit, scale, 0);
        Some((speed, scale_speed))
    }
}

/// The features' state from step to step: the clip planes (world units), the readouts, auto scale's reference distance
/// and what it still owes, the selection it's for, the brake's density, gravity's pull (world axes, m/s^2), where the
/// last step ended (stop at surface), what auto scale measured to then (the next move is held short of it) and the
/// way to what tidal lock keeps at its angle, the meters a unit is past the scene's (log2: loops of a world that goes
/// deeper, the host's rescales), the odometer, the time not yet stepped and the pose a step ago
#[derive(Debug, Clone)]
pub struct Features {
    pub clip_start: f64,
    pub clip_end: f64,
    pub readings: Option<Readings>,
    /// How often the pose has jumped in a step, by a wrap or a loop: two poses with a jump between them aren't
    /// blended (a spectator's view between two of its pilot's states)
    pub jumps: u64,
    /// What the last step's physics was given (None before the first)
    pub flown: Option<Flown>,
    /// What the scale control and zoom have made of the camera's own size this frame (Frame::camera)
    camera: f64,
    /// How much of that was the last step's (shown_camera())
    camera_step: f64,
    /// How fast flight may shrink the distance auto scale measures (as e to the minus this, a second), where the host
    /// can't keep up with more; without end: as fast as it's flown
    pub approach_most: f64,
    reference: Option<f64>,
    /// While zoom is held toward a surface: how much further the zoom's moves have taken the reference than the zoom's
    /// own factor would (1: no further), and so the drone's lengths from the surface auto scale keeps
    zoomed_apart: f64,
    /// Since a reference taken with the drone on what it measures to (ON_SURFACE), until it has first been LEAST_START
    /// off: how many times the reference the furthest it has been is (1: no further)
    near_start: Option<f64>,
    /// Whether the last step left the drone too big for its place (Surroundings::close()), and the distance (world units)
    /// at which it's no longer that at the size it was left there, till it's scaled down again: auto scale keeps its
    /// size within, and has it in step again from there on
    close: bool,
    least: Option<f64>,
    /// While it nears what it flies at (near()): how many times as far off that is as the nearest surface
    ahead: Option<f64>,
    /// Whether the drone has been inside the selected object (one it had let go of and flown into, and selected again
    /// there, or in a crack of it: Features::inside()), till it's out of it and no longer too big for its place
    /// (Surroundings::close()): nothing stops it till then
    within: bool,
    /// Where what it flies into began to stop it (bump()), for how many steps it has, and the mean of the ways it flew in
    /// them (unit vectors), the last SHUT_IN most: shut_in()
    stopped: Option<(Vec3, u32, Vec3)>,
    /// What the reference was measured by (auto scale's Mesh and Split Axes): by another, it's taken anew
    measured_by: (bool, Option<SplitAxes>),
    remainder: f64,
    /// How many times its size auto scale would have the drone, Ahead First having made it less of it (or more) till now
    /// (1: in step)
    eased: f64,
    /// How much loops and the host's rescales have relabeled the world since auto scale's reference was taken: Max
    /// Distance is measured there
    carry: f64,
    /// Max Distance From the Start's cap: the flight's first measured distance, carried as the world is relabeled
    /// (never reset by a selection)
    start: Option<f64>,
    selection: Option<u64>,
    brake_density: Option<f64>,
    pull: Option<Vec3>,
    /// Where stop at surface checks the next step's flight from: the selection, the place the last step ended at (moved
    /// with the object since: surface_start_moved()), and how far the object has moved it
    surface_start: Option<(u64, Vec3, Vec3)>,
    aim: Option<Vec3>,
    /// Tidal lock's last way to what it measures to, with what that was: the selection, its Mesh and Split Axes
    tidal: Option<((u64, bool, Option<SplitAxes>), Vec3)>,
    relabel: f64,
    looped: bool,
    odometer: Odometer,
    left: f64,
    before: Option<Pose>,
    /// The last step's orbit, the turn and the point it turned the drone about, for the pose shown in it (shown())
    arc: Option<(Quat, Vec3)>,
    /// The velocity the last step started from (shown_velocity())
    velocity_before: Vec3,
    /// The host moved the drone itself since the last step (hold())
    held: bool,
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn times(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn length(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

/// q at unit length: the features compose turns every step, and a turn's rounding, fed through the frame and the
/// camera into the next turn, grew without bound (an orbit's quaternions overflowed in under half a second)
pub fn unit(q: Quat) -> Quat {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
}

/// The turn back
pub fn conj(q: Quat) -> Quat {
    [q[0], -q[1], -q[2], -q[3]]
}

/// v turned by q
pub fn rotate(q: Quat, v: Vec3) -> Vec3 {
    let m = rotation_matrix(q);
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

/// What a share t of the turn q (a unit quaternion) adds to v: t of the way round, less v itself, exact to float64's
/// rounding of the way it moves, not of v
fn turned_by(q: Quat, t: f64, v: Vec3) -> Vec3 {
    let axis = [q[1], q[2], q[3]];
    let sin = length(axis);
    if sin == 0.0 {
        return [0.0; 3];
    }
    let axis = times(axis, 1.0 / sin);
    let half = t * sin.atan2(q[0]);
    let across = cross(axis, v);
    add(times(across, (2.0 * half).sin()), times(cross(axis, across), 2.0 * half.sin().powi(2)))
}

/// The turn by angle about a unit axis
pub fn turn_by(axis: Vec3, angle: f64) -> Quat {
    let (s, c) = (0.5 * angle).sin_cos();
    [c, axis[0] * s, axis[1] * s, axis[2] * s]
}

impl SplitAxes {
    /// v's part along the chosen axes (world axes)
    pub fn project(&self, v: Vec3) -> Vec3 {
        let mut local = rotate(conj(self.rotation), v);
        for (x, on) in local.iter_mut().zip(self.axes) {
            if !on {
                *x = 0.0;
            }
        }
        rotate(self.rotation, local)
    }
}

fn split(v: Vec3, axes: Option<SplitAxes>) -> Vec3 {
    axes.map_or(v, |a| a.project(v))
}

/// A control's position from its raw one (-1 to 1) as the add-on reads it (controls.convert_control()): inverted, a
/// one-way control's stick mapped to 0..1 (unless it's centered, whose lower half does nothing), the deadzone cut out
/// (the rest of the stick stretched over the whole range)
pub fn control_position(raw: f64, invert: bool, one_way: bool, centered: bool, deadzone: f64) -> f64 {
    let mut x = if invert { -raw } else { raw };
    if one_way {
        if !centered {
            x = (x + 1.0) / 2.0;
        }
        x = x.clamp(0.0, 1.0);
    }
    if deadzone > 0.0 {
        x = if deadzone >= 1.0 || x.abs() <= deadzone {
            0.0
        } else {
            ((x.abs() - deadzone) / (1.0 - deadzone)).clamp(0.0, 1.0).copysign(x)
        };
    }
    x
}

/// A factor control's factor a second from its raw position: its factor raised to its position (control_position())
pub fn convert_control(raw: f64, invert: bool, one_way: bool, centered: bool, deadzone: f64, factor: f64) -> f64 {
    factor.powf(control_position(raw, invert, one_way, centered, deadzone))
}

impl Wrap {
    /// The jump by whole ranges that takes a place nearest another: a wrap between the two told from where they are
    pub fn between(&self, from: Vec3, to: Vec3) -> Vec3 {
        let apart = rotate(conj(self.rotation), sub(to, from));
        let whole = [0, 1, 2].map(|k| match self.ranges[k] {
            Some((low, high)) if high > low => (apart[k] / (high - low)).round() * (high - low),
            _ => 0.0,
        });
        rotate(self.rotation, whole)
    }
}

impl Target {
    /// What auto scale and gravity (mesh: their Mesh setting) measure to: the nearest surface point, or the origin
    pub fn point(&self, mesh: bool) -> Vec3 {
        match self.nearest {
            Some(p) if mesh || self.surface_only => p,
            _ => self.origin,
        }
    }

    /// What zoom and orbit go about, seen from p: the origin, or on a map so deep that its center is past PIVOT_REACH,
    /// the nearest point of its surface. (Tidal lock and gravity keep the way to the center: only its direction counts.)
    pub fn pivot(&self, p: Vec3) -> Vec3 {
        match self.nearest {
            Some(nearest) if self.surface_only && length(sub(self.origin, p)) > PIVOT_REACH => nearest,
            _ => self.origin,
        }
    }

    /// Whether that point stays put as the drone moves (an origin does)
    pub fn fixed(&self, mesh: bool) -> bool {
        self.nearest.is_none() || !(mesh || self.surface_only)
    }
}

impl Features {
    /// The features at the start, the clip planes as the scene has them (world units at the drone's scale)
    pub fn new(clip_start: f64, clip_end: f64) -> Features {
        Features {
            clip_start,
            clip_end,
            readings: None,
            jumps: 0,
            flown: None,
            camera: 1.0,
            camera_step: 1.0,
            approach_most: f64::INFINITY,
            reference: None,
            zoomed_apart: 1.0,
            near_start: None,
            close: false,
            least: None,
            ahead: None,
            within: false,
            stopped: None,
            measured_by: (false, None),
            remainder: 1.0,
            eased: 1.0,
            carry: 1.0,
            start: None,
            selection: None,
            brake_density: None,
            pull: None,
            surface_start: None,
            aim: None,
            tidal: None,
            relabel: 0.0,
            looped: false,
            odometer: Odometer::default(),
            left: 0.0,
            before: None,
            arc: None,
            velocity_before: [0.0; 3],
            held: false,
        }
    }

    /// The host's world relabeled: its units made s times bigger and its origin moved to offset (a map's loop: a unit
    /// is s times fewer meters; its recenter, s = 1). The pose is the host's to move; what the features keep in its
    /// units moves with it.
    pub fn rescale(&mut self, s: f64, offset: Vec3) {
        self.clip_start *= s;
        self.clip_end *= s;
        self.reference = self.reference.map(|r| r * s);
        self.carry *= s;
        self.start = self.start.map(|d| d * s);
        self.least = self.least.map(|d| d * s);
        let moved = |p: Vec3| add(offset, times(p, s));
        if let Some((_, p, by)) = self.surface_start.as_mut() {
            (*p, *by) = (moved(*p), times(*by, s));
        }
        self.aim = self.aim.map(moved);
        if let Some(before) = self.before.as_mut() {
            before.position = moved(before.position);
            before.scale *= s;
        }
        self.arc = self.arc.map(|(turn, pivot)| (turn, moved(pivot)));
        self.odometer.last = self.odometer.last.map(moved);
        // (its unit with it: left at the old one, the first stretch after a host's loop counted s times over, the
        // Speed readout a hundred times the drone's for a tenth of a second past a Mandelbrot floor's loop)
        self.odometer.unit -= s.log2();
        self.relabel -= s.log2();
    }

    /// The flight these take over from others (the host's map loaded again, a drone put in the other's place), in units
    /// s times bigger: what the other's kept of the whole flight goes on, as it does through the host's rescales.
    /// Max Distance, From the Start (without it the drone could never grow past its size here again) or of the
    /// selection; what the scale's limits still owe; and the readouts' meters. What auto scale measures from is taken
    /// anew at the next step, from the pose given here (the other's shown, not its last step's).
    pub fn resume(&mut self, from: &Features, s: f64) {
        (self.selection, self.measured_by) = (from.selection, from.measured_by);
        (self.start, self.carry) = (from.start.map(|d| d * s), from.carry * s);
        (self.remainder, self.eased, self.near_start) = (from.remainder, from.eased, from.near_start);
        (self.close, self.least, self.within) = (from.close, from.least.map(|d| d * s), from.within);
        self.stopped = None;
        self.relabel = from.relabel - s.log2();
        // (0: auto_scale() takes the next distance for it, and nothing else starts over)
        self.reference = from.reference.map(|_| 0.0);
    }

    /// The drone moved with what it rides on (a Blender drone parented to another object, that object moved): every
    /// point p fixed to that is now offset + s * p turned by turn. The pose and the pose a step ago (nothing shows
    /// between), the velocity's way and the clip planes go with it. What the features measured in the world stays where
    /// it was, so a ride counts as flight, as in the add-on's: auto scale keeps the drone in step with the distance it
    /// was carried, stop at surface stops it, tidal lock turns it.
    pub fn carry(&mut self, pose: &mut Pose, drone: &mut DroneState, turn: Quat, s: f64, offset: Vec3) {
        let turn = unit(turn);
        for p in std::iter::once(pose).chain(self.before.as_mut()) {
            p.position = add(offset, times(rotate(turn, p.position), s));
            p.orientation = unit(quat_multiply(turn, p.orientation));
            p.frame = unit(quat_multiply(turn, p.frame));
            p.scale *= s;
        }
        let moved = |p: Vec3| add(offset, times(rotate(turn, p), s));
        self.arc = self.arc.map(|(t, pivot)| (unit(quat_multiply(quat_multiply(turn, t), conj(turn))), moved(pivot)));
        drone.velocity = rotate(turn, drone.velocity);
        self.velocity_before = rotate(turn, self.velocity_before);
        self.clip_start *= s;
        self.clip_end *= s;
    }

    /// The drone turned about its camera by the host itself (a mouse's look), at once: the pose a step ago with it, so
    /// all of the turn is shown now; its velocity and its frame stay as they are
    pub fn look(&mut self, pose: &mut Pose, turn: Quat) {
        for p in std::iter::once(pose).chain(self.before.as_mut()) {
            p.orientation = unit(quat_multiply(turn, p.orientation));
        }
    }

    /// Where stop at surface checks the next step's flight from (where the last step ended; None while there's nothing to
    /// stop at), for a host whose selected object moves: moved with it (surface_start_moved()), an object that moves over
    /// the drone stops it as its own flight into the object does
    pub fn surface_start(&self) -> Option<Vec3> {
        self.surface_start.map(|(_, p, _)| p)
    }

    /// The selected object moved since the last step, and took where the drone was on it to p. A drone it moves over is
    /// shown coming from there too
    pub fn surface_start_moved(&mut self, p: Vec3) {
        if let Some((_, start, moved)) = self.surface_start.as_mut() {
            (*start, *moved) = (p, add(*moved, sub(p, *start)));
        }
    }

    /// The pose moved by the host itself (not stepped: free flight, a jump): nothing to show between
    pub fn hold(&mut self) {
        self.before = None;
        self.held = true;
    }

    /// A step owed already: a flight taken over from the pose another showed goes on from there in the very next frame,
    /// shown a step behind its steps as the other was (without it, it stood still for a step first)
    pub fn owe_step(&mut self) {
        self.left = STEP;
    }

    /// The pose to show now: between the last two steps, by how far the frame got toward the next (positions in a
    /// straight line, the scale by the same share of its ratio, the turn the shorter way round). An orbit's step is an
    /// arc about its pivot, and its straight line passes under it by an eighth of the radius times the angle squared:
    /// nothing round an object near by, but round a globe a million drone sizes in radius some of the drone's own
    /// sizes, and deep in a map thousands of times its height, another on every frame. So the drone is shown on the
    /// way it flew, turned by the same share of the orbit about the same point.
    pub fn shown(&self, pose: &Pose) -> Pose {
        let Some(before) = self.before else { return *pose };
        let t = (self.left / STEP).clamp(0.0, 1.0);
        let mut shown = before.between(pose, t);
        if let Some((turn, pivot)) = self.arc {
            // Where the step's flight had it before the orbit, that share of the way there, and the orbit's on top; each
            // turn as what it adds, so as not to lose the drone's height to the radius's rounding
            let flown = add(pose.position, turned_by(conj(turn), 1.0, sub(pose.position, pivot)));
            let along = add(before.position, times(sub(flown, before.position), t));
            shown.position = add(along, turned_by(turn, t, sub(along, pivot)));
        }
        shown
    }

    /// The velocity at the time of the pose shown now (between the last two steps' too), for a host that records the
    /// flight at its frames: the last step's own is up to a step ahead of the pose, by more on one frame than the next
    pub fn shown_velocity(&self, drone: &DroneState) -> Vec3 {
        if self.before.is_none() {
            return drone.velocity;
        }
        let share = (self.left / STEP).clamp(0.0, 1.0);
        [0, 1, 2].map(|k| self.velocity_before[k] + share * (drone.velocity[k] - self.velocity_before[k]))
    }

    /// How many times its size after the last step the camera on the drone is at the pose shown now (1 with Scale Camera
    /// on): what the scale control and zoom left it, to go with the scale shown between the last two steps
    pub fn shown_camera(&self) -> f64 {
        if self.before.is_none() {
            return 1.0;
        }
        self.camera_step.powf((self.left / STEP).clamp(0.0, 1.0) - 1.0)
    }

    /// A frame of dt (s): as many STEPs as it has time for, each the physics then the features (step()). A step that
    /// leaves the drone or its clip planes out of the numbers' range is undone, the drone stopped there and auto scale
    /// started over (a drone not a number is never flown again: the user's smooth monkey of 12 December 2026 was gone
    /// for the rest of the flight, nothing drawn)
    pub fn frame(
        &mut self,
        pose: &mut Pose,
        drone: &mut DroneState,
        controls: &Controls,
        settings: &Settings,
        dt: f64,
        world: &mut dyn Surroundings,
    ) -> Frame {
        self.left += dt.clamp(0.0, MOST_FRAME);
        self.camera = 1.0;
        let mut frame = Frame { steps: 0, distance: None, camera: 1.0 };
        while self.left >= STEP {
            self.left -= STEP;
            let start = *pose;
            (self.before, self.arc) = (Some(start), None);
            self.velocity_before = drone.velocity;
            let (clip, odometer, camera) = ((self.clip_start, self.clip_end), self.odometer.clone(), self.camera);
            frame.distance = self.step(pose, drone, controls, settings, world);
            self.camera_step = self.camera / camera;
            // (the first step after the host moved the drone itself starts where the host put it, which may be through
            // the surface the step's floor and stop at surface take it back out of: nothing to show between there and
            // where the step ended either. Shown from there, the Earth's drone moved 1.5 times the ground's distance
            // down was drawn 90 m under the ground for a frame, whenever the move's own frame had been too short for a
            // step: deselect_through.gd's one failure in 32, 19 December 2026)
            if std::mem::take(&mut self.held) {
                (self.before, self.arc, self.camera_step) = (Some(*pose), None, 1.0);
            }
            frame.steps += 1;
            let finite = |x: f64| x.is_finite() && x > 0.0;
            if !(finite(pose.scale) && finite(self.clip_start) && finite(self.clip_end))
                || !pose.position.iter().chain(&pose.orientation).chain(&pose.frame).all(|x| x.is_finite())
            {
                // (the pose the step started from, not the one shown from, which a wrap or a loop in the step has
                // moved with its jump: back to that with the clip planes of before it, the drone was a loop's factor
                // off its clip planes from then on. The readouts' path as it was too, the jump out of it.)
                (*pose, self.before, self.arc) = (start, Some(start), None);
                (self.clip_start, self.clip_end) = clip;
                (self.odometer, self.camera, self.camera_step) = (odometer, camera, 1.0);
                (drone.velocity, self.velocity_before) = ([0.0; 3], [0.0; 3]);
                (self.reference, self.remainder, self.carry, self.surface_start, self.aim) =
                    (None, 1.0, 1.0, None, None);
                self.eased = 1.0;
                (self.tidal, self.pull) = (None, None);
                (self.close, self.least, self.within) = (false, None, false);
                frame.distance = None;
            }
        }
        frame.camera = self.camera;
        frame
    }

    /// One STEP, in the add-on's order: the brake; the physics (in its frame, gravity's pull as the last step left
    /// it, its move held short of what auto scale measured to: approach_share()); the measure; stop at surface; tidal
    /// lock; wrap; auto scale, the scale control and zoom (each looping at the scale's limits if the scene loops); orbit;
    /// lens clip; wrap again; then what the next step reads (where it ended and what auto scale measured to there, the
    /// way tidal lock keeps, gravity's pull) and the readouts. The distance to what auto scale measures to, if
    /// anything's selected.
    fn step(
        &mut self,
        pose: &mut Pose,
        drone: &mut DroneState,
        controls: &Controls,
        settings: &Settings,
        world: &mut dyn Surroundings,
    ) -> Option<f64> {
        self.looped = false;
        if self.odometer.last.is_none() {
            let unit = settings.unit_log2 + self.relabel;
            self.odometer.start(pose.position, unit, self.true_scale(pose, unit));
        }
        let start = self.surface_start.map_or(pose.position, |(_, start, _)| start);
        let close = world.close();
        if self.surface_start.is_none()
            && let Some(close) = close
        {
            // (just selected: whether it's too big for where it is, before it flies on)
            let (at, close) = (pose.position, close * pose.scale);
            let target = world.measure(at);
            self.within |= Self::inside(at, target.as_ref(), close, world);
            if let Some(target) = target {
                self.settle(self.distance(pose, &target, settings), Some(close));
            }
        }
        self.physics(pose, drone, controls, settings);
        // Too big for its place: how far what it flies at is, and the share of its size that leaves it (near()), or it's
        // stopped. (From inside the Mandelbulb with auto scale off, each step met the surface where it began: the drone was
        // stuck there. With it on, it was as soon as a step ended in a crack, all of them far narrower than it may go into.
        // 26 December 2026)
        let ahead = self.ahead.take();
        let mut near = None;
        if let Some(close) = close.filter(|_| !self.within && (self.close || !settings.auto_scale)) {
            let close = close * pose.scale;
            let least = if settings.loop_factor.is_some() { 0.0 } else { settings.min_scale / pose.scale };
            if settings.auto_scale && least < 1.0 - CLOSE_SAME {
                let far = ahead.zip(self.reference).map_or(close, |(times, d)| close.max(STILL_AHEAD * times * d));
                near = Self::near(start, pose, (close, far), self.most_approach(), least, world);
            }
            if near.is_none() {
                let meant = sub(pose.position, start);
                Self::bump(start, pose, drone, close, world);
                Self::stay_out(start, pose, drone, close, world);
                self.within |= !settings.auto_scale && self.shut_in(start, meant, pose.position, close);
            }
        }
        if let Some((point, floor)) = world.floor(pose.position) {
            Self::keep_off(pose, drone, point, floor);
        }
        let mut target = world.measure(pose.position);
        if target.is_none() && settings.auto_scale && !self.within && close.is_some() {
            // (stop_at_surface() takes back a step through a wall, not one that ends in it, with nothing to measure to
            // there: selected or not, the drone then flew on through the solid. 26 December 2026)
            Self::back_out(start, pose, world);
            target = world.measure(pose.position);
        }
        let Some(mut target) = target else {
            (self.pull, self.reference, self.selection, self.surface_start, self.aim, self.tidal) =
                (None, None, None, None, None, None);
            (self.close, self.least, self.within) = (false, None, self.within && close.is_some());
            // With nothing selected, the scale control works unbounded, and zoom scales about the camera (the add-on's
            // selection falls back to the drone camera); no loop, which needs something to loop about
            if pose.scale < settings.min_scale || pose.scale > settings.max_scale {
                // Outside the scale's limits (letting go applied a default config that changed them): held at the
                // nearer at once, in place, whatever's selected. A float32 host's limits are what keep its drone
                // drawable, and they'd otherwise wait for the next scaling.
                self.scale_about(pose, 1.0, None, true, false, None, settings);
            }
            if controls.scale != 1.0 {
                let factor = controls.scale.powf(STEP);
                let held = self.scale_about(pose, factor, None, settings.scale_lens_clip, false, None, settings);
                self.keep_camera(factor / held, settings.scale_camera);
            }
            if controls.zoom != 1.0 {
                let factor = controls.zoom.powf(STEP);
                let held = self.scale_about(pose, factor, None, settings.scale_lens_clip_zoom, false, None, settings);
                self.keep_camera(factor / held, settings.scale_camera_zoom);
            }
            self.lens_clip(None, controls, settings, pose);
            self.wrap(pose, None, settings);
            self.read(pose, None, settings);
            return None;
        };
        // Taken back from through the surface: measured again from where it stopped. Measured where the step had ended
        // (past a fold of the surface, skimming it), auto scale grew the drone by how far that was, and the next step,
        // longer by as much, ended further out still: the drone grew without end, held in place (the user's smooth
        // monkey, 12 December 2026: 10^42 times in a second and a half, then not a number). The next step's approach
        // share (the aim) measures from here too.
        if self.stop_at_surface(pose, &target, settings, world) {
            target = world.measure(pose.position)?;
        }
        // (the step's flight, for Ahead First)
        let mut way = sub(pose.position, start);
        if settings.tidal_lock {
            self.tidal_lock(pose, drone, &target, settings);
        }
        if self.selection != Some(target.selection) {
            self.selection = Some(target.selection);
            self.reference = None;
            self.remainder = 1.0;
            self.carry = 1.0;
        }
        // Outside the scale's limits (a click's scaling config changed them): within them at once, by looping if the
        // scene loops (the view the same), else in place; a loop isn't flight, so auto scale's reference goes with it
        if pose.scale < settings.min_scale || pose.scale > settings.max_scale {
            let before = self.distance(pose, &target, settings);
            let looping = Some(target.point(settings.auto_scale_mesh));
            if self.scale_about(pose, 1.0, None, true, false, looping, settings) != 1.0 {
                self.remainder = 1.0;
            }
            if self.looped {
                target = world.measure(pose.position)?;
                let after = self.distance(pose, &target, settings);
                if before > 0.0 {
                    self.reference = self.reference.map(|r| r * after / before);
                    self.carry *= after / before;
                    self.start = self.start.map(|d| d * after / before);
                    self.least = self.least.map(|d| d * after / before);
                    way = times(way, after / before);
                }
                self.looped = false;
            }
        }
        // Wrapped before measuring too: a fast drone can leave the repeating part of the world in a step, and measured
        // from out there, auto scale would grow it for being far away. The distance after the jump is the real one.
        if self.wrap(pose, Some(&target), settings) {
            target = world.measure(pose.position)?;
        }
        let mut distance = self.distance(pose, &target, settings);
        let looping = Some(target.point(settings.auto_scale_mesh));
        // Mesh or Split Axes switched in flight: the distance is another measure now (an object's origin 1000 away, its
        // surface 1), and held against the old one's reference the drone was scaled by their ratio in a step. Auto
        // scale starts over from the distance now, as the add-on skips that tick (the code review of 19 December 2026)
        let measured_by = (settings.auto_scale_mesh, settings.auto_scale_axes);
        if measured_by != self.measured_by {
            // Max Distance From the Start's too, or the start's distance was held against another measure's (5 along Y
            // at the start, then 100 away with Split Axes off: flown in to 11, the drone kept its size): what the new
            // measure would have made it, the drone its starting size there, so it still grows no bigger than it started
            // (the code review of 22 December 2026)
            let (mesh, axes) = self.measured_by;
            let mut old = length(split(sub(target.point(mesh), pose.position), axes));
            // (a drone still about where it took off from has the size it would have LEAST_START off: auto_scale())
            if self.near_start.is_some() {
                old = old.max(LEAST_START * pose.scale);
            }
            let from = Self::starts_at(pose, distance);
            self.start = self.start.filter(|_| old > 0.0).map(|start| from * (start / old).max(1.0));
            self.measured_by = measured_by;
            (self.reference, self.remainder, self.carry) = (None, 1.0, 1.0);
        }
        if settings.auto_scale {
            self.auto_scale(pose, (way, &target, distance), controls, settings, looping, world);
            if let Some((fits, left)) = near.filter(|&(fits, _)| fits < 1.0) {
                // (and the size auto scale isn't to take it under is no more: settle() has the one it is now)
                self.scale_about(pose, fits, None, true, false, looping, settings);
                self.least = None;
                self.ahead = left.filter(|_| distance > 0.0).map(|left| left / distance);
                // Nor does it owe auto scale the way it flew with the zoom held: it's in step already. (Owed too, it was
                // shrunk by all of it once more as the zoom was let go, 10^41 times in one step, out in a forest.)
                (self.reference, self.zoomed_apart, self.eased) = (Some(distance), 1.0, 1.0);
            }
        } else {
            // Turned back on, auto scale starts over from the distance then
            self.reference = None;
            self.remainder = 1.0;
            self.carry = 1.0;
        }
        if controls.scale != 1.0 {
            let bounded = settings.bounded && (settings.auto_scale || controls.zoom != 1.0);
            // Scaling by hand changes the drone's scale for its distance: it applies to what auto scale still owes
            let owed = self.remainder;
            let factor = controls.scale.powf(STEP) * owed;
            let held = self.scale_about(pose, factor, None, settings.scale_lens_clip, bounded, looping, settings);
            self.keep_camera(factor / held, settings.scale_camera);
            // (of what the limits held back, no more than it owed already: the hand's own share is gone. Kept too, the
            // control held on at a limit was dead the other way for as long, and auto scale with it)
            self.remainder =
                self.owed(if held > 1.0 { held.min(owed.max(1.0)) } else { held.max(owed.min(1.0)) }, settings);
        }
        if controls.zoom == 1.0 {
            self.zoomed_apart = 1.0;
        } else {
            let factor = controls.zoom.powf(STEP);
            let pivot = target.pivot(pose.position);
            let held =
                self.scale_about(pose, factor, Some(pivot), settings.scale_lens_clip_zoom, false, looping, settings);
            let applied = factor / held;
            self.keep_camera(applied, settings.scale_camera_zoom);
            self.least = self.least.map(|d| d * applied);
            // (about a globe's center it takes the drone into the ground: out again at once, not a step later, which began
            // under the ground then, came out through it, and was taken back by stop_at_surface(), half as deep and half
            // as big each step for as long as it went on. 26 December 2026)
            if let Some((point, floor)) = world.floor(pose.position) {
                Self::keep_off(pose, drone, point, floor);
            }
            if target.fixed(settings.auto_scale_mesh) {
                distance *= applied;
                // Zooming moves the drone and its size alike: auto scale's reference goes with it
                self.reference = self.reference.map(|r| r * applied);
            } else if !self.looped
                && let Some(again) = world.measure(pose.position)
            {
                // A surface moves relative to the camera as it zooms: measured again, and the reference goes where the
                // zoom would have taken it, not by the zoom's factor: over a sphere zoomed about its center the height
                // halves while the zoom is a twentieth, and by the zoom auto scale read the rest as flight, the drone
                // halved in the step the zoom was let go (the code review of 19 December 2026)
                let old = distance;
                target = again;
                distance = self.distance(pose, &target, settings);
                self.reference = self.reference.map(|r| self.zoom_reference(r, old, distance, applied));
            }
            // (looped about a surface: measured below, the reference by that)
        }
        if self.looped {
            // A loop jumped the drone: measured again, and auto scale's reference scaled by the jump, which isn't
            // flight
            let again = world.measure(pose.position)?;
            let old = distance;
            target = again;
            distance = self.distance(pose, &target, settings);
            if old > 0.0 {
                self.reference = self.reference.map(|r| r * distance / old);
                self.carry *= distance / old;
                self.start = self.start.map(|d| d * distance / old);
                self.least = self.least.map(|d| d * distance / old);
            }
        }
        if controls.orbit > 0.0 {
            self.orbit(pose, drone, &mut target, controls, settings);
        }
        self.lens_clip(Some(distance), controls, settings, pose);
        if self.wrap(pose, Some(&target), settings)
            && let Some(again) = world.measure(pose.position)
        {
            target = again;
            distance = self.distance(pose, &target, settings);
        }
        let close = world.close().map(|close| close * pose.scale);
        self.settle(distance, close);
        self.within &= self.close;
        self.surface_start =
            (settings.auto_scale || close.is_some()).then_some((target.selection, pose.position, [0.0; 3]));
        self.aim = (settings.auto_scale && !self.close).then(|| target.point(settings.auto_scale_mesh));
        self.tidal = settings.tidal_lock.then(|| {
            (
                (target.selection, settings.tidal_lock_mesh, settings.tidal_lock_axes),
                self.tidal_direction(pose, &target, settings),
            )
        });
        self.pull = Some(self.gravity_pull(pose, &target, settings));
        self.read(pose, Some(distance), settings);
        Some(distance)
    }

    /// The brake, then one STEP of the physics in its frame (the add-on's Drone object's space): the drone's velocity
    /// and orientation into the frame's axes and back, its move scaled into world units
    fn physics(&mut self, pose: &mut Pose, drone: &mut DroneState, controls: &Controls, settings: &Settings) {
        // Orbiting (the switch on, with something selected as of the last step), orbit turns the drone itself: the
        // sticks don't turn it as well, only the throttle flies it (the add-on's fly_frame())
        let mut commands = controls.commands;
        if controls.orbit > 0.0 && self.selection.is_some() {
            (commands.pitch_rate, commands.roll_rate, commands.yaw_rate) = (0.0, 0.0, 0.0);
        }
        let mut params = settings.physics;
        params.air_density = self.brake(controls, settings);
        let into = conj(pose.frame);
        // Gravity: the last step's pull toward the selected object, or with nothing selected, down the frame's Z
        let pull = self.pull.unwrap_or_else(|| rotate(pose.frame, [0.0, 0.0, settings.gravity]));
        params.gravity = rotate(into, pull);
        let local = DroneState {
            position: [0.0; 3],
            velocity: rotate(into, drone.velocity),
            orientation: quat_multiply(into, pose.orientation),
        };
        let next = step(&local, &commands, &params, STEP);
        let mut moved = times(rotate(pose.frame, next.position), pose.scale);
        let share = self.approach_share(pose, moved, settings);
        if share < 1.0 {
            moved = times(moved, share);
        }
        self.flown = Some(Flown { commands, params, share });
        pose.position = add(pose.position, moved);
        drone.velocity = rotate(pose.frame, next.velocity);
        pose.orientation = unit(quat_multiply(pose.frame, next.orientation));
    }

    /// How much of the physics' move (world units) the step makes: all of it, unless it would carry the drone more than
    /// MOST_APPROACH of the way to what auto scale measured to at the end of the last step (along its Split Axes): then
    /// just that far. Auto scale shrinks the drone after the move, by the distance the move left: a move as long as the
    /// distance went through what it measures to (a drone grown up to a surface, flying 0.7 of its meters a step at
    /// 100 N, came out on the far side of it), and one nearly as long shrank the drone almost to nothing in one step.
    /// Held to that share, the drone shrinks no more than 1 / (1 - MOST_APPROACH) times a step coming in and never
    /// gets there, as auto scale keeping up all through the step would have it; its velocity in its own meters is kept.
    /// A slower move is made exactly as it was.
    fn approach_share(&self, pose: &Pose, moved: Vec3, settings: &Settings) -> f64 {
        let Some(point) = self.aim.filter(|_| settings.auto_scale) else { return 1.0 };
        let way = split(sub(point, pose.position), settings.auto_scale_axes);
        // (the move's way toward it times the distance, against the share of the distance's square: no root taken)
        let (toward, square) = (dot(moved, way), dot(way, way));
        // (on it since it took off, the way to it is only rounding: held short of that, half the steps along a floor
        // went nowhere)
        if square < self.on_surface(pose).powi(2) {
            return 1.0;
        }
        let most = self.most_approach();
        if toward > most * square { most * square / toward } else { 1.0 }
    }

    /// The most of the way to something a step may make: MOST_APPROACH, or what the host keeps up with (approach_most)
    fn most_approach(&self) -> f64 {
        MOST_APPROACH.min(-(-self.approach_most * STEP).exp_m1())
    }

    /// The distance auto scale starts from for a drone at distance: there, or LEAST_START off for one on what it
    /// measures to
    fn starts_at(pose: &Pose, distance: f64) -> f64 {
        if distance < ON_SURFACE * pose.scale { LEAST_START * pose.scale } else { distance }
    }

    /// How near what auto scale measures to the drone is on it (world units): ON_SURFACE, for one that was on it as it
    /// was selected and hasn't been LEAST_START off yet; else nothing's too near
    fn on_surface(&self, pose: &Pose) -> f64 {
        self.near_start.map_or(0.0, |furthest| ON_SURFACE * pose.scale * furthest)
    }

    /// The distance auto scale keeps the drone's scale in step with: to what it measures to, along its Split Axes
    fn distance(&self, pose: &Pose, target: &Target, settings: &Settings) -> f64 {
        length(split(sub(target.point(settings.auto_scale_mesh), pose.position), settings.auto_scale_axes))
    }

    /// The way to what tidal lock keeps at its angle: the selected object's origin, or with its Mesh setting its
    /// nearest surface point, along its Split Axes
    fn tidal_direction(&self, pose: &Pose, target: &Target, settings: &Settings) -> Vec3 {
        let point = if settings.tidal_lock_mesh { target.nearest.unwrap_or(target.origin) } else { target.origin };
        split(sub(point, pose.position), settings.tidal_lock_axes)
    }

    /// Gravity's pull (world axes, m/s^2): its strength toward what it measures to (its origin, or with its Mesh
    /// setting its surface), along auto scale's Split Axes; negative strengths pull in
    fn gravity_pull(&self, pose: &Pose, target: &Target, settings: &Settings) -> Vec3 {
        let down = split(sub(target.point(settings.gravity_mesh), pose.position), settings.auto_scale_axes);
        let n = length(down);
        if n > 0.0 && settings.gravity != 0.0 { times(down, -settings.gravity / n) } else { [0.0; 3] }
    }

    /// The drone turned by turn about pivot: its camera, its orientation and frame, and its velocity with them
    fn turn_about(pose: &mut Pose, drone: &mut DroneState, turn: Quat, pivot: Vec3) {
        pose.position = add(pivot, rotate(turn, sub(pose.position, pivot)));
        let turn = unit(turn);
        pose.orientation = unit(quat_multiply(turn, pose.orientation));
        pose.frame = unit(quat_multiply(turn, pose.frame));
        drone.velocity = rotate(turn, drone.velocity);
    }

    /// The host's floor: no nearer the surface at point than floor, the drone's speed into it gone
    fn keep_off(pose: &mut Pose, drone: &mut DroneState, point: Vec3, floor: f64) {
        let away = sub(pose.position, point);
        let d = length(away);
        if d < floor {
            let out = if d > 0.0 { times(away, 1.0 / d) } else { [0.0, 0.0, 1.0] };
            pose.position = add(point, times(out, floor));
            let into = dot(drone.velocity, out);
            if into < 0.0 {
                drone.velocity = sub(drone.velocity, times(out, into));
            }
        }
    }

    /// The drone a point with auto scale on (Surroundings::close(), here in world units): what it flies at, straight or
    /// aslant, it nears as one of the size that just fits that far off it would, by at most that share (most) of the way a
    /// step. The share of its size that leaves it, and how far off what it flies at is then, if anything: from there on
    /// (far, how far off that may be now) it's in step with that, as auto scale has it in step with the nearest surface
    /// where it isn't too big. All of its size, with nothing ahead: past what isn't in its way it flies as fast as it's
    /// big. But past something so near that its place is narrower than NARROWEST, it's made as small as that needs, each
    /// step short enough to end at least half as far off as it began (or as NARROWEST). None: it may not be as small as
    /// that (least: the share of its size it may be made), and is stopped, bump().
    ///
    /// (With auto scale on it was stopped too: grown in a dive to where it was too big for its place, it stood still in
    /// front of whatever it flew at till it was shrunk again. The user's flight in the Menger sponge, 26 December 2026.)
    fn near(
        start: Vec3,
        pose: &mut Pose,
        (close, far): (f64, f64),
        most: f64,
        least: f64,
        world: &mut dyn Surroundings,
    ) -> Option<(f64, Option<f64>)> {
        let way = sub(pose.position, start);
        let long = length(way);
        let began = Self::off(start, world);
        if !(long > 0.0 && began > 0.0) {
            return Some((1.0, None));
        }
        let ahead = times(way, 1.0 / long);
        let met = Self::meets(start, times(ahead, long + far), world);
        // (on it already, there's nothing to go by)
        if met.is_some_and(|met| !(met > 0.0)) {
            return None;
        }
        let mut flown = met.map_or(long, |met| (long * (met / close).min(1.0)).min(most * met));
        let narrow = NARROWEST * close;
        let mut end = Self::off(add(start, times(ahead, flown)), world);
        for _ in 0..NARROWING {
            if end >= began.min(narrow) / 2.0 {
                break;
            }
            flown /= 2.0;
            end = Self::off(add(start, times(ahead, flown)), world);
        }
        if end < began.min(narrow) / 2.0 {
            (flown, end) = (0.0, began);
        }
        // (as big as fits where the wall ahead of it is now, and no bigger than its place there lets it be)
        let left = met.map(|met| met - flown);
        let fits_ahead = met.map_or(1.0, |met| (met - flown) / if met < far { met.max(close) } else { close });
        let fits = fits_ahead.min(end / narrow).min(1.0);
        if fits < least {
            return None;
        }
        pose.position = add(start, times(ahead, flown));
        Some((fits, left))
    }

    /// How far p is from the selected object's surface; 0 in it, or on it as far as the host can tell
    fn off(p: Vec3, world: &mut dyn Surroundings) -> f64 {
        world.measure(p).and_then(|target| target.nearest).map_or(0.0, |nearest| length(sub(p, nearest)))
    }

    /// A step from start that ended in the selected solid, where there's nothing to measure to: taken back to halfway to
    /// where it went in (stop_at_surface()), or nearer to its start if that's on it too
    fn back_out(start: Vec3, pose: &mut Pose, world: &mut dyn Surroundings) {
        let way = sub(pose.position, start);
        let long = length(way);
        if !(long > 0.0 && Self::off(start, world) > 0.0) {
            return;
        }
        let mut share = Self::meets(start, way, world).map_or(1.0, |met| met / long);
        for _ in 0..NARROWING {
            share /= 2.0;
            pose.position = add(start, times(way, share));
            if Self::off(pose.position, world) > 0.0 {
                return;
            }
        }
        pose.position = start;
    }

    /// The drone a point with auto scale off (Surroundings::close(), here in world units), or where it can't be small
    /// enough (near()): a step from start that flies into the surface stops short of it, loses its speed into it and as
    /// much of that along it, and goes on along it by what's left of it.
    /// Nothing beside its way holds it or pushes it, so it goes through whatever it's aimed through, however big it is.
    fn bump(start: Vec3, pose: &mut Pose, drone: &mut DroneState, close: f64, world: &mut dyn Surroundings) {
        let (mut at, mut way) = (start, sub(pose.position, start));
        for _ in 0..BUMPS {
            let long = length(way);
            if !(long > 0.0) {
                break;
            }
            let ahead = times(way, 1.0 / long);
            // (looked for past the step's end: what it stops short of, met at a slant, is far along the way)
            let Some(met) = Self::meets(at, times(ahead, long + close), world) else {
                at = add(at, way);
                break;
            };
            // Which way it faces, told from just short of it: from where the drone is, another wall may be the nearest
            let short = BUMP_TOLD * met;
            let from = add(at, times(ahead, short));
            let out = world.measure(from).and_then(|target| target.nearest).map(|point| sub(from, point));
            if out.is_some_and(|out| length(out) > 2.0 * (met - short)) {
                // (nothing there: the host had looked long enough, beside a wall. On from there)
                let share = (short / long).min(1.0);
                (at, way) = (add(at, times(way, share)), times(way, 1.0 - share));
                continue;
            }
            let out = out.map_or([0.0; 3], |out| times(out, 1.0 / length(out)));
            // (nothing to tell it by: straight back)
            let (out, slant) = match -dot(out, ahead) {
                slant if slant > 0.0 => (out, slant),
                _ => (times(ahead, -1.0), 1.0),
            };
            let square = met * slant;
            let across = Self::meets(at, times(out, close), world).map_or(close, |far| close.min(square + far));
            let share = |off: f64| (met - off.min(square) / slant).max(0.0) / long;
            // (no nearer than a place may be narrow, stay_out(), but for one that's hardly wider)
            let mut off = (BUMP_OFF * across).max((NARROWEST * close).min(across / 4.0));
            if off < square {
                let there = add(at, times(way, share(off)));
                let nearest = world.measure(there).and_then(|target| target.nearest);
                off = nearest.map_or(off, |point| off.min(length(sub(there, point))));
            }
            let share = share(off);
            if share >= 1.0 {
                at = add(at, way);
                break;
            }
            (at, way) = (add(at, times(way, share)), times(way, 1.0 - share));
            let along = |v: Vec3| {
                let into = -dot(v, out).min(0.0);
                let along = add(v, times(out, into));
                let speed = length(along);
                times(along, if speed > 0.0 { (1.0 - BUMP_RUB * into / speed).max(0.0) } else { 0.0 })
            };
            (way, drone.velocity) = (along(way), along(drone.velocity));
        }
        pose.position = at;
    }

    /// A step from start that ends in a place too narrow (NARROWEST; close as bump()'s) goes straight that way only as far
    /// as it's wide enough. One that began in as narrow a place goes on to where it's as near a surface as it stops short
    /// of one.
    fn stay_out(start: Vec3, pose: &mut Pose, drone: &mut DroneState, close: f64, world: &mut dyn Surroundings) {
        let mut off = |p: Vec3| Some(length(sub(p, world.measure(p)?.nearest?)));
        let narrow = NARROWEST * close;
        let Some(end) = off(pose.position).filter(|&end| end < narrow) else { return };
        let Some(began) = off(start) else { return };
        let least = if began < narrow { (BUMP_OFF * began).max(NEAREST * close).min(began) } else { narrow };
        if end < least {
            // (no surface is nearer than it's told: so far on, it's as wide as that. A little on at the least, or from
            // as near as that it would go nowhere, away from the surface neither)
            let (way, mut clear) = (sub(pose.position, start), began);
            let long = length(way);
            pose.position = start;
            for _ in 0..NARROWING {
                let next = add(pose.position, times(way, (clear - least).max(NARROWING_BY * least) / long));
                clear = off(next).unwrap_or(0.0);
                if clear < least {
                    break;
                }
                pose.position = next;
            }
            drone.velocity = [0.0; 3];
        }
    }

    /// Whether a drone too big for its place can't get out of it: a step from start that was meant to go so far, and ended
    /// at end, is another one stopped by what it flies into (close as bump()'s). Selected close by a wall, not in a crack
    /// yet, it went on into ever narrower places between the walls, or stood in a room far smaller than itself, and no
    /// control moved it (27 December 2026)
    fn shut_in(&mut self, start: Vec3, meant: Vec3, end: Vec3, close: f64) -> bool {
        let long = length(meant);
        if !(long > 0.0) || length(sub(end, start)) > 0.5 * long {
            return false;
        }
        let way = times(meant, 1.0 / long);
        let near = self.stopped.filter(|(from, ..)| length(sub(end, *from)) < close);
        let (from, steps, mean) = near.unwrap_or((end, 0, [0.0; 3]));
        let steps = steps.saturating_add(1);
        let mean = add(mean, times(sub(way, mean), 1.0 / steps.min(SHUT_IN) as f64));
        // (all one way, it's stopped by a wall, or in a corner, and can go back)
        let shut = steps >= SHUT_IN && length(mean) < 0.25;
        self.stopped = (!shut).then_some((from, steps, mean));
        shut
    }

    /// Whether p is inside the selected object, where there's nothing to measure to, or in a crack of it (CRACK; close as
    /// bump()'s): between two surfaces, not beside one, or on one to rounding
    fn inside(p: Vec3, target: Option<&Target>, close: f64, world: &mut dyn Surroundings) -> bool {
        let Some(target) = target else { return true };
        let Some(point) = target.nearest else { return false };
        let away = sub(p, point);
        let (off, most) = (length(away), CRACK * close);
        off < most && (off == 0.0 || Self::meets(p, times(away, (most - off) / off), world).is_some())
    }

    /// How far along a straight way from a the host has the selected object's surface met (Surroundings::crossing())
    fn meets(a: Vec3, way: Vec3, world: &mut dyn Surroundings) -> Option<f64> {
        let (before, past) = world.crossing(a, add(a, way))?;
        let (before, past) = (before.abs(), past.abs());
        Some(if before > 0.0 { before / (before + past) * length(way) } else { 0.0 })
    }

    /// Whether the drone, at distance from what auto scale measures to, is nearer than close (world units, at its size:
    /// Surroundings::close()), and out to where it keeps its size then
    fn settle(&mut self, distance: f64, close: Option<f64>) {
        let Some(close) = close else {
            (self.close, self.least) = (false, None);
            return;
        };
        self.close = distance < close * (1.0 - CLOSE_SAME);
        if self.close {
            self.least = Some(close);
        } else if distance > close * (1.0 + CLOSE_SAME) {
            self.least = None;
        }
    }

    /// Stop at surface (with auto scale): a step that carried the drone through the surface auto scale measures to
    /// (the selected object's, with the Mesh setting or on a surface map: the host's crossing(); a plane with Split Axes
    /// on one axis) is taken back to halfway to it, no nearer than half the lower bound, as auto scale keeping up would
    /// have it. But a drone too big for its place (grown there by hand) still goes on toward it, by at most
    /// most_approach() of the way a step, and auto scale makes it as much smaller, unless it's as small as it may be.
    /// Whether it was taken back.
    ///
    /// (Held half the lower bound off alone, one grown to where it was nearer than that already was put back where each
    /// step began: in the dust of the Cantor Cubes or the Sierpinski it stood still in midair, at full throttle, till it
    /// was shrunk. Found by the code review of 26 December 2026; near() is the same for the maps with
    /// Surroundings::close().)
    fn stop_at_surface(
        &mut self,
        pose: &mut Pose,
        target: &Target,
        settings: &Settings,
        world: &mut dyn Surroundings,
    ) -> bool {
        if settings.auto_scale
            && !self.close
            && let Some((selection, start, moved)) = self.surface_start
            && selection == target.selection
            && start != pose.position
        {
            let end = pose.position;
            let crossing = if settings.auto_scale_mesh || target.surface_only {
                world.crossing(start, end)
            } else {
                // Only one axis measures to a plane; two to a line and three to a point, which flight can't cross
                settings.auto_scale_axes.filter(|a| a.axes.iter().filter(|&&on| on).count() == 1).and_then(|a| {
                    let k = a.axes.iter().position(|&on| on)?;
                    let mut unit = [0.0; 3];
                    unit[k] = 1.0;
                    let normal = rotate(a.rotation, unit);
                    let (s, e) = (dot(normal, sub(start, target.origin)), dot(normal, sub(end, target.origin)));
                    ((s > 0.0 && e <= 0.0) || (s < 0.0 && e >= 0.0)).then_some((s, e))
                })
            };
            if let Some((s, e)) = crossing {
                let (s, e) = (s.abs(), e.abs());
                if s + e > 0.0 {
                    let halfway = s / (s + e) / 2.0;
                    let standoff = (s - self.lower_bound(pose, settings) / 2.0) / (s + e);
                    let smaller =
                        settings.loop_factor.is_some() || settings.min_scale < pose.scale * (1.0 - CLOSE_SAME);
                    let nears = if smaller { self.most_approach() * s / (s + e) } else { 0.0 };
                    pose.position = add(start, times(sub(end, start), halfway.min(standoff).max(nears)));
                    // The object that moved over the drone took it along: shown from where it was on the object, not
                    // from its place in the world before the step, which is past the surface now
                    if let Some(before) = self.before.as_mut() {
                        before.position = add(before.position, moved);
                    }
                    return true;
                }
            }
        }
        false
    }

    /// Tidal lock: the drone turned about its camera with its flight around the selected object, so the object stays
    /// at the same angle in its view (a tidally locked moon), by how much the way to it changed since the last step;
    /// a change of more than TIDAL_LOCK_MOST, or of selection, is a jump, not flight
    fn tidal_lock(&mut self, pose: &mut Pose, drone: &mut DroneState, target: &Target, settings: &Settings) {
        let Some((measured, old)) = self.tidal else { return };
        // (its Mesh or Split Axes switched is a jump of the way too, up to a quarter turn: the add-on's key)
        if measured != (target.selection, settings.tidal_lock_mesh, settings.tidal_lock_axes) {
            return;
        }
        let new = self.tidal_direction(pose, target, settings);
        let axis = cross(old, new);
        let sin = length(axis);
        if sin == 0.0 {
            return;
        }
        let angle = sin.atan2(dot(old, new));
        // (a way that isn't a number turns nothing: it passed the test and every step after was undone)
        if angle.is_nan() || angle > TIDAL_LOCK_MOST {
            return;
        }
        let camera = pose.position;
        Self::turn_about(pose, drone, turn_by(times(axis, 1.0 / sin), angle), camera);
    }

    /// Orbit (its switch past 0): the sticks' turns this step turn the drone about the selected object's pivot too, in
    /// the camera's, the object's or the world's axes; with the camera tilted past 45 degrees (looking ahead, not down),
    /// yaw turns about the view and roll about the camera's up. The nearest surface point turns with the drone.
    fn orbit(
        &mut self,
        pose: &mut Pose,
        drone: &mut DroneState,
        target: &mut Target,
        controls: &Controls,
        settings: &Settings,
    ) {
        let c = controls.commands;
        if c.yaw_rate == 0.0 && c.pitch_rate == 0.0 && c.roll_rate == 0.0 {
            return;
        }
        let (yaw, pitch, roll) = (c.yaw_rate * STEP, c.pitch_rate * STEP, c.roll_rate * STEP);
        let euler =
            if settings.camera_tilt > std::f64::consts::FRAC_PI_4 { [pitch, -roll, -yaw] } else { [pitch, yaw, -roll] };
        let mut turn = quat_from_euler_xyz(euler);
        let axes = match settings.orbit_axes {
            OrbitAxes::Drone => Some(quat_multiply(pose.orientation, settings.camera)),
            OrbitAxes::Selected => Some(target.rotation),
            OrbitAxes::World => None,
        };
        if let Some(l) = axes.map(unit) {
            turn = quat_multiply(quat_multiply(l, turn), conj(l));
        }
        let pivot = target.pivot(pose.position);
        Self::turn_about(pose, drone, turn, pivot);
        self.arc = Some((turn, pivot));
        if let Some(n) = target.nearest.as_mut() {
            *n = add(pivot, rotate(turn, sub(*n, pivot)));
        }
    }

    /// Wrap: the camera brought back within the ranges by whole ranges, a jump (the drone's view the same in the
    /// repeating world: what's shown jumps with it). Whether it wrapped.
    fn wrap(&mut self, pose: &mut Pose, target: Option<&Target>, settings: &Settings) -> bool {
        let Some(w) = settings.wrap else { return false };
        let pivot = w.pivot.or(target.map(|t| t.origin)).unwrap_or([0.0; 3]);
        let local = rotate(conj(w.rotation), sub(pose.position, pivot));
        let mut offset = [0.0; 3];
        for k in 0..3 {
            if let Some((low, high)) = w.ranges[k] {
                let range = high - low;
                if range > 0.0 && !(low <= local[k] && local[k] <= high) {
                    offset[k] = -((local[k] - low) / range).floor() * range;
                }
            }
        }
        if offset == [0.0; 3] {
            return false;
        }
        let jump = rotate(w.rotation, offset);
        let before = pose.position;
        pose.position = add(pose.position, jump);
        if let Some(b) = self.before.as_mut() {
            b.position = add(b.position, jump);
        }
        self.arc = self.arc.map(|(turn, pivot)| (turn, add(pivot, jump)));
        let unit = settings.unit_log2 + self.relabel;
        self.jumps += 1;
        self.odometer.jump(before, pose.position, unit, 0.0);
        true
    }

    /// The readouts, every READ_STEPS steps: the altitude over what auto scale measures to (distance; with nothing
    /// selected the height over the world's Z = 0), the speed, the true scale (the drone's in the world's meters) and
    /// its change
    fn read(&mut self, pose: &Pose, distance: Option<f64>, settings: &Settings) {
        let unit = settings.unit_log2 + self.relabel;
        let scale = self.true_scale(pose, unit);
        let Some((speed, scale_speed)) = self.odometer.read(pose.position, unit, scale) else { return };
        let log2 = std::f64::consts::LOG10_2;
        let (height, below) = match distance {
            Some(d) => (d, false),
            None => (pose.position[2].abs(), pose.position[2] < 0.0),
        };
        let altitude = (height > 0.0).then(|| height.log10() + unit * log2);
        self.readings = Some(Readings { altitude, below, speed, scale: scale * log2, scale_speed });
    }

    /// The drone's true scale (log2): its scale in the world's meters, a unit 2^unit of them
    fn true_scale(&self, pose: &Pose, unit: f64) -> f64 {
        if pose.scale > 0.0 { pose.scale.log2() + unit } else { unit }
    }

    /// The air the drone flies in: thickened while it brakes (Auto Brake with the throttle at zero, or the brake
    /// control held), by (factor x 100) a second up to MAX_DRAG; the scene's own once it lets go
    fn brake(&mut self, controls: &Controls, settings: &Settings) -> f64 {
        let factor = if controls.commands.thrust == 0.0 {
            if settings.auto_brake {
                Some(settings.brake_factor)
            } else if controls.brake > 1.0 {
                Some(controls.brake)
            } else {
                None
            }
        } else {
            None
        };
        let Some(factor) = factor else {
            self.brake_density = None;
            return settings.physics.air_density;
        };
        let mut density = self.brake_density.unwrap_or(settings.physics.air_density);
        if density < MAX_DRAG {
            density *= (factor * 100.0).powf(STEP);
        }
        self.brake_density = Some(density);
        density
    }

    /// The shortest clip start Bounded allows: the default clip start at the drone's scale
    fn lower_bound(&self, pose: &Pose, settings: &Settings) -> f64 {
        settings.default_clip_start * pose.scale
    }

    /// What auto scale still owes after a scaling the limits held back by held, at most the scale limits' ratio
    /// either way (owing more is only a longer wait for nothing)
    fn owed(&self, held: f64, settings: &Settings) -> f64 {
        let most = settings.max_scale / settings.min_scale;
        // (not clamp(): limits set the wrong way round, a Max Scale under the Min Scale, made its bounds cross, and it
        // panics on that, out through the host's call. The add-on's min and max: the code review of 19 December 2026)
        held.max(1.0 / most).min(most)
    }

    /// The drone scaled by factor about pivot (None: its camera), the clip planes with it if asked (Bounded: the clip
    /// start no nearer than the lower bound). Past the scale's limits it loops about looping (the
    /// point the world repeats around: what auto scale measures to) if the scene loops and there's a selection, else
    /// is held at them. The share of factor the limits held back (1 if none).
    #[allow(clippy::too_many_arguments)]
    fn scale_about(
        &mut self,
        pose: &mut Pose,
        factor: f64,
        pivot: Option<Vec3>,
        lens_clip: bool,
        bounded: bool,
        looping: Option<Vec3>,
        settings: &Settings,
    ) -> f64 {
        let below = pose.scale * factor < settings.min_scale;
        let above = pose.scale * factor > settings.max_scale;
        if (below || above)
            && let (Some(origin), Some(loop_factor)) = (looping, settings.loop_factor)
            && loop_factor > 1.0
            && factor.is_finite()
            && factor > 0.0
        {
            // As many loops as it takes to get within the limits, then the scaling that was about to happen
            let loops = if below {
                (settings.min_scale / (pose.scale * factor)).log(loop_factor).ceil()
            } else {
                -(pose.scale * factor / settings.max_scale).log(loop_factor).ceil()
            };
            self.loop_by(pose, loop_factor.powf(loops), origin, settings);
            return self.scale_about(pose, factor, pivot, lens_clip, bounded, None, settings);
        }
        let mut applied = factor;
        if below {
            applied = settings.min_scale / pose.scale;
        } else if above {
            applied = settings.max_scale / pose.scale;
        }
        if let Some(p) = pivot {
            pose.position = add(p, times(sub(pose.position, p), applied));
        }
        pose.scale *= applied;
        if lens_clip {
            if bounded {
                // Scaled with the drone too, never nearer than the lower bound: kept where it was, scaling the drone
                // down left it far out in the drone's own meters, cutting away everything near
                self.clip_start = self.lower_bound(pose, settings).max(self.clip_start * applied);
            } else {
                self.clip_start *= applied;
            }
            self.clip_end *= applied;
        }
        factor / applied
    }

    /// The drone scaled by hand by applied: with the camera (Scale Camera), or its own size takes that back
    fn keep_camera(&mut self, applied: f64, with_it: bool) {
        if !with_it {
            self.camera /= applied;
        }
    }

    /// A loop: the drone scaled by factor about origin, the clip planes with it, a jump (what's shown jumps with it,
    /// the odometer leaves it out); in a world that goes deeper, a unit is factor times fewer meters
    fn loop_by(&mut self, pose: &mut Pose, factor: f64, origin: Vec3, settings: &Settings) {
        let moved = |p: Vec3| add(origin, times(sub(p, origin), factor));
        let before = pose.position;
        pose.position = moved(pose.position);
        pose.scale *= factor;
        self.clip_start *= factor;
        self.clip_end *= factor;
        if let Some(b) = self.before.as_mut() {
            b.position = moved(b.position);
            b.scale *= factor;
        }
        self.arc = self.arc.map(|(turn, pivot)| (turn, moved(pivot)));
        let scale_change = if settings.loops_go_deeper {
            self.relabel -= factor.log2();
            0.0
        } else {
            factor.log2()
        };
        let unit = settings.unit_log2 + self.relabel;
        self.jumps += 1;
        self.odometer.jump(before, pose.position, unit, scale_change);
        self.looped = true;
    }

    /// Auto scale's reference after a step's zoom by applied took the distance to a surface from old to new: the
    /// distance the zoom would have left the drone at had it not flown since the zoom was held, so what it did fly is
    /// what auto scale owes once it's let go. A zoom takes a distance d to applied d and moves the surface by some
    /// more, the same wherever the drone is over it: from the reference as from the distance. (By new / old, the
    /// add-on's, each step's move counted as a share of a distance the drone had meanwhile flown close to: held at a
    /// surface for a second, the shares of it multiplied up to thousands, and the drone was left that much too big or
    /// too small: the hunt of 22 December 2026.) Zoomed into the surface, there's no such distance: never under
    /// LEAST_ZOOMED of what the zoom's factor alone makes it, or the drone's own distance where that's nearer still (a
    /// zoom alone takes it there, and it's no flight).
    fn zoom_reference(&mut self, reference: f64, old: f64, new: f64, applied: f64) -> f64 {
        let by_factor = reference / self.zoomed_apart * applied;
        let moved = (new + applied * (reference - old)).max((by_factor * LEAST_ZOOMED).min(new));
        self.zoomed_apart = moved / by_factor;
        if self.zoomed_apart.is_finite() && self.zoomed_apart > 0.0 {
            return moved;
        }
        self.zoomed_apart = 1.0;
        by_factor
    }

    /// Auto scale: the drone's scale kept in step with its distance from what it measures to, since the selection
    /// (the reference); nothing while the zoom control is held. A drone on it as it's selected (ON_SURFACE) keeps its size
    /// out to LEAST_START, as if it had started that far off: in step from the first distance over 0, one taking off
    /// from exactly on a surface was millions of times its size a third of a second later. With Ahead First it's ahead_first()
    /// that says how much of that it's scaled by, for the way it flew this step
    fn auto_scale(
        &mut self,
        pose: &mut Pose,
        (way, target, distance): (Vec3, &Target, f64),
        controls: &Controls,
        settings: &Settings,
        looping: Option<Vec3>,
        world: &mut dyn Surroundings,
    ) {
        let Some(reference) = self.reference else {
            // The flight's first distance: Max Distance From the Start's (LEAST_START from on it: capped at next to
            // nothing, the drone would never shrink again but that near)
            if self.start.is_none() {
                self.start = Some(Self::starts_at(pose, distance));
            }
            self.reference = Some(distance);
            self.near_start = (distance < ON_SURFACE * pose.scale).then_some(1.0);
            self.zoomed_apart = 1.0;
            self.remainder = 1.0;
            self.eased = 1.0;
            self.carry = 1.0;
            return;
        };
        if controls.zoom != 1.0 {
            return;
        }
        // (Within a clip start of what it measures to, it goes on in step too: the user grows the drone past there by hand,
        // the object inside the clip start, and it used to be shrunk back to it, the scale control held at it)
        // (taking off from a surface, and too big for its place, it's as without Ahead First; switched off, that lasts till
        // the drone's in step again)
        let eases =
            (settings.auto_scale_ahead_first || self.eased != 1.0) && self.near_start.is_none() && self.least.is_none();
        if (distance == reference && !(eases && way != [0.0; 3])) || distance == 0.0 {
            return;
        }
        if reference == 0.0 {
            self.reference = Some(distance);
            return;
        }
        let (mut old, mut new) = (reference, distance);
        // From on it: in step below the furthest it has been, its size kept from there out to LEAST_START (at the size it
        // had there), in step again past it
        if let Some(furthest) = self.near_start {
            let on = self.on_surface(pose);
            (old, new) = (old.max(on), new.max(on));
            self.near_start = if new <= old * furthest {
                Some(old * furthest / new)
            } else {
                let least = LEAST_START * pose.scale * furthest;
                old = old.max(new.min(least) / furthest);
                (new < least).then_some(1.0)
            };
        }
        // Too big for its place, the drone keeps its size, out to where it no longer is
        if let Some(least) = self.least {
            (old, new) = (old.max(least), new.max(least));
            self.near_start = None;
        }
        // Max Distance: past it, the distance the drone is kept in step with is held at it, so its scale holds out there
        // and goes on from it once back within (flown out of an object, its scale and speed grew without end)
        let most = if settings.auto_scale_max_at_start {
            self.start.unwrap_or(0.0)
        } else {
            settings.auto_scale_max_distance * self.carry
        };
        if most > 0.0 {
            (old, new) = (old.min(most), new.min(most));
            if old == new && !eases {
                self.reference = Some(distance);
                return;
            }
        }
        let factor =
            if eases { self.ahead_first(pose, way, target, (old, new), distance, settings, world) } else { new / old };
        let held = self.scale_about(pose, factor * self.remainder, None, true, false, looping, settings);
        self.remainder = self.owed(held, settings);
        self.reference = Some(distance);
    }

    /// Ahead First (ahead.rs): how many times its size a step's flight (way) makes the drone, where auto scale would have it
    /// new / old times that, and keeps what it's short of auto scale's size (eased). Switched off, it's auto scale's, and
    /// what it's short of it paid back within about a height flown.
    #[allow(clippy::too_many_arguments)]
    fn ahead_first(
        &mut self,
        pose: &Pose,
        way: Vec3,
        target: &Target,
        (old, new): (f64, f64),
        distance: f64,
        settings: &Settings,
        world: &mut dyn Surroundings,
    ) -> f64 {
        let flown = length(way);
        // (by more than it flew: what it measures to moved, or is drawn finer now, or a zoom was let go. At once, all of that,
        // but for what it's ahead of it already: bigger than auto scale had it beside something, it grew by all of a zoom's
        // flight once more, past Max Distance's size. And not clamp(), which panics where there's no number between the
        // two: owed())
        let by_flight = new.max(old - flown).min(old + flown);
        let by_itself = new / by_flight;
        let eased = self.eased * by_itself;
        let moved = if by_itself > 1.0 { eased.min(by_itself).max(1.0) } else { eased.max(by_itself).min(1.0) };
        self.eased = eased / moved;
        let change = by_flight / old;
        let owed = self.eased * change;
        let height = old * by_itself / self.eased;
        let size = if !(flown > 0.0) {
            1.0
        } else if settings.auto_scale_ahead_first {
            let fixed = target.fixed(settings.auto_scale_mesh);
            let ahead = feel(distance / height, |t| {
                let p = add(pose.position, times(way, t * height / flown));
                let off = |target: &Target| self.distance(&Pose { position: p, ..*pose }, target, settings);
                // (nothing measured there: it's on the surface, or in it)
                (if fixed { off(target) } else { world.look(p).as_ref().map_or(0.0, off) }) / height
            });
            let away = ((distance - self.reference.unwrap_or(distance)) / flown).clamp(0.0, 1.0);
            let smoothing = settings.auto_scale_side_smoothing.max(1.0);
            let size = Step { flown: flown / height, ahead, away, change, owed, smoothing }.size();
            let keep = BESIDE * settings.default_clip_start;
            let keep = world.close().map_or(keep, |close| keep.max(BESIDE_CLOSE * close)) * pose.scale;
            size.min((distance / keep).max(change.min(1.0)).max(owed))
        } else {
            let paid = -(-flown / height / PAID_IN).exp_m1();
            if self.eased.ln().abs() * (1.0 - paid) < PAID { owed } else { change * self.eased.powf(paid) }
        };
        self.eased = owed / size;
        if !(self.eased.is_finite() && self.eased > 0.0) {
            self.eased = 1.0;
            return new / old;
        }
        moved * size
    }

    /// Lens clip: the clip start moved by the control (Bounded: only as far as a little short of what auto scale
    /// measures to, or of the clip end where that's nearer, never nearer than the lower bound; else with the clip end
    /// too)
    fn lens_clip(&mut self, distance: Option<f64>, controls: &Controls, settings: &Settings, pose: &Pose) {
        if controls.lens_clip == 1.0 {
            return;
        }
        let mut factor = controls.lens_clip.powf(STEP);
        if settings.bounded {
            let lower = self.lower_bound(pose, settings);
            // (what's past the clip end isn't drawn: pushed toward it, the clip start went past the clip end, and nothing
            // was drawn at all)
            let reach = distance.unwrap_or(0.0).min(self.clip_end * (1.0 - BOUNDED_BUFFER));
            let lens_distance = reach - self.clip_start;
            let new_length = self.clip_start + (lens_distance - lens_distance / factor);
            let upper = reach * (1.0 - BOUNDED_BUFFER);
            if distance.is_some() && upper > lower {
                if controls.lens_clip > 1.0 || new_length <= upper {
                    factor = lower.max(new_length) / self.clip_start;
                }
            } else {
                let shrink = factor.min(1.0 / factor);
                factor = (lower / self.clip_start).max(shrink);
            }
        } else {
            self.clip_end *= factor;
        }
        self.clip_start *= factor;
    }
}
