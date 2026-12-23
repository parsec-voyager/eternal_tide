//! A dive's pace held to what the frames can take (the panel's Ease Fast Dives): past the levels it passes a second at
//! which the map's tick outgrows its budget the dive eases off, smoothly, and picks up again when there's room. It never
//! stands: LEAST levels a second are always allowed. A dive slower than that pace is flown as it was.

/// The tick's budget in the headset (ms), averaged over SMOOTH: a frame there is the tick and about 12 ms beside it
pub(crate) const BUDGET: f64 = 5.0;
/// How long the tick's time and the dive's pace are averaged over (s)
const SMOOTH: f64 = 0.6;
/// How fast the pace may change: by at most this many times e a second, up and down
const UP: f64 = 0.35;
const DOWN: f64 = 0.8;
/// The levels a second no budget goes under, those a flight's first dive starts with, and the most there are
const LEAST: f64 = 4.0;
const FIRST: f64 = 60.0;
const MOST: f64 = 200.0;
/// The tick at rest (ms)
const REST: f64 = 1.5;

pub(crate) struct Pace {
    /// The tick's budget (ms); None: no pace held
    pub budget: Option<f64>,
    /// The levels a second allowed now, kept from one dive to the next
    pub most: f64,
    /// The tick's time (ms) and the levels passed a second (down is positive), averaged
    tick: f64,
    went: f64,
    /// How deep the drone was (levels, whole ones and the height's part of the next) at the last tick
    depth: Option<f64>,
}

impl Pace {
    pub fn new(budget: Option<f64>) -> Pace {
        Pace { budget, most: FIRST, tick: 0.0, went: 0.0, depth: None }
    }

    /// A tick of so many ms, dt seconds after the last, that found the drone at depth (levels)
    pub fn saw(&mut self, tick: f64, dt: f64, depth: f64) {
        let Some(budget) = self.budget else { return };
        let was = self.depth.replace(depth);
        let Some(was) = was.filter(|_| dt > 0.0) else { return };
        let share = 1.0 - (-dt / SMOOTH).exp();
        // (one long tick is a hitch, not the dive's own cost)
        self.tick += (tick.min(4.0 * budget) - self.tick) * share;
        self.went += (((depth - was) / dt).clamp(-MOST, MOST) - self.went) * share;
        // The pace at which the tick would just meet its budget: what a level costs is the tick past what it takes at
        // rest, by the levels passed. Above it the pace comes down only while the drone dives, and it goes up only
        // while it's what holds the dive: at rest, or in a slow dive, it stays what the last fast one found
        let fits = self.went * (budget - REST) / (self.tick - REST).max(0.1 * budget);
        let toward = (fits / self.most).max(1e-3).ln().clamp(-1.0, 1.0);
        let diving = self.went > LEAST.min(0.5 * self.most);
        if diving && (toward < 0.0 || self.went > 0.8 * self.most) {
            let gain = if toward < 0.0 { DOWN } else { UP };
            self.most = (self.most * (gain * toward * dt).exp()).clamp(LEAST, MOST);
        }
    }

    /// The pace found by the node this one takes the flight over from (a map loaded again: reloaded.rs), under this one's
    /// own budget
    pub fn carry(&mut self, from: &Pace) {
        (self.most, self.tick, self.went) = (from.most, from.tick, from.went);
    }

    /// The most a dive may bring the drone's height down (as e to the minus this) a second, a level k times the next
    pub fn rate(&self, k: f64) -> f64 {
        if self.budget.is_some() { self.most * k.ln() } else { f64::INFINITY }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dive wanted at so many levels a second on a map whose tick takes REST and each ms a level passed, a frame
    /// the tick and 12 ms: the pace and the tick (ms) at the end, and the least pace of it
    fn dive(pace: &mut Pace, wanted: f64, each: f64, seconds: f64) -> (f64, f64, f64) {
        let (mut depth, mut dt, mut least, mut tick) = (0.0, 1.0 / 72.0, f64::INFINITY, REST);
        let mut t = 0.0;
        while t < seconds {
            let went = wanted.min(pace.most);
            depth += went * dt;
            tick = REST + each * went * dt;
            pace.saw(tick, dt, depth);
            dt = (1e-3 * (tick + 12.0)).max(1.0 / 72.0);
            least = least.min(went);
            t += dt;
        }
        (wanted.min(pace.most), tick, least)
    }

    #[test]
    fn a_dive_too_dear_eases_to_the_budget_and_never_stands() {
        let mut pace = Pace::new(Some(5.0));
        let (went, tick, least) = dive(&mut pace, 45.0, 11.0, 30.0);
        assert!((tick - 5.0).abs() < 0.3, "{tick}");
        assert!(went > 15.0 && least > 12.0, "{went} {least}");
        // What it found is all but kept: a slow dive after it is flown as asked, and the next fast one starts from there
        let found = pace.most;
        assert_eq!(dive(&mut pace, 8.0, 11.0, 5.0).0, 8.0);
        assert!((pace.most / found - 1.0).abs() < 0.1, "{found} {}", pace.most);
        // A map too dear for any pace still lets the dive on
        assert_eq!(dive(&mut Pace::new(Some(5.0)), 45.0, 500.0, 30.0).0, LEAST);
    }

    #[test]
    fn a_dive_with_room_is_flown_as_asked() {
        for (budget, each) in [(Some(5.0), 4.0), (None, 40.0)] {
            assert_eq!(dive(&mut Pace::new(budget), 45.0, each, 20.0).2, 45.0);
        }
        assert_eq!(Pace::new(None).rate(2.0), f64::INFINITY);
    }
}
