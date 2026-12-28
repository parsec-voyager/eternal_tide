//! The one request Google bills: a tileset's root, which starts a session of some three hours that the tiles under it are
//! asked for in. Nothing else asks for a root, and whatever holds a player's bill down is here:
//!
//! - A web tileset's root is asked for once and kept for the run (root()), so a map flown again after another is in the
//!   session it began; the next one is asked for once that has run out, and is SESSION_MIN old (tileset.rs, renew()).
//! - Google's are counted, this run's and the last 24 hours' (starts()). Those are kept in a file of the host's
//!   (keep_in()), so the game opened again goes on counting.
//! - No more than the host's limit (at_most()) are started in 24 hours: past it a root is refused here ("limit"), and
//!   Google isn't asked. Nor is it where one can't be counted, the file unreadable or the disk full ("uncounted"), and two
//!   games on one machine count one after the other (Count::hold()).

use crate::loader::Failed;
use std::fs::{File, TryLockError};
use std::io::ErrorKind;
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
/// How long another game on this machine is waited for while it counts one (s): it takes it a few milliseconds
const COUNTS: f64 = 1.0;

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

    /// The file kept from any other game on this machine till what's returned is dropped, so that none counts between this
    /// one's reading and its writing. (A file beside it is locked, as it's a new one each time it's written; the lock goes
    /// with the game that has it, however that ends. A system with no such locks, or no file: not kept from anyone)
    fn hold(&self) -> std::io::Result<Option<File>> {
        let Some(file) = &self.file else { return Ok(None) };
        let lock = File::options().create(true).truncate(false).write(true).open(file.with_extension("lock"))?;
        let began = Instant::now();
        loop {
            match lock.try_lock() {
                Ok(()) => return Ok(Some(lock)),
                Err(TryLockError::Error(e)) if e.kind() == ErrorKind::Unsupported => return Ok(None),
                Err(TryLockError::Error(e)) => return Err(e),
                Err(TryLockError::WouldBlock) if began.elapsed().as_secs_f64() > COUNTS => {
                    return Err(ErrorKind::TimedOut.into());
                }
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(2)),
            }
        }
    }

    /// The file's in place of those here: another game on this machine may have started one since. (No file yet: these)
    fn read(&mut self) -> std::io::Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        match std::fs::read(file) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                self.times = text.lines().filter_map(|line| line.trim().parse().ok()).collect();
                Ok(())
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }

    fn write(&self) -> std::io::Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        let text: String = self.times.iter().map(|time| format!("{time}\n")).collect();
        let part = file.with_extension("part");
        std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, file))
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

    /// Another one started now, if there may be one: "limit" where there may not, "uncounted" where it couldn't be written
    /// down, which the next one would know nothing of. (Any number allowed: written down if it can be)
    fn start(&mut self, now: u64) -> Result<(), &'static str> {
        let uncounted = |_| if self.most.is_some() { Err("uncounted") } else { Ok(None) };
        let _held = self.hold().or_else(uncounted)?;
        let read = self.read();
        let room = self.starts(now).wait == 0;
        if room {
            self.times.push(now);
        }
        // (without room too: those later than now, put to now, are a day old some day)
        let written = read.and_then(|()| self.write());
        if !room {
            return Err("limit");
        }
        if written.is_err() && self.most.is_some() {
            self.times.pop();
            return Err("uncounted");
        }
        self.run += 1;
        Ok(())
    }

    /// The one started then was none: Google said no, or wasn't reached. (Where the file can't be had it stays in that:
    /// one too many counted, never one too few)
    fn take_back(&mut self, then: u64) {
        let held = self.hold();
        let read = held.is_ok() && self.read().is_ok();
        if let Some(at) = self.times.iter().rposition(|time| *time == then) {
            self.times.remove(at);
        }
        self.run = self.run.saturating_sub(1);
        if read {
            let _ = self.write();
        }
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
    if let Err(why) = count().start(then) {
        let message = match why {
            "limit" => "as many sessions with Google in 24 hours as the game may start",
            _ => "a session with Google that couldn't be counted, so it wasn't started",
        };
        return Err(Failed { refusal: Some(why), ..Failed::here(message.into()) });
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
    // (one that can't be read is said at the next start)
    let _ = count.read();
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

    fn made_up(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("eternal_return_{name}_{}", std::process::id()))
    }

    fn clear(file: &Path) {
        for each in [file.to_path_buf(), file.with_extension("lock")] {
            std::fs::remove_file(each).unwrap();
        }
    }

    /// The sessions of a day, across two runs of the game: no more than its limit, the next as the oldest is a day old
    #[test]
    fn as_many_as_there_may_be() {
        let file = made_up("starts");
        std::fs::write(&file, "1000\nnot a time\n80000\n").unwrap();
        let run = |most| Count { most, file: Some(file.clone()), ..Count::default() };
        let hour = 3600;
        let t = 1000 + DAY + 5;
        // (the first of the file's is over a day old by now)
        let mut first = run(Some(3));
        assert!(first.start(t).is_ok() && first.start(t + hour).is_ok());
        assert_eq!(first.start(t + 2 * hour), Err("limit"));
        let full = first.starts(t + 2 * hour);
        assert_eq!(full, Starts { run: 2, day: 3, most: Some(3), wait: 80000 + DAY - t - 2 * hour });
        // Opened again, and another beside it: they count together
        let mut second = run(Some(4));
        assert_eq!([second.start(t + 2 * hour), second.start(t + 2 * hour)], [Ok(()), Err("limit")]);
        assert_eq!((second.run, second.times.len()), (1, 4));
        first.most = Some(4);
        assert_eq!(first.start(t + 3 * hour), Err("limit"));
        // One that was none, and a lower limit: the wait is for as many as are over it
        second.take_back(t + 2 * hour);
        assert_eq!(second.starts(t + 2 * hour), Starts { run: 0, day: 3, most: Some(4), wait: 0 });
        second.most = Some(1);
        assert_eq!(second.starts(t + 2 * hour).wait, DAY - hour);
        second.most = Some(0);
        assert_eq!(second.start(t + 9 * DAY), Err("limit"));
        // Any number, and the clock put back a year: a day later there's nothing left of those
        let mut free = run(None);
        assert!((0..50).all(|k| free.start(t + k).is_ok()) && free.starts(t + 50).day >= 50);
        free.most = Some(3);
        assert_eq!([free.start(5), free.start(5 + DAY)], [Err("limit"), Ok(())]);
        clear(&file);
    }

    /// One that can't be written down isn't started, and a file that can't be read is no empty one (till 28 December 2026
    /// each start read the old count again, and any number were made)
    #[test]
    fn none_that_cant_be_counted() {
        let file = made_up("uncounted");
        let hour = 3600;
        std::fs::write(&file, "1000\n").unwrap();
        let mut count = Count { most: Some(2), file: Some(file.clone()), ..Count::default() };
        // (nothing can be written over a folder)
        let part = file.with_extension("part");
        std::fs::create_dir(&part).unwrap();
        for k in 0..5 {
            assert_eq!(count.start(1000 + k), Err("uncounted"), "start {k}");
        }
        assert_eq!((count.run, count.times.len()), (0, 1));
        // With any number allowed there's nothing to hold them to
        count.most = None;
        assert_eq!(count.start(1000 + hour), Ok(()));
        count.most = Some(2);
        std::fs::remove_dir(&part).unwrap();
        assert_eq!([count.start(1000 + hour), count.start(1000 + hour)], [Ok(()), Err("limit")]);
        // One in the file that Google wasn't reached for, taken back when it can't be: it still counts
        std::fs::create_dir(&part).unwrap();
        count.take_back(1000 + hour);
        assert_eq!(count.start(1000 + hour), Err("limit"));
        std::fs::remove_dir(&part).unwrap();
        clear(&file);
        std::fs::create_dir(&file).unwrap();
        count.most = Some(9);
        assert_eq!(count.start(1000 + hour), Err("uncounted"));
        std::fs::remove_dir(&file).unwrap();
        std::fs::remove_file(file.with_extension("lock")).unwrap();
    }

    /// Games side by side, each with its own count of the one file, start no more between them than one may (till 28
    /// December 2026 two could both read it before either wrote)
    #[test]
    fn games_side_by_side() {
        let file = made_up("side_by_side");
        for round in 0..20 {
            let _ = std::fs::remove_file(&file);
            let gate = std::sync::Barrier::new(4);
            let started: usize = std::thread::scope(|games| {
                let game = || {
                    let mut count = Count { most: Some(5), file: Some(file.clone()), ..Count::default() };
                    gate.wait();
                    (0..5).filter(|k| count.start(1000 + k).is_ok()).count()
                };
                let games: Vec<_> = (0..4).map(|_| games.spawn(game)).collect();
                games.into_iter().map(|game| game.join().unwrap()).sum()
            });
            assert_eq!(started, 5, "round {round}");
        }
        clear(&file);
    }
}
