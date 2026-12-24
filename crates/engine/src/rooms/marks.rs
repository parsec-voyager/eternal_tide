//! Points of the rooms kept while the drone flies on, and the straight ways to them: what a click pointed at, which orbit
//! goes round, and the first room's middle, the way home.
//!
//! A kept point is a room's address and a place in it, so it's exact however far off the drone is. Seen from there its
//! numbers grow as fast as the space does (some 440 rooms on they're past a float's range), so they're kept over a
//! power of e that's told beside them. They're worked out anew from the walls between the two rooms, the fewest there
//! are: carried along from room to room, they'd keep the rounding of the farthest place the drone has been.

use super::{Address, Place, Point, Room, Space, length};
use crate::chart::V3;
use std::array::from_fn;

/// Numbers past this are taken down by it, their power of e up by its logarithm
const BIG: f64 = 1e60;

/// A point in one of the rooms
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub address: Address,
    pub at: Point,
}

/// A mark's point by the numbers of another room, over e to the power
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    at: Point,
    power: f64,
}

impl Default for Mark {
    /// The first room's middle
    fn default() -> Mark {
        Mark { address: Address::default(), at: [0.0, 0.0, 0.0, 1.0] }
    }
}

impl Address {
    /// The walls crossed on the shortest way from another room to this one
    pub fn from(&self, room: &Room, other: &Address) -> Address {
        // (as far as both go alike, back and there again is nothing)
        let alike = self.0.iter().zip(&other.0).take_while(|(a, b)| a == b).count();
        let mut between = Address::default();
        for &wall in other.0[alike..].iter().rev().chain(&self.0[alike..]) {
            between.cross(room, wall as usize);
        }
        between
    }
}

impl Mark {
    /// Where the place is
    pub fn of(place: &Place) -> Mark {
        Mark { address: place.address.clone(), at: place.pose[3] }
    }

    /// The point by the numbers of the room at the address
    pub fn seen(&self, room: &Room, from: &Address) -> Seen {
        let mut seen = Seen { at: self.at, power: 0.0 };
        for &wall in from.from(room, &self.address).walls() {
            let mirror = &room.mirrors[wall as usize];
            let at = seen.at;
            seen.at = from_fn(|row| (0..4).map(|k| mirror[k][row] * at[k]).sum());
            // (flat space's points have a 1 of their own that tells them from ways: no power is taken out of those)
            if room.space == Space::Curved && seen.at[3] > BIG {
                (seen.at, seen.power) = (seen.at.map(|x| x / BIG), seen.power + BIG.ln());
            }
        }
        seen
    }
}

impl Seen {
    /// The straight way there from a place in the room it's seen from, as long as it's far
    pub fn way(&self, room: &Room, from: &Place) -> V3 {
        if self.power == 0.0 {
            return from.way(room, &self.at);
        }
        // So far off its numbers dwarf the place's own, and the sinh of how far it is is half of e to that
        let way: V3 = from_fn(|k| room.space.product(&from.pose[k], &self.at));
        let long = length(way);
        way.map(|x| x * (((2.0 * long).ln() + self.power) / long))
    }

    /// The way there as it's drawn, along the same line: curved space's lines are drawn straight about the eye, a thing
    /// at the tanh of how far it is. It's the point to turn about, too: a drone that turns as it moves round that point
    /// in flat space (the core's orbit), its steps taken here by [`Place::round`], goes round this one here, as far from
    /// it all the way and looking at it. (Per radian it turns, it goes the tanh of the distance; round a circle here it
    /// turns by the cosh of its radius for each radian about the middle, and goes the sinh.)
    pub fn drawn(&self, room: &Room, from: &Place) -> V3 {
        let way = self.way(room, from);
        let far = length(way);
        if room.space == Space::Flat || far == 0.0 { way } else { way.map(|x| x * (far.tanh() / far)) }
    }
}

impl Place {
    /// On by a step of a flat circle round a point drawn there ([`Seen::drawn`]), a chord of it, to where that takes the
    /// drone on its circle here: as step(), a little farther. (The chord and the ways to the middle from its two ends
    /// make a triangle with two like sides. In a flat one half the chord is the side times the sine of half the turn;
    /// here the tanh of half of it is the tanh of the side times that, and the flat one's side is that tanh.)
    pub fn round(&mut self, room: &Room, by: V3) {
        let half = length(by) / 2.0;
        // (a chord as long as no circle there has, a whole bend radius to the middle: no step of one)
        let stretch = if room.space == Space::Curved && half > 0.0 && half < 1.0 { half.atanh() / half } else { 1.0 };
        self.step(room, by.map(|x| x * stretch));
    }
}
