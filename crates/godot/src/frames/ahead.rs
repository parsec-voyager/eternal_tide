//! View Reach: the levels built out ahead of the drone, further than what stands round it without the switch, and drawn
//! so that their far edge goes with the drone.
//!
//! Built as the add-on's are, and each drawn whole, a level's edge stood where its build ended till the next one came,
//! after some nine cells of flight: then up to 12 cells of it came at once (without View Reach, 3 or 4), and just before
//! that it stood nearer than without it. The user saw it in the headset (25 December 2026): "the frames extended about one
//! frame longer, but loaded in larger batches, so there was a larger percentage of the time where the frames were not
//! loaded as far visually as when it was turned off". So here a level is built again while its last build still goes on
//! `edge` cells ahead of the drone, and its pieces are drawn out to there and no further (Rim, view.rs): they come a few
//! at a time, as the drone comes nearer.

use super::*;

/// Levels are built out ahead only while the builder is at work this share of its time or less, by what each build has
/// taken; those that are, up to MORE times it, so that they don't come and go. (A build that's begun is finished, and in a
/// dive the next level waits for it: with no such rule, fast dives fell further behind with View Reach than without.)
const BUSY: f64 = 0.6;
const MORE: f64 = 1.3;
/// A level is led along the flight as far as the drone gets in so many seconds at most: a drone that hovers turns any way
const LEAD: f64 = 4.0;
/// A level's edge goes out by its whole reach in so many seconds at most: where it's built out ahead for the first time
const GROW: f64 = 1.0;
/// How far short of what a level's builds reach it's drawn (cells): a build may come a little late
const SHORT: f64 = 0.5;
/// The pieces past its edge that are sent to be drawn before they're due: those the drone comes to in so many seconds, in
/// cells one at the least and MOST_SENT at the most. All of a level's pieces in the view go to the graphics card with
/// each sending, and sent a cell at a time a fast flight's finest levels went every frame, 400 kB of them.
const SENT: f64 = 1.0 / 15.0;
const MOST_SENT: f64 = 3.0;

/// A level built out ahead: how it's led and when it's built again, and how far out from the point below the drone it's
/// drawn, less its build's own reach (cells)
#[derive(Clone, Copy, Debug)]
pub(super) struct Ahead {
    pub(super) rolled: due::Rolled,
    past: f64,
}

impl Ahead {
    /// A level built out to `ahead` cells whose cells the drone flies over at `pace` (a second), where `build` cells of it
    /// stand round the drone without View Reach, built again every `margin` or so. None where it'd hardly go on further
    /// than that.
    ///
    /// Without View Reach a level goes on 2 margins past `build` along the flight as it's built, and a margin less than
    /// `build` stays round the drone. So much is left here too, whichever way the drone looks or turns, and the rest of
    /// `ahead` is led along the flight; its edge is the furthest without View Reach, or `ahead`, and what's over is flown
    /// between one build and the next.
    fn new(ahead: f64, build: f64, margin: f64, pace: f64) -> Option<Ahead> {
        let most = ahead - (build - margin);
        let edge = ahead.max(build + 2.0 * margin).min(ahead + most - margin);
        if edge < build + margin + 1.0 {
            return None;
        }
        let lead = most.min(LEAD * pace);
        let step = (ahead + lead - edge).max(0.5 * margin);
        Some(Ahead { rolled: due::Rolled { lead, step }, past: lead - step - SHORT })
    }
}

/// What the levels to be built out ahead are chosen by: how far they reach (`ahead`) and what stands round the drone
/// without (`build`), the `margin` of that, what a build of either takes the builder (s), and how many new levels a
/// second a dive comes to
pub(super) struct Room {
    pub(super) ahead: f64,
    pub(super) build: f64,
    pub(super) margin: f64,
    pub(super) takes_ahead: f64,
    pub(super) takes: f64,
    pub(super) coming: f64,
}

impl Room {
    /// The levels built out ahead: of `levels` (coarse to fine: each one's pace, and whether it is already), as many from
    /// the coarsest on as the builder has time for beside the rest's builds
    pub(super) fn levels(&self, levels: &[(i64, f64, bool)]) -> BTreeMap<i64, Ahead> {
        let round = |pace: f64| pace * self.takes / (2.0 * self.margin);
        let mut busy = self.coming * (self.takes + self.takes_ahead);
        busy += levels.iter().map(|&(_, pace, _)| round(pace)).sum::<f64>();
        let mut found = BTreeMap::new();
        for &(level, pace, already) in levels {
            let Some(ahead) = Ahead::new(self.ahead, self.build, self.margin, pace) else { break };
            busy += pace * self.takes_ahead / ahead.rolled.step - round(pace);
            if busy > if already { MORE * BUSY } else { BUSY } {
                break;
            }
            found.insert(level, ahead);
        }
        found
    }
}

/// How far out from the point below the drone (`ground`, map units) a level is drawn, `passed` seconds after the last
/// tick: one built out ahead to its edge, any other whole. `ahead`: how it's built out ahead now, if it is; `build`, the
/// cells of a level that stand round the drone now if it isn't; `speed`, the drone's (map units a second).
pub(super) fn rim(slot: &mut Slot, ahead: Option<&Ahead>, build: f64, ground: V3, speed: f64, passed: f64) {
    slot.rim = None;
    let Some(built) = slot.built.as_ref() else { return };
    let (p, Some((_, offset, scale))) = (&built.pieces, built.placed.as_ref()) else { return };
    let (middle, cell) = (p.center.0, p.center.2);
    let foot = [0, 1, 2].map(|i| ((ground[i] - offset[i]) / scale - p.origin[i]) / p.scale);
    if !built.far {
        // (as far as it goes on now: what's drawn of it is where the edge of one built out ahead after it begins)
        let off = (0..3).map(|i| (foot[i] - middle[i]).powi(2)).sum::<f64>().sqrt();
        slot.edge = off / cell + p.radius;
        return;
    }
    // (one no longer built out ahead stays where it was, but no nearer than one built round the drone: its edge may be
    // that of a build before it, shorter. A map just opened starts its builds short (budget()), and a level stood so, 9
    // cells of its 32, till the drone moved)
    let wanted = ahead.map_or(slot.edge.max(build), |ahead| p.radius + ahead.past);
    let most = p.radius * passed / GROW;
    slot.edge = if slot.node.is_visible() { wanted.clamp(slot.edge - most, slot.edge + most) } else { wanted };
    let step = (SENT * speed / (scale * p.scale * cell)).clamp(1.0, MOST_SENT);
    let (about, far) = (foot.map(|x| x as f32), (slot.edge * cell) as f32);
    slot.rim = Some(view::Rim { about, far, step: (step * cell) as f32 });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At a glide's pace a level's edge is never nearer than the furthest without View Reach, a little short of it aside,
    /// and what stands round the drone never less than the least without it
    #[test]
    fn the_edge_is_never_nearer_than_without() {
        for (ahead, build) in [(20.6, 9.8), (17.4, 9.8), (12.3, 6.9), (12.3, 8.2)] {
            let found = Ahead::new(ahead, build, 3.0, 20.0).unwrap();
            let due::Rolled { lead, step } = found.rolled;
            assert!(ahead + found.past >= build + 2.0 * 3.0 - SHORT - 1e-9, "{ahead}, {build}: {found:?}");
            assert!(ahead - lead >= build - 3.0 - 1e-9 && step >= 3.0, "{ahead}, {build}: {found:?}");
        }
        assert!(Ahead::new(10.5, 9.8, 3.0, 20.0).is_none());
    }

    /// Slow, a level is led less and built again sooner: its edge stays within a cell or two of the same
    #[test]
    fn a_slow_flight_has_nearly_the_same_edge() {
        for pace in [0.0, 0.1, 1.0, 3.0] {
            let found = Ahead::new(20.6, 9.8, 3.0, pace).unwrap();
            assert!(found.past >= -2.0 - 1e-9 && found.rolled.lead <= LEAD * pace, "{pace}: {found:?}");
        }
    }

    /// The coarsest first, as many as the builder has time for; and none where a dive takes its time
    #[test]
    fn as_many_levels_as_the_builder_has_time_for() {
        let mut room = Room { ahead: 17.4, build: 9.8, margin: 3.0, takes_ahead: 0.06, takes: 0.02, coming: 0.0 };
        let levels = [(4, 5.0, false), (5, 10.0, false), (6, 20.0, false), (7, 40.0, false), (8, 80.0, false)];
        assert_eq!(room.levels(&levels[..3]).len(), 3);
        let some: Vec<i64> = room.levels(&levels).into_keys().collect();
        assert!(!some.is_empty() && some.len() < 5 && some[0] == 4, "{some:?}");
        let held = levels.map(|(level, pace, _)| (level, pace, true));
        assert!(room.levels(&held).len() >= some.len());
        room.coming = 10.0;
        assert!(room.levels(&levels[..3]).is_empty());
    }
}
