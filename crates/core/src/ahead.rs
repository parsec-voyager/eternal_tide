//! Auto scale's Ahead First (Settings::auto_scale_ahead_first): what the drone flies straight at changes its size at once,
//! as auto scale does without it, and what's beside its way slowly. In step with the nearest surface whichever way it
//! lies, a drone flown at the sun through a fractal shrank and grew many times over for all it passed.
//!
//! All of it goes by how far the drone flies, not by time: lengths are in its heights, a height being as far off as auto
//! scale would have a drone of its size from what it measures to. Lagging behind by time, a fast dive outran it: too big
//! for how near it was, the drone flew faster still. features.rs has what it's made of (Features::ahead_first()).

/// How many times as far as it is a thing beside the drone's way counts, or behind it. So a thing ahead counts as far as
/// it is, and some SIDEWAYS times as far as it's off the way more: what the drone feels is a drop, its point ahead
const SIDEWAYS: f64 = 6.0;
/// From how far ahead (heights) a thing begins to make the drone smaller
const REACH: f64 = 3.0;
/// How much more it does the nearer it is, one height ahead being as auto scale's own: to this power
const NEARER: i32 = 3;
/// How straight the drone has to fly away from a thing to grow as fast as auto scale has it: the cosine to this power times
/// the heights what's beside it takes
const STRAIGHT: f64 = 2.5;
/// The most places ahead looked from, and how little what hasn't been seen there can still make of nearer() for it to be
/// left at that: each look is a measure of the host's, a tenth of a millisecond and more on a smooth surface map
const LOOKS: usize = 12;
const KNOWN: f64 = 0.3;

/// How much smaller what's ahead makes the drone (e-folds a height flown), so many heights off: as much as auto scale does
/// for one it flies straight at, a height off; nothing from REACH on
fn nearer(ahead: f64) -> f64 {
    let far = REACH.powi(-NEARER);
    ((ahead.powi(-NEARER) - far) / (1.0 - far)).max(0.0).min(1.0 / ahead + 3.0)
}

/// How far off what's ahead is, in the drop's measure: the least of t + SIDEWAYS far(t) over the way ahead, far(t) being
/// how far the surface is from t along it, and off that from where the drone is; REACH at the most.
///
/// (far changes by no more than t does, so between two places looked from there's a least the sum can be, and past the
/// last it's no nearer than that is along. The next place is where it can be the least.)
pub fn feel(off: f64, mut far: impl FnMut(f64) -> f64) -> f64 {
    let mut best = (SIDEWAYS * off).min(REACH);
    let mut seen = [(0.0, SIDEWAYS * off); LOOKS + 1];
    for n in 1..=LOOKS {
        let (last, sum) = seen[n - 1];
        // (past the last: as far on as the surface is from there)
        let on = last + (sum - last) / SIDEWAYS;
        let (mut at, mut least, mut place) = (on, on, n);
        for (k, pair) in seen[..n].windows(2).enumerate() {
            let ((a, from_a), (b, from_b)) = (pair[0], pair[1]);
            let between = (from_a - from_b + (SIDEWAYS - 1.0) * a + (SIDEWAYS + 1.0) * b) / (2.0 * SIDEWAYS);
            let between = between.min(a + (from_a - a) / SIDEWAYS);
            let sum = from_a - (SIDEWAYS - 1.0) * (between - a);
            if sum < least {
                (at, least, place) = (between, sum, k + 1);
            }
        }
        // (nothing between the two: what's there is known to the last digit)
        let between = at > seen[place - 1].0 && (place == n || at < seen[place].0);
        if nearer(least) - nearer(best) <= KNOWN || !between {
            break;
        }
        let sum = at + SIDEWAYS * far(at);
        seen.copy_within(place..n, place + 1);
        seen[place] = (at, sum);
        best = best.min(sum);
    }
    best
}

/// A step's flight, as Ahead First goes by it
#[derive(Debug, Clone, Copy)]
pub struct Step {
    /// How far it went (heights)
    pub flown: f64,
    /// How far off what's ahead is (heights): feel()
    pub ahead: f64,
    /// How straight away from what auto scale measures to it went: the cosine, 0 where it came no further off
    pub away: f64,
    /// What auto scale would have made of the drone's size for it, and for it and all it hasn't made of it yet
    pub change: f64,
    pub owed: f64,
    /// How many heights what's beside the drone takes
    pub smoothing: f64,
}

impl Step {
    /// What the step makes of the drone's size: smaller for what's ahead, more the nearer it is, one that it comes a
    /// height nearer by the height; as fast as auto scale's own for what it leaves straight behind it; and a little of
    /// the way to the size auto scale would have it, for all the rest
    pub fn size(&self) -> f64 {
        let Step { flown, ahead, away, change, owed, smoothing } = *self;
        // (no smaller than for it to be a height off, or out of REACH where it's further than that. By as much as the step
        // flew it was made up to thousands of times too small in one of several heights, a fast drone's whose height is a
        // tenth of its meters since it took off from a surface)
        let smaller =
            (nearer(ahead) * flown).min(if ahead < 1.0 { -ahead.ln() } else { (REACH / ahead).ln().max(0.0) });
        let straight = if change > 1.0 { away.powf(STRAIGHT * smoothing) * owed.min(1.0) * change.ln() } else { 0.0 };
        let rest = -(-flown / smoothing).exp_m1() * owed.ln();
        (straight + rest - smaller).exp().min(owed.max(1.0))
    }
}
