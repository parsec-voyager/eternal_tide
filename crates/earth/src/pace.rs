//! How many requests to the web go at once: as many as the line carries. A few to begin with, one more for each answer
//! that comes quickly, so a fast line has all of them within a few round trips; half as many when answers come slowly.
//!
//! With 48 always at once, a line of 1 Mbit/s (a phone's hotspot, a hotel's) was cut in 48, each tile took longer than a
//! request was given, and it was all thrown away and asked for again: one tile in 90 s, the line kept full for nothing
//! (the code review of 25 December 2026).

use std::time::{Duration, Instant};

/// Requests at once to begin with. (32 connections opened at once took 1 to 5 s for their first answers, the root's
/// tilesets among them)
const FIRST: usize = 4;
/// The fewest: with one, a connection that hangs would hold up everything
const LEAST: usize = 2;
/// An answer's body that took this long at most is a quick one, and one that took longer than SLOW a slow one. (Its body
/// alone: a server that thinks for long, or is far away, isn't a slow line, and more at once are as quick there)
const QUICK: Duration = Duration::from_millis(2500);
const SLOW: Duration = Duration::from_secs(5);

/// How a request went, as far as the line's concerned
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Went {
    /// Its answer's body took so long
    Took(Duration),
    /// Nothing came any more
    Stalled,
    /// It says nothing of the line: refused, no connection, a wait for another's answer
    Untold,
}

/// How many requests go at once, by how those before them went
#[derive(Debug)]
pub struct Pace {
    most: usize,
    at_once: usize,
    /// Those under way
    busy: usize,
    /// When as many were last under way as may be
    full: Option<Instant>,
    /// When they were last halved: what was asked for before then was among too many, and says nothing of now
    halved: Option<Instant>,
}

impl Pace {
    pub fn new(most: usize) -> Pace {
        Pace { most, at_once: FIRST.min(most), busy: 0, full: None, halved: None }
    }

    pub fn at_once(&self) -> usize {
        self.at_once
    }

    /// Whether another may begin
    pub fn room(&self) -> bool {
        self.busy < self.at_once
    }

    pub fn begin(&mut self, now: Instant) {
        self.busy += 1;
        if !self.room() {
            self.full = Some(now);
        }
    }

    /// One that began then is over
    pub fn end(&mut self, began: Instant, went: Went, now: Instant) {
        let busy = self.busy;
        self.busy = busy.saturating_sub(1);
        let (quick, slow) = match went {
            Went::Took(long) => (long <= QUICK, long > SLOW),
            Went::Stalled => (false, true),
            Went::Untold => (false, false),
        };
        if quick && self.full.is_some_and(|full| full >= began) {
            // (not while fewer are asked for: how the line takes as many isn't known by those)
            self.at_once = (self.at_once + 1).min(self.most);
        }
        if slow && self.halved.is_none_or(|halved| began >= halved) {
            self.at_once = (self.at_once.min(busy) / 2).max(LEAST).min(self.most);
            self.halved = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// So many tiles of so many bytes fetched over a line of so many bytes a second, shared evenly by those under way,
    /// from a server that answers after so long (s): how long it took, the longest a tile's body did, and how many at once
    /// there were after each second
    fn fetched(pace: &mut Pace, tiles: usize, bytes: f64, line: f64, answers: f64) -> (f64, f64, Vec<usize>) {
        const STEP: f64 = 0.01;
        let start = Instant::now() + Duration::from_secs(1000);
        let at = |t: f64| start + Duration::from_secs_f64(t);
        // Those under way: when each began, and what's left of its body
        let mut on: Vec<(f64, f64)> = Vec::new();
        let (mut asked, mut t, mut longest, mut seconds) = (0, 0.0, 0f64, Vec::new());
        while asked < tiles || !on.is_empty() {
            while asked < tiles && pace.room() {
                pace.begin(at(t));
                on.push((t, bytes));
                asked += 1;
            }
            t += STEP;
            let coming = on.iter().filter(|(began, _)| t > began + answers).count().max(1) as f64;
            for (_, left) in on.iter_mut().filter(|(began, _)| t > began + answers) {
                *left -= line * STEP / coming;
            }
            on.retain(|&(began, left)| {
                if left <= 0.0 {
                    let took = t - began - answers;
                    longest = longest.max(took);
                    pace.end(at(began), Went::Took(Duration::from_secs_f64(took)), at(t));
                }
                left > 0.0
            });
            if t >= (seconds.len() + 1) as f64 {
                seconds.push(pace.at_once());
            }
        }
        (t, longest, seconds)
    }

    #[test]
    fn as_many_at_once_as_the_line_carries() {
        // 1 Mbit/s: the line's never idle, and no tile's given so little of it that it takes for ever
        let (took, longest, seconds) = fetched(&mut Pace::new(48), 100, 100_000.0, 125_000.0, 0.1);
        assert!(took < 85.0 && longest < 12.0, "{took} s for 80 s of tiles, one of them {longest} s: {seconds:?}");
        // 100 Mbit/s, the server far away: all of them within two seconds
        let (_, _, seconds) = fetched(&mut Pace::new(48), 1000, 100_000.0, 12_500_000.0, 0.15);
        assert!(seconds[0] >= 24 && seconds[1] == 48, "{seconds:?}");
        // A server that thinks for 6 s isn't a slow line
        let (_, _, seconds) = fetched(&mut Pace::new(48), 1000, 100_000.0, 12_500_000.0, 6.0);
        assert_eq!(seconds.iter().max(), Some(&48), "{seconds:?}");
    }

    #[test]
    fn a_line_that_changes() {
        // From a fast line onto a slow one: what's under way then takes long, once
        let mut pace = Pace::new(48);
        fetched(&mut pace, 1000, 100_000.0, 12_500_000.0, 0.1);
        assert_eq!(pace.at_once(), 48);
        let (_, _, seconds) = fetched(&mut pace, 150, 100_000.0, 125_000.0, 0.1);
        assert!(seconds.last().is_some_and(|n| (LEAST..=8).contains(n)), "{seconds:?}");
        // No line at all: the fewest. All those asked for at once and lost are one halving
        let (now, later) = (Instant::now(), |s| Instant::now() + Duration::from_secs(s));
        let mut pace = Pace { at_once: 32, ..Pace::new(48) };
        (0..32).for_each(|_| pace.begin(now));
        (0..32).for_each(|_| pace.end(now, Went::Stalled, later(20)));
        assert_eq!(pace.at_once(), 16);
        for round in 1..5 {
            let n = pace.at_once();
            (0..n).for_each(|_| pace.begin(later(20 * round + 1)));
            (0..n).for_each(|_| pace.end(later(20 * round + 1), Went::Stalled, later(20 * round + 20)));
        }
        assert_eq!(pace.at_once(), LEAST);
        // And back
        fetched(&mut pace, 1000, 100_000.0, 12_500_000.0, 0.1);
        assert_eq!(pace.at_once(), 48);
    }

    #[test]
    fn no_more_than_the_threads() {
        for most in 0..4 {
            let mut pace = Pace::new(most);
            assert_eq!(pace.room(), most > 0);
            for went in [Went::Stalled, Went::Untold, Went::Took(QUICK), Went::Took(2 * SLOW), Went::Took(QUICK)] {
                pace.begin(Instant::now());
                pace.end(Instant::now(), went, Instant::now());
                assert!(pace.at_once() <= most && (most == 0 || pace.room()));
            }
        }
    }
}
