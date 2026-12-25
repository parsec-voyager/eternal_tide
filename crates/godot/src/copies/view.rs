//! What of a batch is outside the view left out of what's drawn: nearly half of a forest's triangles round a drone in
//! it, and a headset's GPU works each corner out whether it shows or not (The Forest, in the headset, 25 December 2026:
//! a million triangles out of view took 4 thousandths of a second a frame).
//!
//! A batch is picked for a view as well as an eye. Each solid has the least that view must turn before any of it shows,
//! and lies among a level's instances by that, in a few bands: a MultiMesh draws so many of its instances from the first
//! on, so a frame draws the bands its view may have turned to by then, and nothing's sent again for it. A view that has
//! turned far has the next batch picked.

use crate::drone::map_axes;
use crate::frames::view::{Lens, turned};
use eternal_return_engine::chart::V3;
use godot::prelude::Vector3;

/// The first band's solids show once the view has turned by this much (rad): the margin every frame needs
/// (frames/view.rs's MARGIN) and a little more; each other's by so much more; and the last has all the rest
const FIRST: f64 = 5.0 * DEGREE;
const STEP: f64 = 3.0 * DEGREE;
const DEGREE: f64 = std::f64::consts::PI / 180.0;
pub(super) const BANDS: usize = 14;
/// The next batch is asked for once the view has turned by this much from the last one's
pub(super) const TURN: f64 = 10.0 * DEGREE;

/// What's round in a ball so many times as wide as it's far is told by that ball
const SMALL: f64 = 0.05;

/// How many of some instances are in a band or in one before it
pub(super) type Ends = [usize; BANDS];

/// The view a batch is picked for, both eyes' as one, told from the batch's eye
#[derive(Clone, Copy)]
pub(super) struct Aim {
    axes: [[f32; 3]; 3],
    half: [f64; 2],
    /// Its sides, each by the way in from it, square to it (the map's axes)
    sides: [V3; 4],
    /// How far from the batch's eye the view's eyes may be (map units)
    pub off: f64,
}

impl Aim {
    pub fn new(lens: &Lens, off: f64) -> Aim {
        let [across, up, back] = lens.axes;
        let side = |axis: [f64; 3], sign: f64, half: f64| {
            let (sin, cos) = half.sin_cos();
            let [x, y, z] = [0, 1, 2].map(|k| (sign * cos * axis[k] - sin * back[k]) as f32);
            map_axes(Vector3::new(x, y, z))
        };
        let [wide, high] = lens.half;
        Aim {
            axes: lens.axes.map(|axis| axis.map(|x| x as f32)),
            half: lens.half,
            sides: [side(across, 1.0, wide), side(across, -1.0, wide), side(up, 1.0, high), side(up, -1.0, high)],
            off,
        }
    }

    /// How far another view has turned from it (rad), what it sees more of on a side counted too
    pub fn turned(&self, lens: &Lens) -> f64 {
        let axes = lens.axes.map(|axis| axis.map(|x| x as f32));
        let wider = (0..2).map(|k| lens.half[k] - self.half[k]).fold(0.0, f64::max);
        turned(&axes, &self.axes) as f64 + wider
    }

    /// The band of what's between two balls and of the balls (each its middle from the batch's eye, and its radius)
    pub fn band(&self, balls: [(V3, f64); 2]) -> usize {
        // (nearly all of a tree's solids are small as they're seen: one ball round both does, in a fourth of the time)
        let [(first, wide), (second, narrow)] = balls;
        let middle = [0, 1, 2].map(|k| 0.5 * (first[k] + second[k]));
        let half = [0, 1, 2].map(|k| first[k] - middle[k]);
        let (radius, far) = (dot(&half, &half).sqrt() + wide.max(narrow) + self.off, dot(&middle, &middle).sqrt());
        if radius < SMALL * far && far.is_finite() {
            let out = self.sides.iter().map(|side| -dot(side, &middle)).fold(0.0, f64::max);
            // (an angle that small is its sine and next to nothing more)
            return band_of(if out > radius { (out / far).min(1.0).asin() - 1.001 * radius / far } else { 0.0 });
        }
        band_of(self.sides.iter().map(|side| self.beyond(side, balls)).fold(0.0, f64::max))
    }

    /// How far a side must turn before it has any of that in (rad, 0: it has some)
    fn beyond(&self, side: &V3, balls: [(V3, f64); 2]) -> f64 {
        balls.iter().fold(f64::INFINITY, |least, (middle, radius)| {
            let (out, far, radius) = (-dot(side, middle), dot(middle, middle).sqrt(), radius + self.off);
            // (round the eyes, or as good as endless: any view may have it)
            let outside = out > radius && far.is_finite();
            least.min(if outside { (out / far).min(1.0).asin() - (radius / far).asin() } else { 0.0 })
        })
    }
}

fn dot(a: &V3, b: &V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The band of what shows once the view has turned by so much (rad), and the last one a view that has turned by so much,
/// its margin counted, has to draw
pub(super) fn band_of(turn: f64) -> usize {
    if turn < FIRST { 0 } else { 1 + ((turn - FIRST) / STEP).min((BANDS - 2) as f64) as usize }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers from 0 to 1, the same each time
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 33) as f64 / (1u64 << 31) as f64
        }

        /// A way at all, of length 1
        fn way(&mut self) -> [f64; 3] {
            loop {
                let way = [0; 3].map(|_| 2.0 * self.roll() - 1.0);
                let length = way.iter().map(|x| x * x).sum::<f64>().sqrt();
                if length > 0.1 && length < 1.0 {
                    return way.map(|x| x / length);
                }
            }
        }
    }

    /// v turned about a way
    fn turned_about(way: [f64; 3], angle: f64, v: [f64; 3]) -> [f64; 3] {
        let (sin, cos) = angle.sin_cos();
        let along = (0..3).map(|k| way[k] * v[k]).sum::<f64>();
        let cross = [0, 1, 2].map(|k| way[(k + 1) % 3] * v[(k + 2) % 3] - way[(k + 2) % 3] * v[(k + 1) % 3]);
        [0, 1, 2].map(|k| cos * v[k] + sin * cross[k] + (1.0 - cos) * along * way[k])
    }

    fn lens(axes: [[f64; 3]; 3], half: [f64; 2]) -> Lens {
        Lens { eye: [0.0; 3], axes, half, apart: 0.0 }
    }

    #[test]
    fn whatever_a_turned_view_sees_is_in_the_bands_it_draws() {
        let mut dice = Dice(1);
        let upright = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let (mut seen, mut spared) = (0, 0);
        for _ in 0..20_000 {
            let (way, angle) = (dice.way(), 6.0 * dice.roll());
            let axes = upright.map(|axis| turned_about(way, angle, axis));
            let half = [0.3 + dice.roll(), 0.3 + 0.8 * dice.roll()];
            let aim = Aim::new(&lens(axes, half), 0.2);
            // Another view, turned from that one and maybe wider, its eye a little off
            let (way, angle) = (dice.way(), 0.8 * dice.roll());
            let axes = axes.map(|axis| turned_about(way, angle, axis));
            let half = half.map(|half| half + 0.1 * (dice.roll() - 0.5));
            let eye = dice.way().map(|x| 0.2 * x);
            let turn = aim.turned(&lens(axes, half));
            // Two balls, near each other as a twig's are or not, and a point of what's between them
            let (first, long, radius) = (dice.way().map(|x| 9.0 * x), if dice.roll() < 0.5 { 0.3 } else { 6.0 }, 0.5);
            let (way, radii) = (dice.way(), [0; 2].map(|_| radius * dice.roll() * long / 6.0));
            let balls = [(first, radii[0]), ([0, 1, 2].map(|k| first[k] + long * way[k]), radii[1])];
            let (share, out) = (dice.roll(), dice.way());
            let part = |a: f64, b: f64| a + share * (b - a);
            let radius = part(balls[0].1, balls[1].1);
            let at = [0, 1, 2].map(|k| part(balls[0].0[k], balls[1].0[k]) + radius * out[k] - eye[k]);
            let [across, up, back] = axes.map(|axis| (0..3).map(|k| axis[k] * at[k]).sum::<f64>());
            let inside = back < 0.0 && across.abs() < -back * half[0].tan() && up.abs() < -back * half[1].tan();
            let told =
                balls.map(|(at, radius)| (map_axes(Vector3::new(at[0] as f32, at[1] as f32, at[2] as f32)), radius));
            let drawn = aim.band(told) <= band_of(turn + 1e-3);
            assert!(drawn || !inside, "a point in the view isn't drawn: {balls:?}, turned {turn}");
            seen += inside as usize;
            spared += !drawn as usize;
        }
        assert!(seen > 1000 && spared > 4000, "{seen} seen and {spared} left out of 20,000");
    }

    #[test]
    fn a_view_that_hasnt_turned_draws_the_first_band() {
        assert_eq!([0.0, FIRST - 1e-9, FIRST, FIRST + STEP].map(band_of), [0, 0, 1, 2]);
        assert_eq!([3.0, f64::INFINITY].map(band_of), [BANDS - 1; 2]);
    }
}
