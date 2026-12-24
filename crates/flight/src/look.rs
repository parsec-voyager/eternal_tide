//! A beginner's view: turned at once as far as the hand says (a mouse's, a stick's, a headset's step), and kept level
//! over the ground below, whatever the shape: the way up is eased round as the drone flies over it, the view carried
//! with it, so a flight round a ball or a torus keeps its horizon. The drone isn't flown by turning: its thrust is
//! pointed (the "thrust_x", "thrust_y" and "thrust_z" of Drone::frame()'s overrides).

use crate::V3;
use eternal_return_core::features::{MOST_FRAME, cross, dot, length, rotate, turn_by, unit};
use eternal_return_core::physics::{Quat, quat_multiply, rotation_matrix};

/// How long the view takes to come most of the way (1 - 1/e) level, and the way up most of the way round to the ground's
/// own (s). A mesh's ground turns at once where its nearest face changes: any faster, each edge flown over shows as a
/// jerk of the horizon
pub const LEVEL_TIME: f64 = 0.6;

/// The view as the hand has turned it: the way up it's level with (None till there's ground), how far it's tipped from
/// level (rad, up positive), and whether the drone has been flown before without it (then the view comes level; a new
/// drone's starts so)
#[derive(Debug, Clone, Copy, Default)]
pub struct Look {
    up: Option<V3>,
    tip: f64,
    flown: bool,
}

/// a's part across the unit n, at unit length (None where it has none)
fn across(a: V3, n: V3) -> Option<V3> {
    let along = dot(a, n);
    let flat = [a[0] - along * n[0], a[1] - along * n[1], a[2] - along * n[2]];
    let size = length(flat);
    (size > 1e-3).then(|| flat.map(|x| x / size))
}

/// A camera's right, up and back in the world
fn axes(camera: Quat) -> [V3; 3] {
    let r = rotation_matrix(camera);
    [0, 1, 2].map(|k| [r[0][k], r[1][k], r[2][k]])
}

/// The share of a turn, the shorter way round
fn share_of(turn: Quat, share: f64) -> Quat {
    let turn = if turn[0] < 0.0 { turn.map(|x| -x) } else { turn };
    let axis = [turn[1], turn[2], turn[3]];
    let sin = length(axis);
    if sin < 1e-12 { [1.0, 0.0, 0.0, 0.0] } else { turn_by(axis.map(|x| x / sin), 2.0 * share * sin.atan2(turn[0])) }
}

impl Look {
    /// What a drone flown without it (a pilot's) leaves for when it's flown with it again
    pub fn flown() -> Look {
        Look { flown: true, ..Look::default() }
    }

    /// The turn (world axes, about the camera) of a frame of dt for a camera turned as `camera`: by so far to the right
    /// and up (rad), then toward level over the ground whose way up is `ground` (None: none to be level with; the last
    /// there was, if any), tipped no more than `most` from it (0: all level, a headset's, whose wearer tips their head)
    pub fn turn(&mut self, camera: Quat, by: [f64; 2], ground: Option<V3>, most: f64, dt: f64) -> Quat {
        let [right, rise] = by.map(|x| if x.is_finite() { x } else { 0.0 });
        let ground = ground.filter(|g| g.iter().all(|x| x.is_finite())).and_then(|g| {
            let size = length(g);
            (size > 0.0).then(|| g.map(|x| x / size))
        });
        let share = -(-dt.clamp(0.0, MOST_FRAME) / LEVEL_TIME).exp_m1();
        let Some(ground) = ground.or(self.up) else {
            let [across, up, _] = axes(camera);
            return unit(quat_multiply(turn_by(across, rise), turn_by(up, -right)));
        };
        // The way up a share further round to the ground's own, the view carried with it
        let old = self.up.unwrap_or(ground);
        let axis = cross(old, ground);
        let sin = length(axis);
        let (axis, angle) = if sin > 1e-9 {
            (axis.map(|x| x / sin), sin.atan2(dot(old, ground)))
        } else {
            // (right over: round the view's own right)
            let across = across(axes(camera)[0], old).unwrap_or([1.0, 0.0, 0.0]);
            (across, if dot(old, ground) < 0.0 { std::f64::consts::PI } else { 0.0 })
        };
        let carry = turn_by(axis, share * angle);
        let up = rotate(carry, old);
        let up = up.map(|x| x / length(up));
        let mut turn = quat_multiply(turn_by(up, -right), carry);
        // Up and down about the view's own right, no further than it may tip
        let seen = axes(quat_multiply(turn, camera));
        let first = self.up.is_none();
        let from = if first { (-dot(seen[2], up)).clamp(-1.0, 1.0).asin().clamp(-most, most) } else { self.tip };
        self.tip = (from + rise).clamp(-most, most);
        turn = quat_multiply(turn_by(seen[0], self.tip - from), turn);
        self.up = Some(up);
        // Then level: the view the same way round, tipped as the hand has it, its right along the ground
        let [_, over, back] = axes(quat_multiply(turn, camera));
        let view = back.map(|x| -x);
        let steep = if dot(view, up) < 0.0 { over } else { over.map(|x| -x) };
        if let Some(ahead) = across(view, up).or_else(|| across(steep, up)) {
            let (sin, cos) = self.tip.sin_cos();
            let right = cross(ahead, up);
            let back = [0, 1, 2].map(|k| -(cos * ahead[k] + sin * up[k]));
            let level = quaternion([right, cross(back, right), back]);
            let camera = quat_multiply(turn, camera);
            let left = quat_multiply(level, [camera[0], -camera[1], -camera[2], -camera[3]]);
            // (a new drone's view starts level)
            let share = if first && !self.flown { 1.0 } else { share };
            turn = quat_multiply(share_of(left, share), turn);
        }
        self.flown = true;
        unit(turn)
    }
}

/// The turn whose matrix has these columns (right, up and back: at right angles, of unit length)
fn quaternion([x, y, z]: [V3; 3]) -> Quat {
    let trace = x[0] + y[1] + z[2];
    // (from the largest of the four, so none is divided by next to nothing)
    let q = if trace > 0.0 {
        [1.0 + trace, y[2] - z[1], z[0] - x[2], x[1] - y[0]]
    } else if x[0] >= y[1] && x[0] >= z[2] {
        [y[2] - z[1], 1.0 + x[0] - y[1] - z[2], x[1] + y[0], z[0] + x[2]]
    } else if y[1] >= z[2] {
        [z[0] - x[2], x[1] + y[0], 1.0 + y[1] - x[0] - z[2], y[2] + z[1]]
    } else {
        [x[1] - y[0], z[0] + x[2], y[2] + z[1], 1.0 + z[2] - x[0] - y[1]]
    };
    unit(q)
}
