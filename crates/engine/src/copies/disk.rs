//! A flat disk with a round edge ([`Solid`]'s other kind) as a point beside it has it ([`Disk`]): a forest's ground, a
//! leaf. All that's within its thickness of a flat disk, so its wall is two flat faces and half a ring round them.

use super::rules::{Solid, across};
use super::{add, dot, length, less, times};
use crate::chart::V3;

/// 1 over how far a point is from the axis is told by no less than this
const MIDDLE: f64 = 1.0e-30;

/// How far a point is from a disk's faces and edge, so that one beside it is as far and a small difference, however big
/// the disk is
#[derive(Clone, Copy, Debug)]
pub(super) struct Disk {
    /// The way straight out from the axis to the point, and the axis' own, out of the face the point was nearer when
    /// this was worked out: unit vectors at right angles
    pub out: V3,
    pub axis: V3,
    /// How far the point is above that face (under 0: behind it)
    pub above: f64,
    /// 1 over how far it is from the axis, and how far past where the faces end and the round edge begins (under 0:
    /// over a face)
    pub curve: f64,
    pub past: f64,
    /// How far it is from the round edge, as if that were a whole ring
    pub ring: f64,
    /// How round the edge is, half as thick as the disk
    pub thick: f64,
}

impl Disk {
    /// As a point x of its piece has it
    pub fn new(solid: &Solid, x: V3) -> Disk {
        let from = less(x, solid.from);
        let up = dot(from, solid.axis);
        let round = less(from, times(solid.axis, up));
        let far = length(round);
        let thick = solid.radii[1];
        let past = far - (solid.radii[0] - thick);
        Disk {
            out: if far > 0.0 { times(round, 1.0 / far) } else { across(solid.axis) },
            axis: if up < 0.0 { times(solid.axis, -1.0) } else { solid.axis },
            above: up.abs() - thick,
            curve: 1.0 / far.max(MIDDLE),
            past,
            ring: past.hypot(up) - thick,
            thick,
        }
    }

    /// How far the point is out from it (under 0: in it), and the way straight out there
    pub fn away(&self) -> (f64, V3) {
        let up = self.above + self.thick;
        if self.past > 0.0 {
            let way = add(times(self.out, self.past), times(self.axis, up));
            let long = length(way);
            return (self.ring, if long > 0.0 { times(way, 1.0 / long) } else { self.out });
        }
        if up >= 0.0 { (self.above, self.axis) } else { (-up - self.thick, times(self.axis, -1.0)) }
    }

    /// As a point has it that's by further on
    pub fn moved(&self, by: V3) -> Disk {
        let up = dot(by, self.axis);
        let across = less(by, times(self.axis, up));
        let out = add(self.out, times(across, self.curve));
        let far = length(out);
        let more = (2.0 * dot(self.out, across) + self.curve * dot(across, across)) / (1.0 + far);
        let (past, was) = (self.past + more, self.above + self.thick);
        // (from the middle of the ring's round: its square's difference over the sum)
        let long = self.ring + self.thick + past.hypot(was + up);
        let ring = ((past + self.past) * more + (2.0 * was + up) * up) / long.max(MIDDLE);
        Disk {
            out: if far > 0.0 { times(out, 1.0 / far) } else { self.out },
            above: self.above + up,
            curve: self.curve / far.max(MIDDLE),
            past,
            ring: self.ring + ring,
            ..*self
        }
    }
}
