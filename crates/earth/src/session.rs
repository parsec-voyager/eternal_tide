//! The one request Google bills: a tileset's root, which starts a session of some three hours that the tiles under it are
//! asked for in. Nothing else asks for a root, and whatever holds a player's bill down is here:
//!
//! - A web tileset's root is asked for once and kept for the run (root()), so a map flown again after another is in the
//!   session it began; the next one is asked for once that has run out, and is SESSION_MIN old (tileset.rs, renew()).
//! - Google's are counted, this run's and the last 24 hours' (starts()). Those are kept in a file of the host's
//!   (keep_in()), so the game opened again goes on counting.
//! - No more than the host's limit (at_most()) are started in 24 hours: past it a root is refused here ("limit"), and
//!   Google isn't asked.

use crate::loader::Failed;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How old (s) a session has to be before another is started in its place
pub const SESSION_MIN: f64 = 1800.0;
/// How often a fetcher waiting for a root another has asked for looks whether its own loader is still wanted (s)
const LOOK: f64 = 0.1;
/// What the limit is counted over (s)
const DAY: u64 = 24 * 3600;

/// A web tileset's root as first fetched this run, by its URL and the key it went with, and when. Its links carry the
/// session its request started, so a loader made again for the same tiles (a map of them flown again after another: the
/// host's node for it is a new one, its tileset and loader too) starts from it, in that session, rather than asking for the
/// root again. It's here from the moment it's asked for, and a loader that needs it meanwhile waits for it (ANSWERED):
/// three maps of Google's passed through before the first root was in were three sessions (the code review of 24
/// December 2026). Forgotten when the session runs out (forget()), so the next one is asked for. Not a file's:
/// a synthetic tileset is written again for each map's place.
static KEPT: Mutex<Vec<KeptRoot>> = Mutex::new(Vec::new());
static ANSWERED: Condvar = Condvar::new();

struct KeptRoot {
    url: String,
    key: Option<String>,
    /// None while it's being asked for. (Why it didn't come is for those who waited for it: the next asks again)
    answer: Option<Result<Vec<u8>, Failed>>,
    /// When it was asked for, then when it came; and by the computer's clock, which goes on while it sleeps
    at: Instant,
    clock: SystemTime,
}

impl KeptRoot {
    fn is(&self, url: &str, key: &Option<String>) -> bool {
        self.url == url && self.key == *key
    }

    fn came(&self) -> bool {
        matches!(self.answer, Some(Ok(_)))
    }

    /// How long ago (s) that was, a sleep in between counted (an Instant stands still in one, on a Mac and in the headset:
    /// flown on the next morning, a session that had run out was 10 minutes old by it, and too young to renew. The code
    /// review of 25 December 2026)
    fn age(&self) -> f64 {
        self.at.elapsed().max(self.clock.elapsed().unwrap_or_default()).as_secs_f64()
    }
}

/// A web tileset's session: when its root came (which tells it from the next one), and how old it is (s)
#[derive(Debug, Clone, Copy)]
pub struct Session {
    pub came: Instant,
    pub age: f64,
}

fn kept() -> MutexGuard<'static, Vec<KeptRoot>> {
    KEPT.lock().unwrap_or_else(|e| e.into_inner())
}

/// A web tileset's root: as kept this run for its URL and this key, or as another loader's request for it just now is
/// answered, else asked for (by ask, within `longest`; Google's, one with a key, counted) and kept. Asked for once: a request
/// whose answer was cut short has started a session all the same. stopped: its loader isn't wanted any more
pub(crate) fn root(
    url: &str,
    key: &Option<String>,
    longest: Duration,
    stopped: &AtomicBool,
    ask: impl FnOnce() -> Result<Vec<u8>, Failed>,
) -> Result<Vec<u8>, Failed> {
    let mut roots = kept();
    let mut waited = false;
    while let Some(root) = roots.iter().find(|r| r.is(url, key)) {
        match &root.answer {
            Some(Ok(data)) => return Ok(data.clone()),
            Some(Err(failed)) if waited => return Err(failed.clone()),
            Some(Err(_)) => break,
            // (its request is over by now, one way or the other)
            None if root.at.elapsed() > 2 * longest => break,
            None => {}
        }
        if stopped.load(Ordering::Relaxed) {
            return Err(Failed::here("the tiles let go".into()));
        }
        waited = true;
        let look = Duration::from_secs_f64(LOOK);
        roots = ANSWERED.wait_timeout(roots, look).unwrap_or_else(|e| e.into_inner()).0;
    }
    let put = |mut roots: MutexGuard<Vec<KeptRoot>>, answer| {
        roots.retain(|r| !r.is(url, key));
        roots.push(KeptRoot {
            url: url.to_string(),
            key: key.clone(),
            answer,
            at: Instant::now(),
            clock: SystemTime::now(),
        });
    };
    put(roots, None);
    let answer = if key.is_some() { counted(ask) } else { ask() };
    put(kept(), Some(answer.clone()));
    ANSWERED.notify_all();
    answer
}

/// The session of the root kept for url and key, if one is
pub(crate) fn of(url: &str, key: &Option<String>) -> Option<Session> {
    let roots = kept();
    let root = roots.iter().find(|r| r.is(url, key) && r.came())?;
    Some(Session { came: root.at, age: root.age() })
}

/// That session as if the computer had slept so long since: a test's
pub(crate) fn slept(url: &str, key: &Option<String>, long: Duration) {
    for root in kept().iter_mut().filter(|r| r.is(url, key)) {
        root.clock -= long;
    }
}

/// The root kept for url and key forgotten (its session ran out): the next is asked for afresh
pub(crate) fn forget(url: &str, key: &Option<String>) {
    kept().retain(|r| !(r.is(url, key) && r.came()));
}

/// Google's sessions counted: when each of the last day's was started (seconds since 1970, in order), and how many this run
#[derive(Debug, Default)]
struct Count {
    times: Vec<u64>,
    run: usize,
    most: Option<usize>,
    file: Option<PathBuf>,
}

static COUNT: Mutex<Count> = Mutex::new(Count { times: Vec::new(), run: 0, most: None, file: None });

/// Google's sessions started this run and in the last 24 hours, the most there may be in those, and how long (s) till another
/// may be started (0: now)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Starts {
    pub run: usize,
    pub day: usize,
    pub most: Option<usize>,
    pub wait: u64,
}

impl Count {
    /// Those of a day ago or more forgotten. (One later than now is of a clock put back since: it counts as long as one
    /// just started, and no longer than that)
    fn day(&mut self, now: u64) {
        for time in &mut self.times {
            *time = now.min(*time);
        }
        self.times.retain(|time| now - *time < DAY);
        self.times.sort_unstable();
    }

    /// The file's in place of those here: another game on this machine may have started one since
    fn read(&mut self) {
        if let Some(text) = self.file.as_ref().and_then(|file| std::fs::read_to_string(file).ok()) {
            self.times = text.lines().filter_map(|line| line.trim().parse().ok()).collect();
        }
    }

    /// (one that can't be written counts for this run)
    fn write(&self) {
        if let Some(file) = &self.file {
            let text: String = self.times.iter().map(|time| format!("{time}\n")).collect();
            let part = file.with_extension("part");
            let _ = std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, file));
        }
    }

    fn starts(&mut self, now: u64) -> Starts {
        self.day(now);
        let over = self.most.and_then(|most| (self.times.len() + 1).checked_sub(most));
        // (the one that has to be a day old for there to be room again; with none allowed at all, a day)
        let wait = match over {
            Some(over) if over > 0 => self.times.get(over - 1).map_or(DAY, |time| time + DAY - now),
            _ => 0,
        };
        Starts { run: self.run, day: self.times.len(), most: self.most, wait }
    }

    /// Another one started now, if there may be one
    fn start(&mut self, now: u64) -> bool {
        self.read();
        let room = self.starts(now).wait == 0;
        if room {
            self.times.push(now);
            self.run += 1;
        }
        // (without room too: those later than now, put to now, are a day old some day)
        self.write();
        room
    }

    /// The one started then was none: Google said no, or wasn't reached
    fn take_back(&mut self, then: u64) {
        self.read();
        if let Some(at) = self.times.iter().rposition(|time| *time == then) {
            self.times.remove(at);
        }
        self.run = self.run.saturating_sub(1);
        self.write();
    }
}

fn count() -> MutexGuard<'static, Count> {
    COUNT.lock().unwrap_or_else(|e| e.into_inner())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// A root of Google's asked for, within the limit and counted from before it's asked for
fn counted(ask: impl FnOnce() -> Result<Vec<u8>, Failed>) -> Result<Vec<u8>, Failed> {
    let then = now();
    if !count().start(then) {
        let message = "as many sessions with Google in 24 hours as the game may start".into();
        return Err(Failed { refusal: Some("limit"), ..Failed::here(message) });
    }
    let answer = ask();
    if answer.as_ref().is_err_and(|failed| failed.unasked) {
        count().take_back(then);
    }
    answer
}

/// The file that Google's sessions are counted in from now on, and those it has
pub fn keep_in(file: &Path) {
    let mut count = count();
    if count.file.as_deref() == Some(file) {
        return;
    }
    count.file = Some(file.to_path_buf());
    count.times.clear();
    count.read();
}

/// The most of Google's sessions to be started in 24 hours from now on (None: any number)
pub fn at_most(most: Option<usize>) {
    count().most = most;
}

pub fn starts() -> Starts {
    count().starts(now())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sessions of a day, across two runs of the game: no more than its limit, the next as the oldest is a day old
    #[test]
    fn as_many_as_there_may_be() {
        let file = std::env::temp_dir().join(format!("eternal_return_starts_{}", std::process::id()));
        std::fs::write(&file, "1000\nnot a time\n80000\n").unwrap();
        let run = |most| Count { most, file: Some(file.clone()), ..Count::default() };
        let hour = 3600;
        let t = 1000 + DAY + 5;
        // (the first of the file's is over a day old by now)
        let mut first = run(Some(3));
        assert!(first.start(t) && first.start(t + hour) && !first.start(t + 2 * hour));
        let full = first.starts(t + 2 * hour);
        assert_eq!(full, Starts { run: 2, day: 3, most: Some(3), wait: 80000 + DAY - t - 2 * hour });
        // Opened again, and another beside it: they count together
        let mut second = run(Some(4));
        assert!(second.start(t + 2 * hour) && !second.start(t + 2 * hour));
        assert_eq!((second.run, second.times.len()), (1, 4));
        first.most = Some(4);
        assert!(!first.start(t + 3 * hour));
        // One that was none, and a lower limit: the wait is for as many as are over it
        second.take_back(t + 2 * hour);
        assert_eq!(second.starts(t + 2 * hour), Starts { run: 0, day: 3, most: Some(4), wait: 0 });
        second.most = Some(1);
        assert_eq!(second.starts(t + 2 * hour).wait, DAY - hour);
        second.most = Some(0);
        assert!(!second.start(t + 9 * DAY));
        // Any number, and the clock put back a year: a day later there's nothing left of those
        let mut free = run(None);
        assert!((0..50).all(|k| free.start(t + k)) && free.starts(t + 50).day >= 50);
        free.most = Some(3);
        assert!(!free.start(5) && free.start(5 + DAY));
        std::fs::remove_file(&file).unwrap();
    }
}
