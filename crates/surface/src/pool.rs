//! The builds' worker threads, one pool for every map of a host that has no workers of its own (the Blender
//! add-on). A job is a closure under a key (its owner, and which of the owner's
//! builds it is); the workers take the waiting job with the lowest priority first, the earliest of those as good. A
//! job asked for again while it still waits takes the new closure and priority in its old place in line; one under way
//! is left to finish. What a job returns waits for its owner ([`Pool::finished`]), each result handed out once.
//!
//! The two kinds of worker: [`workers`] of them always, and [`EXTRA_WORKERS`] that join in only while a map is behind:
//! an extra one takes a job only while [`EXTRA_BACKLOG`] jobs worth [`EXTRA_WORTH`] or more wait (a job's worth is its
//! priority's negative: settle.rs). A third build at once halves what a map that's behind is missing (a smooth Penrose
//! map in a fast dive: 30% of the view to 18%), but costs the host's own thread 1.5 to 3 ms a frame on a Mac with four
//! fast cores, twice the frames over 33 ms: only once that many wait is it a third of that, and most of the gain.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

pub const EXTRA_WORKERS: usize = 1;
pub const EXTRA_WORTH: f64 = 1.0;
pub const EXTRA_BACKLOG: usize = 24;
/// How often an extra worker with nothing to take looks again: a waiting job's priority changes without a word
/// ([`Pool::rate`])
const EXTRA_LOOKS: Duration = Duration::from_millis(50);

/// Whose a job is (a map's number), and which of its builds: the engine's name ("floor", "parts", ...) and the build's
/// own number (a level)
pub type Key = (u64, &'static str, i64);

/// A job's result: what its closure returned, or why it failed (its error, or its panic's message)
pub type Outcome = Result<Box<dyn Any + Send>, String>;

type Work = Box<dyn FnOnce() -> Outcome + Send>;

/// A finished job: its key, what it returned and how long it ran (s)
pub struct Done {
    pub key: Key,
    pub result: Outcome,
    pub ran: f64,
}

/// A job asked for and not finished: its number (its place in line, and which of a key's jobs a result is of), its
/// priority, and its work while it waits (None once a worker has taken it)
struct Job {
    number: u64,
    priority: f64,
    work: Option<Work>,
}

#[derive(Default)]
struct Queue {
    asked: u64,
    /// The jobs waiting or under way. A job dropped while it ran ([`Pool::cancel`]) is no longer here, but its key is
    /// still in `running` until its worker is done with it.
    jobs: BTreeMap<Key, Job>,
    running: BTreeSet<Key>,
    done: Vec<Done>,
    threads: usize,
}

/// What a job asked for became
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// In line: new, or in place of the one of its key still waiting
    Submitted,
    /// The key's job is under way: left to finish
    Running,
}

pub struct Pool {
    shared: Arc<(Mutex<Queue>, Condvar)>,
    workers: usize,
}

/// The machine's fast physical cores: a Mac's performance cores (an M1's 4 of its 8), elsewhere its logical processors
/// halved (two threads a core, as most have); at least 1
fn fast_cores() -> usize {
    #[cfg(target_os = "macos")]
    for name in ["hw.perflevel0.physicalcpu", "hw.physicalcpu"] {
        let asked = std::process::Command::new("sysctl").args(["-n", name]).output();
        if let Some(found) = asked.ok().and_then(|out| String::from_utf8(out.stdout).ok()?.trim().parse::<usize>().ok())
        {
            return found.max(1);
        }
    }
    (std::thread::available_parallelism().map_or(2, |n| n.get()) / 2).max(1)
}

/// How many workers always work: the fast cores but two, kept for the host's own thread and its drawing, at least 2
/// and at most 4. (On an M1, 4 performance cores and so 2 workers, a third took every map's tick up 1.2 to 2.5 ms and
/// made frames over 33 ms come 1.5 to 2 times as often, for about 1.5 points less of the view missing on one map.)
fn workers() -> usize {
    fast_cores().saturating_sub(2).clamp(2, 4)
}

/// A number for a map in the pool, no other's
pub fn owner() -> u64 {
    static MAPS: AtomicU64 = AtomicU64::new(1);
    MAPS.fetch_add(1, Ordering::Relaxed)
}

/// The process's pool, its threads started with its first job
pub fn pool() -> &'static Pool {
    static POOL: OnceLock<Pool> = OnceLock::new();
    POOL.get_or_init(|| Pool::new(workers()))
}

fn locked(shared: &(Mutex<Queue>, Condvar)) -> MutexGuard<'_, Queue> {
    // (no job runs while it's held, so a poisoned lock's queue is whole)
    shared.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The next job for a worker, an extra one's only among those worth it (see the module's doc)
fn next(queue: &mut Queue, extra: bool) -> Option<(Key, u64, Work)> {
    let waiting = queue.jobs.iter().filter(|(key, job)| {
        job.work.is_some() && !queue.running.contains(key) && (!extra || job.priority <= -EXTRA_WORTH)
    });
    if extra && waiting.clone().count() < EXTRA_BACKLOG {
        return None;
    }
    let (&key, _) = waiting.min_by(|(_, a), (_, b)| a.priority.total_cmp(&b.priority).then(a.number.cmp(&b.number)))?;
    let job = queue.jobs.get_mut(&key)?;
    let taken = (key, job.number, job.work.take()?);
    queue.running.insert(key);
    Some(taken)
}

fn work(shared: &(Mutex<Queue>, Condvar), extra: bool) {
    let mut queue = locked(shared);
    loop {
        let Some((key, number, job)) = next(&mut queue, extra) else {
            queue = if extra {
                shared.1.wait_timeout(queue, EXTRA_LOOKS).map_or_else(|e| e.into_inner().0, |(queue, _)| queue)
            } else {
                shared.1.wait(queue).unwrap_or_else(|poisoned| poisoned.into_inner())
            };
            continue;
        };
        drop(queue);
        let began = Instant::now();
        let result = catch_unwind(AssertUnwindSafe(job)).unwrap_or_else(|panic| {
            let told = panic.downcast_ref::<&str>().map(|s| s.to_string());
            Err(told.or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_else(|| "a panic".into()))
        });
        let ran = began.elapsed().as_secs_f64();
        queue = locked(shared);
        queue.running.remove(&key);
        if queue.jobs.get(&key).is_some_and(|job| job.number == number) {
            queue.jobs.remove(&key);
            queue.done.push(Done { key, result, ran });
        } else if queue.jobs.contains_key(&key) {
            // (asked for again while this one ran, dropped by then: it can be taken now. Every waiting worker woken:
            // an extra one that leaves it mustn't be the only one told)
            shared.1.notify_all();
        }
    }
}

impl Pool {
    pub fn new(workers: usize) -> Pool {
        Pool { shared: Arc::default(), workers }
    }

    fn queue(&self) -> MutexGuard<'_, Queue> {
        locked(&self.shared)
    }

    /// Have `job` worked out on a worker at `priority` (lower first)
    pub fn submit(&self, key: Key, priority: f64, job: Work) -> Asked {
        let mut queue = self.queue();
        let running = queue.running.contains(&key);
        match queue.jobs.get_mut(&key) {
            Some(kept) if kept.work.is_some() => {
                kept.priority = priority;
                kept.work = Some(job);
                return Asked::Submitted;
            }
            Some(_) => {
                debug_assert!(running);
                return Asked::Running;
            }
            None => {}
        }
        queue.asked += 1;
        let number = queue.asked;
        queue.jobs.insert(key, Job { number, priority, work: Some(job) });
        queue.done.retain(|done| done.key != key);
        let started = queue.threads;
        queue.threads = started.max(self.workers + EXTRA_WORKERS);
        drop(queue);
        self.shared.1.notify_all();
        for k in started..self.workers + EXTRA_WORKERS {
            let (shared, extra) = (self.shared.clone(), k >= self.workers);
            std::thread::Builder::new()
                .name(format!("er-builds-{k}"))
                .spawn(move || work(&shared, extra))
                .expect("a worker thread");
        }
        Asked::Submitted
    }

    /// A job still waiting rated again (its engine's value of it now). False if none of the key's waits.
    pub fn rate(&self, key: Key, priority: f64) -> bool {
        match self.queue().jobs.get_mut(&key) {
            Some(job) if job.work.is_some() => {
                job.priority = priority;
                true
            }
            _ => false,
        }
    }

    /// Whether the key's job is waiting or under way
    pub fn pending(&self, key: Key) -> bool {
        self.queue().jobs.contains_key(&key)
    }

    /// Whether the key's job is being worked on now, not just waiting
    pub fn running(&self, key: Key) -> bool {
        self.queue().jobs.get(&key).is_some_and(|job| job.work.is_none())
    }

    /// The key's job and result dropped, if any (one under way runs to its end and is thrown away)
    pub fn cancel(&self, key: Key) {
        let mut queue = self.queue();
        queue.jobs.remove(&key);
        queue.done.retain(|done| done.key != key);
    }

    /// An owner's finished jobs of an engine's, in the order they finished, each handed out once
    pub fn finished(&self, owner: u64, engine: &str) -> Vec<Done> {
        let mut queue = self.queue();
        let (mine, others) =
            std::mem::take(&mut queue.done).into_iter().partition(|done| done.key.0 == owner && done.key.1 == engine);
        queue.done = others;
        mine
    }

    /// Everything of an owner's dropped: its map is gone
    pub fn forget(&self, owner: u64) {
        let mut queue = self.queue();
        queue.jobs.retain(|key, _| key.0 != owner);
        queue.done.retain(|done| done.key.0 != owner);
    }

    /// Everything of an owner's engine's dropped
    pub fn forget_engine(&self, owner: u64, engine: &str) {
        let mut queue = self.queue();
        queue.jobs.retain(|key, _| key.0 != owner || key.1 != engine);
        queue.done.retain(|done| done.key.0 != owner || done.key.1 != engine);
    }

    /// How many jobs wait and how many are being worked on, every owner's
    pub fn counts(&self) -> (usize, usize) {
        let queue = self.queue();
        (queue.jobs.values().filter(|job| job.work.is_some()).count(), queue.running.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, Sender, channel};

    fn wait_for(what: impl Fn() -> bool) {
        let began = Instant::now();
        while !what() {
            assert!(began.elapsed() < Duration::from_secs(20), "waited too long");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// A job that says it began and then waits to be let go
    fn held(began: &Sender<i64>, number: i64) -> (Work, Sender<()>) {
        let (go, going): (Sender<()>, Receiver<()>) = channel();
        let began = began.clone();
        let work: Work = Box::new(move || {
            began.send(number).unwrap();
            going.recv().unwrap();
            Ok(Box::new(number))
        });
        (work, go)
    }

    fn value(done: &Done) -> i64 {
        *done.result.as_ref().unwrap().downcast_ref::<i64>().unwrap()
    }

    #[test]
    fn the_best_first_replaced_in_place_and_one_under_way_left_alone() {
        let pool = Pool::new(1);
        let (began, order) = channel();
        let (first, go) = held(&began, 0);
        assert_eq!(pool.submit((1, "floor", 0), 0.0, first), Asked::Submitted);
        assert_eq!(order.recv().unwrap(), 0);
        let quick = |number: i64| -> Work {
            let began = began.clone();
            Box::new(move || {
                began.send(number).unwrap();
                Ok(Box::new(number))
            })
        };
        assert_eq!(pool.submit((1, "floor", 0), -9.0, quick(99)), Asked::Running);
        assert!(pool.running((1, "floor", 0)) && !pool.rate((1, "floor", 0), 1.0));
        pool.submit((1, "floor", 1), -0.1, quick(1));
        pool.submit((1, "floor", 2), -0.5, quick(2));
        pool.submit((1, "floor", 3), -0.5, quick(3));
        pool.submit((1, "floor", 2), -0.5, quick(22));
        pool.submit((1, "floor", 4), -0.3, quick(4));
        assert!(pool.rate((1, "floor", 4), -0.9));
        pool.submit((1, "floor", 5), -0.9, quick(5));
        pool.cancel((1, "floor", 5));
        assert_eq!(pool.counts(), (4, 1));
        go.send(()).unwrap();
        wait_for(|| pool.counts() == (0, 0));
        assert_eq!(order.try_iter().collect::<Vec<_>>(), [4, 22, 3, 1]);
        assert!(pool.finished(2, "floor").is_empty() && pool.finished(1, "parts").is_empty());
        assert_eq!(pool.finished(1, "floor").iter().map(value).collect::<Vec<_>>(), [0, 4, 22, 3, 1]);
        assert!(pool.finished(1, "floor").is_empty());
    }

    #[test]
    fn a_job_dropped_under_way_leaves_nothing_and_the_next_of_its_key_waits_for_it() {
        let pool = Pool::new(2);
        let (began, order) = channel();
        let ((old, go), (new, go_new)) = (held(&began, 1), held(&began, 2));
        let key = (7, "floor", 3);
        pool.submit(key, 0.0, old);
        assert_eq!(order.recv().unwrap(), 1);
        pool.cancel(key);
        assert!(!pool.pending(key));
        assert_eq!(pool.submit(key, 0.0, new), Asked::Submitted);
        std::thread::sleep(Duration::from_millis(20));
        assert!(order.try_recv().is_err() && !pool.running(key));
        go.send(()).unwrap();
        assert_eq!(order.recv().unwrap(), 2);
        go_new.send(()).unwrap();
        wait_for(|| pool.counts() == (0, 0));
        assert_eq!(pool.finished(7, "floor").iter().map(value).collect::<Vec<_>>(), [2]);
    }

    #[test]
    fn a_failure_or_a_panic_is_its_owners_to_hear_of() {
        let pool = Pool::new(1);
        pool.submit((1, "floor", 1), 0.0, Box::new(|| Err("no place".into())));
        pool.submit((1, "floor", 2), 0.0, Box::new(|| panic!("level {} broke", 2)));
        pool.submit((1, "floor", 3), 0.0, Box::new(|| Ok(Box::new(3i64))));
        wait_for(|| pool.counts() == (0, 0));
        let done = pool.finished(1, "floor");
        let told: Vec<_> = done.iter().map(|d| d.result.as_ref().err().cloned()).collect();
        assert_eq!(told, [Some("no place".into()), Some("level 2 broke".into()), None]);
    }

    #[test]
    fn the_extra_worker_joins_in_only_when_many_worthy_jobs_wait() {
        let pool = Pool::new(1);
        let (began, order) = channel();
        let mut gates = Vec::new();
        let mut ask = |pool: &Pool, d: i64, priority: f64| {
            let (work, go) = held(&began, d);
            gates.push(go);
            pool.submit((1, "parts", d), priority, work);
        };
        ask(&pool, 0, -100.0);
        assert_eq!(order.recv().unwrap(), 0);
        for d in 1..EXTRA_BACKLOG as i64 {
            ask(&pool, d, -2.0);
        }
        ask(&pool, 100, -0.5);
        std::thread::sleep(2 * EXTRA_LOOKS);
        assert!(order.try_recv().is_err());
        ask(&pool, 200, -3.0);
        assert_eq!(order.recv_timeout(Duration::from_secs(20)).unwrap(), 200);
        for go in &gates {
            let _ = go.send(());
        }
        wait_for(|| pool.counts() == (0, 0));
    }
}
