//! Which rooms are in view from a place, and what takes each one's points to where the eye has them: all a host needs to
//! draw one room's shape everywhere. The rooms round a room are the same ones round every room, so they're worked out
//! once, and nothing is built in flight.
//!
//! A point as the eye has it is x, y, z and w along the place's own ways. In curved space its straight line of sight
//! runs along x, y and z, so drawn at (x, y, z) / w it's seen where it is, what's flat is drawn flat, what's nearer is
//! drawn nearer, and all of the endless space is drawn inside a ball a bend radius round the eye (Klein's ball).

use super::{Address, Neighbor, Place, Point, Pose, Room, Space, dot, times};
use std::collections::HashMap;

/// The rooms round any room, as far as they're drawn
#[derive(Clone, Debug)]
pub struct Sight {
    reach: f64,
    /// How far a room reaches from its middle, as the points' numbers have it (in curved space its sinh)
    corner: f64,
    rooms: Vec<Neighbor>,
    /// Where each address is in rooms, and the longest of them
    which: HashMap<Address, usize>,
    longest: usize,
}

/// A room in view: what takes its points to where the eye has them, how far its middle is, and whether it's the first
/// room, the one the flight began in
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub pose: Pose,
    pub distance: f64,
    pub first: bool,
}

impl Sight {
    /// The rooms whose middles are within reach of an eye anywhere in the room; an error past most of them
    pub fn new(room: &Room, reach: f64, most: usize) -> Result<Sight, String> {
        let corner = room.corner();
        let rooms = room.around(reach + corner, most)?;
        let which = rooms.iter().enumerate().map(|(k, r)| (r.address.clone(), k)).collect();
        let longest = rooms.iter().map(|r| r.address.0.len()).max().unwrap_or(0);
        let corner = if room.space == Space::Curved { corner.sinh() } else { corner };
        Ok(Sight { reach, corner, rooms, which, longest })
    }

    /// How many rooms are gone through for what's in view
    pub fn count(&self) -> usize {
        self.rooms.len()
    }

    /// The first room's place among the rooms round the one with this address
    fn first(&self, room: &Room, address: &Address) -> Option<usize> {
        if address.0.len() > self.longest {
            return None;
        }
        let mut back = Address::default();
        for &wall in address.0.iter().rev() {
            back.cross(room, wall as usize);
        }
        self.which.get(&back).copied()
    }

    /// The rooms in view from a place into seen, the nearest to the place's own room first. A view is its sides
    /// ([`side`]), what's in it on the good side of them all; a room is in view if it may be in any of the views, or
    /// with none given wherever it is.
    pub fn from(&self, room: &Room, place: &Place, views: &[Vec<Point>], seen: &mut Vec<Seen>) {
        let curved = room.space == Space::Curved;
        // The place's pose undone: a point's x, y and z are its products with the place's ways
        let own = &place.pose;
        let mut back: Pose = std::array::from_fn(|k| {
            let row = |j: usize| {
                if curved && k == 3 {
                    -own[j][3]
                } else if k == 3 {
                    0.0
                } else {
                    own[j][k]
                }
            };
            [row(0), row(1), row(2), if curved { if k == 3 { own[3][3] } else { -own[3][k] } } else { 0.0 }]
        });
        if !curved {
            let [x, y, z] = [0, 1, 2].map(|j| -(0..3).map(|k| own[j][k] * own[3][k]).sum::<f64>());
            back[3] = [x, y, z, 1.0];
        }
        let first = self.first(room, &place.address);
        // (as the middle's numbers have it: w in curved space, else the distance's square)
        let far = if curved { self.reach.cosh() } else { self.reach * self.reach };
        for (k, neighbor) in self.rooms.iter().enumerate() {
            let middle = &neighbor.pose[3];
            let at: Point = std::array::from_fn(|row| (0..4).map(|k| back[k][row] * middle[k]).sum());
            let square = at[0] * at[0] + at[1] * at[1] + at[2] * at[2];
            if (if curved { at[3] } else { square }) > far {
                continue;
            }
            let in_view = |view: &Vec<Point>| view.iter().all(|side| dot(side, &at) >= -self.corner);
            if views.is_empty() || views.iter().any(in_view) {
                let distance = room.space.distance(square.sqrt());
                seen.push(Seen { pose: times(&back, &neighbor.pose), distance, first: first == Some(k) });
            }
        }
    }
}

/// A flat side of a view from the numbers of the plane it's drawn in, the drawn points (x, y, z) with plane's x, y and
/// z times them plus its w over 0 on the good side: that times a point's own numbers is then how far on the good side
/// it is (in curved space the sinh of it). None for one that isn't a plane through any of the space: nothing's cut off
/// by it.
pub fn side(space: Space, plane: Point) -> Option<Point> {
    // (a drawn point is x / w, y / w, z / w: its w times the plane's comes to the same with the point's own numbers)
    let across = if space == Space::Curved { plane } else { [plane[0], plane[1], plane[2], 0.0] };
    let size = space.product(&across, &across).sqrt();
    (size > 0.0 && size.is_finite()).then(|| plane.map(|x| x / size))
}
