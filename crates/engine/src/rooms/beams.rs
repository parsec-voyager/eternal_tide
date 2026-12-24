//! The rooms' beams as something solid: a bar with eight sides along every line where two walls meet, the same all
//! round it, so each of the four rooms there has a quarter of it. How far its surface is, and a room's share of it as
//! triangles, to draw in every room (sight.rs).
//!
//! A side is as far from the beam's middle line all along it, which in curved space bends it: no flat strip does that.
//! So it's drawn in parts, as many as it takes for the picture to be right.

use super::{Place, Point, Room, SAME, Space, dot, length};
use crate::chart::V3;
use std::f64::consts::FRAC_1_SQRT_2;

/// The three sides of a beam a room sees, by how much of their way out is square to each of the beam's two walls: along
/// one wall, between them, along the other
const SIDES: [[f64; 2]; 3] = [[1.0, 0.0], [FRAC_1_SQRT_2, FRAC_1_SQRT_2], [0.0, 1.0]];

/// Half a side's width over how far it is from the middle line: tan 22.5 degrees
const HALF_SIDE: f64 = std::f64::consts::SQRT_2 - 1.0;

/// The most steps of a ray: one that grazes a beam all along it stops there
const MOST_STEPS: usize = 4096;

/// Every beam of the rooms, as thick
#[derive(Clone, Copy, Debug)]
pub struct Beams {
    /// How far a side's middle is from the beam's middle line, as the points' numbers have it (in curved space its sinh)
    half: f64,
}

/// The beams' surface from a place: how far, and the straight way to the nearest point of it along the place's own x, y
/// and z (as long as it's far). Inside a beam the distance is negative, the way the one out through the nearest side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub distance: f64,
    pub way: V3,
}

/// A room's share of its beams, in triangles: the corners as the room's own points (x, y and z: w follows from them),
/// the way out of the beam at each, and three corners a triangle
#[derive(Clone, Debug, Default)]
pub struct Drawn {
    pub corners: Vec<V3>,
    pub out: Vec<V3>,
    pub triangles: Vec<u32>,
}

impl Beams {
    /// Beams whose sides' middles are half from their middle lines (as far as the room's lengths are measured)
    pub fn new(space: Space, half: f64) -> Beams {
        Beams { half: if space == Space::Curved { half.sinh() } else { half } }
    }

    /// The point beside a beam's middle line, from its foot there: x from the first of its walls and y from the second,
    /// into the room
    fn beside(room: &Room, beam: &[usize; 2], foot: &Point, [x, y]: [f64; 2]) -> Point {
        let (a, b) = (room.across(beam[0]), room.across(beam[1]));
        let along = if room.space == Space::Curved { (1.0 + x * x + y * y).sqrt() } else { 1.0 };
        std::array::from_fn(|k| along * foot[k] - x * a[k] - y * b[k])
    }

    /// How far the nearest beam's surface is from the place, always one of its own room's ([`Place::beam`])
    pub fn surface(&self, room: &Room, place: &Place) -> Surface {
        let at = &place.pose[3];
        // How much shorter a line square to a wall gets as it nears it, across it
        let w = |x: f64| if room.space == Space::Curved { (1.0 + x * x).sqrt() } else { 1.0 };
        let mut near = (f64::INFINITY, false, room.beams[0], [0.0; 2]);
        for beam in &room.beams {
            // From each wall, and so from each side: a side's own plane is the walls' turned round the beam
            let (x, y) = (-dot(&room.walls[beam[0]], at), -dot(&room.walls[beam[1]], at));
            let out = SIDES.map(|[a, b]| a * x + b * y - self.half);
            let inside = out.iter().all(|&o| o <= 0.0);
            for ([a, b], out) in SIDES.into_iter().zip(out) {
                if !inside && out <= 0.0 {
                    continue;
                }
                let most = HALF_SIDE * self.half;
                let along = ((a * y - b * x) * w(self.half) / w(out + self.half)).clamp(-most, most);
                let to = [a * self.half - b * along, b * self.half + a * along];
                // (how far apart the two are across the beam, near enough to tell which is nearest: by the lengths of
                // the straight lines through the space the numbers are of)
                let (dx, dy) = (to[0] - x, to[1] - y);
                let dw = if room.space == Space::Curved { w(to[0].hypot(to[1])) - w(x.hypot(y)) } else { 0.0 };
                let square = dx * dx + dy * dy - dw * dw;
                if (inside && !near.1) || (inside == near.1 && square < near.0) {
                    near = (square, inside, *beam, to);
                }
            }
        }
        let (_, inside, beam, to) = near;
        let way = place.way(room, &Beams::beside(room, &beam, &room.foot(&beam, at), to));
        Surface { distance: if inside { -length(way) } else { length(way) }, way }
    }

    /// The first beam a straight ray from the place meets, going way (1 long, along the place's own x, y and z), no
    /// farther than most: how far, and the place there. A ray that passes a beam nearer than fine (an angle, as seen
    /// from the start) meets it.
    pub fn ray(&self, room: &Room, from: &Place, way: V3, most: f64, fine: f64) -> Option<(f64, Place)> {
        let (mut place, mut far) = (from.clone(), 0.0_f64);
        for _ in 0..MOST_STEPS {
            // (no beam is nearer than the surface, whatever the way: so far on, the ray can't have met one)
            let near = self.surface(room, &place).distance;
            let across = if room.space == Space::Curved { far.sinh() } else { far };
            if near <= fine * across {
                return Some((far, place));
            }
            far += near;
            if far.is_nan() || far > most {
                return None;
            }
            place.step(room, way.map(|x| near * x));
        }
        None
    }

    /// A room's share of its beams, each of its sides in so many parts along it
    pub fn drawn(&self, room: &Room, parts: usize) -> Drawn {
        let n = room.walls.len();
        let mut drawn = Drawn::default();
        for beam in &room.beams {
            let ends: Vec<Point> = (0..n)
                .filter(|k| room.meet[beam[0] * n + k] && room.meet[beam[1] * n + k])
                .map(|k| room.foot(&[beam[0], beam[1], k], &SAME[3]))
                .collect();
            for (s, [a, b]) in SIDES.into_iter().enumerate() {
                // (a side that lies across a wall is half this room's, half the next one's)
                let (from, to) = [(0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)][s];
                let first = drawn.corners.len() as u32;
                for part in 0..=parts {
                    let t = part as f64 / parts as f64;
                    let between: Point = std::array::from_fn(|k| (1.0 - t) * ends[0][k] + t * ends[1][k]);
                    let foot = room.foot(beam, &between);
                    for edge in [from, to] {
                        let along = edge * HALF_SIDE * self.half;
                        let p =
                            Beams::beside(room, beam, &foot, [a * self.half - b * along, b * self.half + a * along]);
                        // The way out of the side: square to its plane, less what of that isn't a way at the point
                        let (i, j) = (room.across(beam[0]), room.across(beam[1]));
                        let square: Point = std::array::from_fn(|k| -a * i[k] - b * j[k]);
                        let off = if room.space == Space::Curved { room.space.product(&square, &p) } else { 0.0 };
                        let out: Point = std::array::from_fn(|k| square[k] + off * p[k]);
                        let size = room.space.product(&out, &out).sqrt();
                        drawn.corners.push([p[0], p[1], p[2]]);
                        drawn.out.push([out[0] / size, out[1] / size, out[2] / size]);
                    }
                }
                for part in 0..parts as u32 {
                    let c = first + 2 * part;
                    drawn.triangles.extend([c, c + 1, c + 2, c + 1, c + 3, c + 2]);
                }
            }
        }
        drawn
    }
}
