//! A box ([`super::rules::Form::Block`]) as a point beside it has it ([`Block`]): a cube of a tree of cubes, a tower.

use super::{M3, add, dot, times};
use crate::chart::V3;
use std::array::from_fn;

/// How far a point is above a box's sides, so that one beside it is as far and a small difference, however big the box
/// is
#[derive(Clone, Copy, Debug)]
pub(super) struct Block {
    /// The ways straight out of three of its sides, of each two the one the point was nearer when this was worked out:
    /// unit vectors at right angles
    pub out: M3,
    /// How far the point is above each (under 0: behind it)
    pub above: V3,
    /// Half as long as the box is each way
    pub half: V3,
    /// How much of each of those sides shows, and of the one across from it ([`Bare::shows`](super::ends::Bare::shows))
    pub shows: [[u8; 2]; 3],
}

impl Block {
    /// As a point so far along its axes from its middle has it, shows being of its side at the high end of each and of
    /// the one at the low end
    pub fn new(x: V3, half: V3, shows: [[u8; 2]; 3]) -> Block {
        Block {
            out: from_fn(|k| from_fn(|j| if j != k { 0.0 } else { 1f64.copysign(x[k]) })),
            above: from_fn(|k| x[k].abs() - half[k]),
            half,
            shows: Block::from_nearer(shows, x.map(|x| x.is_sign_negative())),
        }
    }

    /// Those of the high ends and the low, told from the ones a point is nearer, which are the low ones if so
    pub fn from_nearer(shows: [[u8; 2]; 3], low: [bool; 3]) -> [[u8; 2]; 3] {
        from_fn(|k| if low[k] { [shows[k][1], shows[k][0]] } else { shows[k] })
    }

    /// Of those two sides, how far the point is above the one it's above, or less behind, and whether that's the other
    /// one
    fn nearer(&self, k: usize) -> (f64, bool) {
        let other = -self.above[k] - 2.0 * self.half[k];
        if other > self.above[k] { (other, true) } else { (self.above[k], false) }
    }

    /// How far the point is out from it (under 0: in it), and the way straight out there
    pub fn away(&self) -> (f64, V3) {
        let sides = [0, 1, 2].map(|k| self.nearer(k));
        let way = |k: usize| times(self.out[k], if sides[k].1 { -1.0 } else { 1.0 });
        let most = (0..3).max_by(|&a, &b| sides[a].0.total_cmp(&sides[b].0)).unwrap_or(0);
        let past = sides.map(|(above, _)| above.max(0.0));
        // (their squares may be past a float's range, or what it's told from nothing)
        let far = past[0].hypot(past[1]).hypot(past[2]);
        if !(far > 0.0 && far.is_finite()) || past[most] == far {
            return (sides[most].0, way(most));
        }
        (far, (0..3).fold([0.0; 3], |sum, k| add(sum, times(way(k), past[k] / far))))
    }

    /// As a point has it that's by further on
    pub fn moved(&self, by: V3) -> Block {
        Block { above: from_fn(|k| self.above[k] + dot(by, self.out[k])), ..*self }
    }
}
