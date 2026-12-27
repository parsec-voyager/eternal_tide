//! Endless rooms: one room mirrored across its own walls without end, flown from inside. Any room will do whose walls
//! meet only at right angles, in flat space (a box) or in curved (hyperbolic) space, which has many more (the regular
//! dodecahedron with four rooms round each beam). Four rooms then fit round every beam, the walls run on from room to
//! room as endless ones, and each room has the same rooms round it, mirrored or not.
//!
//! - [`Room`]: the room from its walls, checked: which walls meet, the beams where they do, and the rooms round it
//!   ([`Room::around`]).
//! - [`Address`]: which room, from the walls crossed to get there from the first one: exact at any distance.
//! - [`Place`]: where the drone is: a room's address and a pose inside that room. A move that passes a wall goes on in
//!   the next room ([`Place::step`]), so the numbers stay a room's size however far it flies.
//! - [`Place::beam`]: the nearest beam and the straight way to it, always one of the drone's own room's.
//! - [`beams::Beams`]: the beams as something solid: how far their surface is, and a room's share of it to draw.
//! - [`marks::Mark`]: a point of a room kept however far the drone flies on, and the straight way to it: what a click
//!   points at ([`beams::Beams::ray`]) for orbit to go round ([`marks::Seen::drawn`]), and the first room's middle, the
//!   way home.
//! - [`sight::Sight`]: which rooms are in view, and what takes each one's points to where the eye has them.
//!
//! The math: a point is four numbers, x, y, z and w. In flat space w is 1. In curved space, measured in the space's own
//! bend radius, the point a distance d from the room's middle along a unit vector u is (sinh(d) u, cosh(d)), so
//! w^2 - x^2 - y^2 - z^2 is 1 (the hyperboloid model). Straight lines, walls and moves are then all linear, and one
//! code does both spaces: a wall is four numbers too, whose dot product with a point is 0 on it, less inside and more
//! beyond (the sinh of the distance, or in flat space the distance), and moves and mirror images are 4 x 4 matrices.
//!
//! Beyond a wall lies the mirror image, so a place there is the mirrored place in the next room: that's all crossing a
//! wall does. It also makes the nearest beam the room's own: mirrored back in, wall by wall, a beam of any other room
//! lands on one of this room's, and a mirror never takes a point inside farther from what was beyond it.

pub mod beams;
pub mod marks;
pub mod sight;

use crate::chart::V3;

/// A point, or a way at one: x, y, z and w
pub type Point = [f64; 4];

/// A 4 x 4 matrix by its columns. As a pose: three ways at right angles to each other, then the place they're at
pub type Pose = [Point; 4];

const SAME: Pose = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// How far off a right angle (its cosine) two walls may be, for a map file's rounded numbers
const SQUARE: f64 = 1e-9;

/// How far past a wall a place is before it's the next room's, of how far the farthest wall is: once across it's this
/// far inside, so rounding (some 1e-16) can't hand a drone hovering in a window or at a corner back and forth, or for
/// ever
const PAST: f64 = 1e-12;

/// The longest move, in parts a room's size or so ([`Room::part`]); what's over is left out (some thousand rooms in one
/// step is no flight, and an endless one would never return)
const MOST_PARTS: f64 = 4096.0;

fn dot(a: &Point, b: &Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

fn length(v: V3) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// a's matrix after b's
fn times(a: &Pose, b: &Pose) -> Pose {
    b.map(|column| std::array::from_fn(|row| (0..4).map(|k| a[k][row] * column[k]).sum()))
}

/// The space the rooms fill
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    /// Lengths in any unit
    Flat,
    /// Hyperbolic space, lengths in its bend radius
    Curved,
}

impl Space {
    /// The product that's kept by every move, for ways at a point (and, curved, for points: -1 of one with itself)
    pub fn product(self, a: &Point, b: &Point) -> f64 {
        let flat = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        if self == Space::Curved { flat - a[3] * b[3] } else { flat }
    }

    /// How far a point is whose x, y and z, seen from the middle, are this long
    fn distance(self, long: f64) -> f64 {
        if self == Space::Curved { long.asinh() } else { long }
    }

    /// The move from the middle straight along by, whose length is how far, turning nothing
    fn straight(self, by: V3) -> Pose {
        let mut pose = SAME;
        if self == Space::Flat {
            pose[3] = [by[0], by[1], by[2], 1.0];
            return pose;
        }
        let long = length(by);
        let stretch = if long > 0.0 { long.sinh() / long } else { 1.0 };
        let (p, w) = (by.map(|x| x * stretch), long.cosh());
        for k in 0..3 {
            for row in 0..3 {
                pose[k][row] += p[row] * p[k] / (1.0 + w);
            }
            pose[k][3] = p[k];
        }
        pose[3] = [p[0], p[1], p[2], w];
        pose
    }

    /// The pose with what rounding has bent made straight: its place one of the space's points, its three ways there at
    /// right angles and 1 long
    fn squared(self, mut pose: Pose) -> Pose {
        if self == Space::Curved {
            let size = (-self.product(&pose[3], &pose[3])).sqrt();
            pose[3] = pose[3].map(|x| x / size);
            for k in 0..3 {
                let along = self.product(&pose[k], &pose[3]);
                pose[k] = std::array::from_fn(|row| pose[k][row] + along * pose[3][row]);
            }
        }
        for k in 0..3 {
            for other in 0..k {
                let along = self.product(&pose[k], &pose[other]);
                pose[k] = std::array::from_fn(|row| pose[k][row] - along * pose[other][row]);
            }
            let size = self.product(&pose[k], &pose[k]).sqrt();
            pose[k] = pose[k].map(|x| x / size);
        }
        pose
    }
}

/// A room, its middle at (0, 0, 0, 1)
#[derive(Clone, Debug)]
pub struct Room {
    pub space: Space,
    /// Each wall's four numbers: a point's dot product with them is 0 on the wall, less inside and more beyond
    pub walls: Vec<Point>,
    /// The mirror image across each wall
    mirrors: Vec<Pose>,
    /// How far past a wall is the next room ([`PAST`])
    past: f64,
    /// A move is made in parts no longer than this, each ending inside a room: in curved space the bend radius, since
    /// the numbers grow as e^length and the digits left for the place shrink as they do; in flat space how far the
    /// farthest wall is
    part: f64,
    /// Whether two walls meet, by i * walls + j: crossed one after the other, the order doesn't matter then
    meet: Vec<bool>,
    /// The walls that meet at each beam
    pub beams: Vec<[usize; 2]>,
}

/// One of the rooms round a room: how to get there, and what takes the room there (every point of it to that room's
/// same point)
#[derive(Clone, Debug)]
pub struct Neighbor {
    pub address: Address,
    pub pose: Pose,
}

impl Room {
    /// The room between walls, each square to a way from the middle (of any length) and so far along it; or why they
    /// can't be an endless map's: two that meet at another angle, or a room that isn't closed
    pub fn new(space: Space, walls: &[(V3, f64)]) -> Result<Room, String> {
        let n = walls.len();
        if n > 1 << u8::BITS {
            return Err(format!("{n} walls: more than {}", 1 << u8::BITS));
        }
        let mut planes: Vec<Point> = Vec::with_capacity(n);
        for (i, &(way, away)) in walls.iter().enumerate() {
            let long = length(way);
            if !(long > 0.0 && long.is_finite() && away > 0.0 && away.is_finite()) {
                return Err(format!("wall {i}: {away} along {way:?} isn't a place for one"));
            }
            let (along, less) = if space == Space::Curved { (away.cosh(), away.sinh()) } else { (1.0, away) };
            planes.push([way[0] / long * along, way[1] / long * along, way[2] / long * along, -less]);
        }
        let mut meet = vec![false; n * n];
        let mut beams = vec![];
        for i in 0..n {
            for j in i + 1..n {
                // Minus the cosine of the angle between them inside the room; -1 or less: they never meet
                let cosine = space.product(&planes[i], &planes[j]);
                if cosine.abs() < SQUARE {
                    (meet[i * n + j], meet[j * n + i]) = (true, true);
                    beams.push([i, j]);
                } else if !(cosine < -1.0 + SQUARE) {
                    let angle = (-cosine).clamp(-1.0, 1.0).acos().to_degrees();
                    return Err(format!("walls {i} and {j} meet at {angle:.6} degrees, not 90"));
                }
            }
        }
        // Closed: every wall has beams, and every beam ends at two corners, a third wall across each
        let closed = |&[i, j]: &[usize; 2]| (0..n).filter(|k| meet[i * n + k] && meet[j * n + k]).count() == 2;
        if n == 0 || (0..n).any(|i| !meet[i * n..(i + 1) * n].contains(&true)) || !beams.iter().all(closed) {
            return Err("the walls leave the room open".into());
        }
        let mirrors = planes
            .iter()
            .map(|wall| {
                let across = [wall[0], wall[1], wall[2], if space == Space::Curved { -wall[3] } else { 0.0 }];
                std::array::from_fn(|k| std::array::from_fn(|row| SAME[k][row] - 2.0 * wall[k] * across[row]))
            })
            .collect();
        let farthest = planes.iter().map(|wall| -wall[3]).fold(0.0, f64::max);
        let part = if space == Space::Curved { 1.0 } else { farthest };
        Ok(Room { space, walls: planes, mirrors, past: PAST * farthest, part, meet, beams })
    }

    /// Where crossing a wall next goes in an address: at Ok's place, or it undoes the crossing at Err's place. A
    /// crossing may pass back over those of walls its own meets, no others.
    fn slot(&self, address: &Address, wall: u8) -> Result<usize, usize> {
        let mut slot = address.0.len();
        for (at, &crossed) in address.0.iter().enumerate().rev() {
            if crossed == wall {
                return Err(at);
            }
            if !self.meet[crossed as usize * self.walls.len() + wall as usize] {
                break;
            }
            if crossed > wall {
                slot = at;
            }
        }
        Ok(slot)
    }

    /// A way of 1 square to a wall, beyond it, at any point of it
    fn across(&self, wall: usize) -> Point {
        let [x, y, z, w] = self.walls[wall];
        [x, y, z, if self.space == Space::Curved { -w } else { 0.0 }]
    }

    /// The point nearest to at on all of these walls at once, which meet at right angles: the foot on a wall of one, on
    /// a beam's middle line of two, a corner of three
    fn foot(&self, walls: &[usize], at: &Point) -> Point {
        let mut foot = *at;
        for &wall in walls {
            let (across, height) = (self.across(wall), dot(&self.walls[wall], at));
            foot = std::array::from_fn(|k| foot[k] - height * across[k]);
        }
        if self.space == Space::Curved {
            let size = (-self.space.product(&foot, &foot)).sqrt();
            foot = foot.map(|x| x / size);
        }
        foot
    }

    /// The point of a wall nearest the room's middle, the middle of the window there
    pub fn window(&self, wall: usize) -> Point {
        self.foot(&[wall], &SAME[3])
    }

    /// How far the farthest corner is from the middle
    pub fn corner(&self) -> f64 {
        let n = self.walls.len();
        let ends = self.beams.iter().flat_map(|&[i, j]| {
            (0..n).filter(move |k| self.meet[i * n + k] && self.meet[j * n + k]).map(move |k| [i, j, k])
        });
        let away = ends.map(|walls| {
            let [x, y, z, _] = self.foot(&walls, &SAME[3]);
            self.space.distance(length([x, y, z]))
        });
        away.fold(0.0, f64::max)
    }

    /// The rooms whose middles are within reach of this one's middle, itself first, then the nearest first: the same
    /// ones round every room, each seen from the room it's in. An error past most of them (in curved space there are
    /// some 7 times as many for each radius more).
    pub fn around(&self, reach: f64, most: usize) -> Result<Vec<Neighbor>, String> {
        let away = |room: &Neighbor| self.space.distance(length([room.pose[3][0], room.pose[3][1], room.pose[3][2]]));
        let mut rooms = vec![Neighbor { address: Address::default(), pose: SAME }];
        let mut next = 0;
        while next < rooms.len() {
            for wall in 0..self.walls.len() {
                // An address less its last crossing is an address, of a room nearer the middle: so each room comes up
                // once, from that one, and none is missed for one out of reach on the way
                let from = &rooms[next];
                if self.slot(&from.address, wall as u8) != Ok(from.address.0.len()) {
                    continue;
                }
                let mut room = Neighbor { address: from.address.clone(), pose: times(&from.pose, &self.mirrors[wall]) };
                room.address.0.push(wall as u8);
                if away(&room) <= reach {
                    if rooms.len() >= most {
                        return Err(format!("more than {most} rooms within {reach}"));
                    }
                    rooms.push(room);
                }
            }
            next += 1;
        }
        rooms.sort_by(|a, b| away(a).total_cmp(&away(b)));
        Ok(rooms)
    }
}

/// Which room: the walls crossed from the first room to there, by their places in [`Room::walls`]. A wall keeps its
/// name on both sides, so crossing it again goes back. Two crossings change nothing by changing places where their
/// walls meet (either way round the beam); of all the ways to write the same room, the address is the one with no
/// crossing undone later and, of those, the first in order. So two addresses are the same room exactly when they're
/// equal.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Address(Vec<u8>);

impl Address {
    /// The walls crossed, the first room's first. As many as the fewest windows there are between the two.
    pub fn walls(&self) -> &[u8] {
        &self.0
    }

    /// Whether the room is a mirror image of the first one
    pub fn mirrored(&self) -> bool {
        self.0.len() % 2 == 1
    }

    /// Through a wall of the room it's the address of, to the next one (by a number no wall has: nowhere)
    pub fn cross(&mut self, room: &Room, wall: usize) {
        if wall >= room.walls.len() {
            return;
        }
        match room.slot(self, wall as u8) {
            Ok(at) => self.0.insert(at, wall as u8),
            Err(at) => drop(self.0.remove(at)),
        }
    }
}

/// How far a followed place's numbers may be off the space's: a flight's are by some 1e-16
const TRUE: f64 = 1e-6;

/// Where the drone is, and the three ways it calls x, y and z, carried along with it: never turned on the way, and
/// still not the way they were after going round a beam in curved space. In a mirrored room the pose is a mirrored one,
/// so that what's drawn from it isn't.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub address: Address,
    /// Inside that room
    pub pose: Pose,
}

/// The nearest beam: the two walls that meet there, how far its middle line is, and the straight way there along the
/// drone's own x, y and z, as long as it's far
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub walls: [usize; 2],
    pub distance: f64,
    pub way: V3,
}

impl Default for Place {
    /// The first room's middle
    fn default() -> Place {
        Place { address: Address::default(), pose: SAME }
    }
}

impl Place {
    /// Straight along by (in its own x, y and z), as far as it's long, through whatever walls are on the way. A move
    /// that's no number changes nothing.
    pub fn step(&mut self, room: &Room, by: V3) {
        let long = length(by);
        if !long.is_finite() {
            return;
        }
        let parts = (long / room.part).ceil().max(1.0);
        let part = room.space.straight(by.map(|x| x / parts));
        for _ in 0..parts.min(MOST_PARTS) as usize {
            self.pose = room.space.squared(times(&self.pose, &part));
            self.settle(room);
        }
    }

    /// Whether it's a place as step() leaves one: a point of the space inside its room, its three ways at right angles
    /// and 1 long. (One that isn't, a stranger's, had settle() cross walls without end)
    pub fn is_settled(&self, room: &Room) -> bool {
        let last = self.pose.map(|column| column[3]);
        let alike = match room.space {
            Space::Flat => last == SAME.map(|column| column[3]),
            Space::Curved => last[3] > 0.0 && room.space.product(&self.pose[3], &self.pose[3]) < 0.0,
        };
        let squared = room.space.squared(self.pose);
        let mut pairs = self.pose.iter().flatten().zip(squared.iter().flatten());
        let inside = room.walls.iter().all(|wall| dot(wall, &self.pose[3]) <= TRUE);
        alike && inside && pairs.all(|(a, b)| (a - b).abs() <= TRUE)
    }

    /// Into the room the place is in, wall by wall: each crossing brings it nearer the middle, and in whatever order
    /// they're made it's the same room in the end
    fn settle(&mut self, room: &Room) {
        while let Some(wall) = (0..room.walls.len()).find(|&i| dot(&room.walls[i], &self.pose[3]) > room.past) {
            self.pose = times(&room.mirrors[wall], &self.pose);
            self.address.cross(room, wall);
        }
    }

    /// The straight way to a point of the room (or beyond it, by the room's own numbers), as long as it's far
    pub fn way(&self, room: &Room, to: &Point) -> V3 {
        let less: Point = std::array::from_fn(|k| to[k] - self.pose[3][k]);
        let way: V3 = std::array::from_fn(|k| room.space.product(&self.pose[k], &less));
        let long = length(way);
        if long > 0.0 { way.map(|x| x * (room.space.distance(long) / long)) } else { way }
    }

    /// The nearest beam: no other room has a nearer one (the module's comment says why)
    pub fn beam(&self, room: &Room) -> Beam {
        let heights: Vec<f64> = room.walls.iter().map(|wall| dot(wall, &self.pose[3])).collect();
        // Its two walls are at right angles, so how far its line is comes from how far they are (Pythagoras)
        let square = |&[i, j]: &[usize; 2]| heights[i] * heights[i] + heights[j] * heights[j];
        let near = room.beams.iter().fold(room.beams[0], |a, b| if square(b) < square(&a) { *b } else { a });
        let way = self.way(room, &room.foot(&near, &self.pose[3]));
        Beam { walls: near, distance: length(way), way }
    }
}
