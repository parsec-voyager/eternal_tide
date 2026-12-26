//! Loading: threads that fetch (HTTPS kept alive, mostly waiting on the network) and threads that decode what was
//! fetched (a tileset's JSON flattened, a model's Content with its texture's pixels), leaving the results for the frame
//! to take. A tileset comes with its root's tile, fetched as soon as the tileset is in: the view that needs a tileset
//! needs its root's tile, to draw or to stand in for what's under it (Google's finest tiles are each a tileset of their
//! own).
//!
//! Google: requests carry the key, which is never in a URL that's kept or in an error's text. The root's request
//! starts a session, the one request Google bills: a web tileset's root is asked for once and kept for the run
//! (KEPT_ROOTS), so the tiles flown again after another map are in the session they began.

use crate::content::{Content, Form, Trouble, decode_content};
use crate::geo::M4;
use crate::google::refusal;
use crate::pace::{Pace, Went};
use crate::records::{GLB, JSON, Records, content_kind, flatten, is_web};
use std::collections::VecDeque;
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

/// How long (s) a request may go with nothing coming, and the tree's root's in all. A tile's may take longer, a slow line's
/// share of it going on coming, but no longer than LONGEST
const TIMEOUT: u64 = 20;
const LONGEST: u64 = 120;
/// How much of an answer (bytes) comes between two looks whether its loader is still wanted
const PART: u64 = 1 << 14;
/// How a tile that's made up, or a file's, went: there's no line to it
const NO_LINE: Went = Went::Took(Duration::ZERO);
/// How often a fetcher waiting for a root another has asked for looks whether its own loader is still wanted (s)
const LOOK: f64 = 0.1;

/// A web tileset's root as first fetched this run, by its URL and the key it went with, and when. Its links carry the
/// session its request started (Google's: the one request Google bills, whose session the tiles under it are asked
/// for in), so a loader made again for the same tiles (a map of them flown again after another: the host's node for
/// it is a new one, its tileset and loader too) starts from it, in that session, rather than asking for the root
/// again. It's here from the moment it's asked for, and a loader that needs it meanwhile waits for it (ROOT_ANSWERED):
/// three maps of Google's passed through before the first root was in were three sessions (the code review of 24
/// December 2026). Forgotten when the session runs out (forget_session()), so the next one is asked for. Not a file's:
/// a synthetic tileset is written again for each map's place.
static KEPT_ROOTS: Mutex<Vec<KeptRoot>> = Mutex::new(Vec::new());
static ROOT_ANSWERED: Condvar = Condvar::new();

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

/// Whose a job is: the tree's generation, the node, and when it was asked for its row's epoch and the tileset's session (its
/// count)
pub type Key = (u64, usize, u32, u32);

pub struct Job {
    pub key: Key,
    pub url: String,
    pub kind: u8,
    pub transform: Option<M4>,
    pub add: bool,
    pub error: f64,
    /// The tree's root's tileset (a web one's kept for the run: KEPT_ROOTS)
    pub root: bool,
    /// The tileset whose root's tile this is
    records: Option<Records>,
}

/// What couldn't be fetched or read: why (the key never in it), the server's status if it gave one, and whether it's
/// who asks that a web server said no to (google::refusal(), or "offline": no server answered)
#[derive(Debug, Clone)]
pub struct Failed {
    pub message: String,
    pub status: Option<u16>,
    pub refusal: Option<&'static str>,
}

impl Failed {
    /// One that no server has to do with
    fn here(message: String) -> Failed {
        Failed { message, status: None, refusal: None }
    }
}

// (a tileset's records beside a tile's content: one handed over a load, not kept in bulk)
#[allow(clippy::large_enum_variant)]
pub enum Loaded {
    /// A tileset, with its root's tile if it has one and it came
    Tileset(Records, Option<Content>),
    Tile(Content),
    /// A tile in a format that isn't read: which (Trouble::Format)
    Unread(String),
}

struct Queues {
    jobs: VecDeque<Job>,
    /// How many of the jobs are fetched at once
    pace: Pace,
    fetched: VecDeque<(Job, Vec<u8>)>,
    results: VecDeque<(Key, Result<Loaded, Failed>)>,
}

struct Shared {
    queues: Mutex<Queues>,
    jobs_ready: Condvar,
    fetched_ready: Condvar,
    stopped: AtomicBool,
    requests: AtomicU64,
    received: AtomicU64,
    key: Option<String>,
    form: Form,
    agent: ureq::Agent,
}

pub struct Loader {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

/// The calling thread out of the frame's way: macOS's utility quality of service (run on the efficiency cores while
/// others want the performance ones), a lower priority elsewhere
fn to_background() {
    #[cfg(target_os = "macos")]
    // SAFETY: sets the calling thread's own quality of service
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0);
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    // SAFETY: on Linux a thread has its own nice value, and 0 is the calling thread
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
}

impl Shared {
    fn redact(&self, text: &str) -> String {
        match &self.key {
            Some(key) if !key.is_empty() => text.replace(key, "<key>"),
            _ => text.to_string(),
        }
    }

    /// A URL's (or a file's) bytes, and how it went, for the pace; the key added to a web request's query; a web server asked
    /// once more when no answer comes, or half of one, but not for the tree's root (root())
    fn get(&self, url: &str, root: bool) -> (Result<Vec<u8>, Failed>, Went) {
        if let Some(planet) = self.form.made_up {
            // (a tile is made up where others are decoded, from its URL alone)
            let made = match content_kind(url) {
                JSON => planet.tileset(url).map(|t| t.to_string().into_bytes()),
                _ => Ok(Vec::new()),
            };
            return (made.map_err(Failed::here), NO_LINE);
        }
        if !is_web(url) {
            let path = url.strip_prefix("file://").unwrap_or(url).split(['?', '#']).next().unwrap_or("");
            let read = std::fs::read(path).map_err(|e| Failed::here(format!("{path}: {e}")));
            return (read, NO_LINE);
        }
        let target = match &self.key {
            Some(key) => format!("{url}{}key={key}", if url.contains('?') { "&" } else { "?" }),
            None => url.to_string(),
        };
        let host = url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or("");
        // A kept-alive connection the server closed fails its next request: once more on another
        let mut last = Failed::here(String::new());
        for _attempt in 0..if root { 1 } else { 2 } {
            let (status, data, took) = match self.ask(&target, root) {
                Ok(answer) => answer,
                Err(error) => {
                    let message = self.redact(&format!("{host}: {error}"));
                    last = Failed { refusal: Some("offline"), ..Failed::here(message) };
                    // (not once more at once where nothing came for so long: the line's too full, or there is none)
                    match error {
                        ureq::Error::Timeout(_) => return (Err(last), Went::Stalled),
                        _ if self.stopped.load(Ordering::Relaxed) => return (Err(last), Went::Untold),
                        _ => continue,
                    }
                }
            };
            self.requests.fetch_add(1, Ordering::Relaxed);
            self.received.fetch_add(data.len() as u64, Ordering::Relaxed);
            if status != 200 {
                let message = self.redact(&format!("HTTP {status}: {}", error_message(&data)));
                return (Err(Failed { message, status: Some(status), refusal: refusal(status, &data) }), Went::Untold);
            }
            return (Ok(data), Went::Took(took));
        }
        (Err(last), Went::Untold)
    }

    /// One request's answer: its status, its body and how long the body took to come. A tile's is given up with the loader
    /// (the root's is of use to the next one: it began a session)
    fn ask(&self, target: &str, root: bool) -> Result<(u16, Vec<u8>, Duration), ureq::Error> {
        let longest = Some(Duration::from_secs(if root { TIMEOUT } else { LONGEST }));
        let response = self.agent.get(target).config().timeout_global(longest).build().call()?;
        let (status, began) = (response.status().as_u16(), Instant::now());
        let mut body = response.into_body();
        let mut reader = body.with_config().limit(1 << 28).reader();
        let mut data = Vec::new();
        loop {
            if reader.by_ref().take(PART).read_to_end(&mut data)? == 0 {
                return Ok((status, data, began.elapsed()));
            }
            if !root && self.stopped.load(Ordering::Relaxed) {
                return Err(std::io::Error::other("the tiles let go").into());
            }
        }
    }

    /// The tree's root's tileset: as kept this run for its URL and this key, or as another loader's request for it just now
    /// is answered, else fetched (and kept, if it's a web one: KEPT_ROOTS). Asked for once: a request whose answer was cut
    /// short has started a session all the same
    fn root(&self, url: &str) -> Result<Vec<u8>, Failed> {
        if !is_web(url) {
            return self.get(url, true).0;
        }
        let mut kept = KEPT_ROOTS.lock().unwrap_or_else(|e| e.into_inner());
        let mut waited = false;
        while let Some(root) = kept.iter().find(|r| r.is(url, &self.key)) {
            match &root.answer {
                Some(Ok(data)) => return Ok(data.clone()),
                Some(Err(failed)) if waited => return Err(failed.clone()),
                Some(Err(_)) => break,
                // (its request is over by now, one way or the other)
                None if root.at.elapsed() > Duration::from_secs(2 * TIMEOUT) => break,
                None => {}
            }
            if self.stopped.load(Ordering::Relaxed) {
                return Err(Failed::here("the tiles let go".into()));
            }
            waited = true;
            let look = Duration::from_secs_f64(LOOK);
            kept = ROOT_ANSWERED.wait_timeout(kept, look).unwrap_or_else(|e| e.into_inner()).0;
        }
        let put = |mut kept: MutexGuard<Vec<KeptRoot>>, answer| {
            kept.retain(|r| !r.is(url, &self.key));
            let (at, clock) = (Instant::now(), SystemTime::now());
            kept.push(KeptRoot { url: url.to_string(), key: self.key.clone(), answer, at, clock });
        };
        put(kept, None);
        let answer = self.get(url, true).0;
        put(KEPT_ROOTS.lock().unwrap_or_else(|e| e.into_inner()), Some(answer.clone()));
        ROOT_ANSWERED.notify_all();
        answer
    }
}

/// A web API's error response's message (Google's JSON, sometimes in a list), else its first bytes
fn error_message(data: &[u8]) -> String {
    let parsed: Option<serde_json::Value> = serde_json::from_slice(data).ok();
    let body = parsed.as_ref().map(|b| b.get(0).unwrap_or(b));
    match body.and_then(|b| b.pointer("/error/message")).and_then(|m| m.as_str()) {
        Some(message) => message.to_string(),
        None => String::from_utf8_lossy(&data[..data.len().min(200)]).to_string(),
    }
}

fn fetch(shared: Arc<Shared>) {
    to_background();
    loop {
        let (job, began) = {
            let mut queues = shared.queues.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if shared.stopped.load(Ordering::Relaxed) {
                    return;
                }
                if queues.pace.room()
                    && let Some(job) = queues.jobs.pop_front()
                {
                    let now = Instant::now();
                    queues.pace.begin(now);
                    break (job, now);
                }
                queues = shared.jobs_ready.wait(queues).unwrap_or_else(|e| e.into_inner());
            }
        };
        let (fetched, went) = match job.root {
            true => (shared.root(&job.url), Went::Untold),
            false => shared.get(&job.url, false),
        };
        let mut queues = shared.queues.lock().unwrap_or_else(|e| e.into_inner());
        queues.pace.end(began, went, Instant::now());
        // (this thread takes the next job; another one, should there be room for one more now)
        shared.jobs_ready.notify_one();
        match fetched {
            Ok(data) => {
                // Tilesets first: what's under them isn't known, nor asked for, till they're in
                if job.kind == JSON {
                    queues.fetched.push_front((job, data));
                } else {
                    queues.fetched.push_back((job, data));
                }
                shared.fetched_ready.notify_one();
            }
            Err(failed) => {
                // A tileset's root's tile that didn't come: the tileset without it
                let result = match job.records {
                    Some(records) => Ok(Loaded::Tileset(records, None)),
                    None => Err(failed),
                };
                queues.results.push_back((job.key, result));
            }
        }
    }
}

fn decode(shared: Arc<Shared>) {
    to_background();
    loop {
        let (job, data) = {
            let mut queues = shared.queues.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if shared.stopped.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(item) = queues.fetched.pop_front() {
                    break item;
                }
                queues = shared.fetched_ready.wait(queues).unwrap_or_else(|e| e.into_inner());
            }
        };
        let result = if job.kind == JSON {
            let records = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                serde_json::from_slice::<serde_json::Value>(&data)
                    .map_err(|e| format!("a tileset's JSON: {e}"))
                    .and_then(|tileset| {
                        flatten(&tileset, &job.url, job.transform, job.add, job.error, shared.form.globe)
                    })
            }))
            .unwrap_or_else(|_| Err("a tileset that can't be read".into()));
            match records {
                Ok(records) if !records.is_empty() && records.kinds[0] == GLB && records.urls[0].is_some() => {
                    // Its root's tile fetched now, before the jobs waiting, and the two given back as one
                    let root = Job {
                        key: job.key,
                        url: records.urls[0].clone().unwrap_or_default(),
                        kind: GLB,
                        transform: records.transforms[0],
                        add: false,
                        error: 0.0,
                        root: false,
                        records: Some(records),
                    };
                    let mut queues = shared.queues.lock().unwrap_or_else(|e| e.into_inner());
                    queues.jobs.push_front(root);
                    shared.jobs_ready.notify_one();
                    continue;
                }
                Ok(records) => Ok(Loaded::Tileset(records, None)),
                // (a web server's came whole, or it wouldn't be here)
                Err(message) => Err(Failed { status: is_web(&job.url).then_some(200), ..Failed::here(message) }),
            }
        } else {
            // (whatever a tile's bytes can do, a panic too, is a failure of that tile, not the end of this thread:
            // with its two decoders gone nothing would load any more, and nothing would say why)
            let content = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match shared.form.made_up {
                Some(planet) => planet.tile(&job.url, shared.form),
                None => decode_content(&data, job.transform.as_ref(), shared.form),
            }))
            .unwrap_or_else(|_| Err("a tile that can't be read".into()));
            match (job.records, content) {
                (Some(records), content) => Ok(Loaded::Tileset(records, content.ok())),
                (None, Ok(content)) => Ok(Loaded::Tile(content)),
                (None, Err(Trouble::Format(format))) => Ok(Loaded::Unread(format)),
                (None, Err(Trouble::Broken(message))) => Err(Failed::here(message)),
            }
        };
        let mut queues = shared.queues.lock().unwrap_or_else(|e| e.into_inner());
        queues.results.push_back((job.key, result));
    }
}

impl Loader {
    /// workers fetching and decoders decoding; key: Google's (None: none added); form: how the host takes the tiles
    pub fn new(key: Option<String>, workers: usize, decoders: usize, form: Form) -> Loader {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_resolve(Some(Duration::from_secs(TIMEOUT)))
            .timeout_connect(Some(Duration::from_secs(TIMEOUT)))
            .timeout_per_read(Some(Duration::from_secs(TIMEOUT)))
            .timeout_per_write(Some(Duration::from_secs(TIMEOUT)))
            .http_status_as_error(false)
            .max_idle_connections(workers + 8)
            .max_idle_connections_per_host(workers + 8)
            .user_agent("eternal_return")
            .build()
            .into();
        let shared = Arc::new(Shared {
            queues: Mutex::new(Queues {
                jobs: VecDeque::new(),
                pace: Pace::new(workers),
                fetched: VecDeque::new(),
                results: VecDeque::new(),
            }),
            jobs_ready: Condvar::new(),
            fetched_ready: Condvar::new(),
            stopped: AtomicBool::new(false),
            requests: AtomicU64::new(0),
            received: AtomicU64::new(0),
            key,
            form,
            agent,
        });
        let mut threads = Vec::new();
        for i in 0..workers {
            let shared = shared.clone();
            if let Ok(thread) =
                std::thread::Builder::new().name(format!("earth-fetch-{i}")).spawn(move || fetch(shared))
            {
                threads.push(thread);
            }
        }
        for i in 0..decoders {
            let shared = shared.clone();
            if let Ok(thread) =
                std::thread::Builder::new().name(format!("earth-decode-{i}")).spawn(move || decode(shared))
            {
                threads.push(thread);
            }
        }
        Loader { shared, threads }
    }

    /// A node's tileset or tile asked for; root: the tree's root's tileset (a web one's kept for the run, and taken
    /// from there if it's been fetched: KEPT_ROOTS)
    #[allow(clippy::too_many_arguments)]
    pub fn submit(&self, key: Key, url: String, kind: u8, transform: Option<M4>, add: bool, error: f64, root: bool) {
        let mut queues = self.shared.queues.lock().unwrap_or_else(|e| e.into_inner());
        queues.jobs.push_back(Job { key, url, kind, transform, add, error, root, records: None });
        self.shared.jobs_ready.notify_one();
    }

    /// The session of the root kept for url and this loader's key, if one is
    pub fn session(&self, url: &str) -> Option<Session> {
        let kept = KEPT_ROOTS.lock().unwrap_or_else(|e| e.into_inner());
        let root = kept.iter().find(|r| r.is(url, &self.shared.key) && r.came())?;
        Some(Session { came: root.at, age: root.age() })
    }

    /// That session as if the computer had slept so long since: a test's
    pub fn slept(&self, url: &str, long: Duration) {
        let mut kept = KEPT_ROOTS.lock().unwrap_or_else(|e| e.into_inner());
        for root in kept.iter_mut().filter(|r| r.is(url, &self.shared.key)) {
            root.clock -= long;
        }
    }

    /// The root kept for url and this loader's key forgotten (its session ran out): the next is asked for afresh
    pub fn forget_session(&self, url: &str) {
        let mut kept = KEPT_ROOTS.lock().unwrap_or_else(|e| e.into_inner());
        kept.retain(|r| !(r.is(url, &self.shared.key) && r.came()));
    }

    /// The next result, if one's in
    pub fn result(&self) -> Option<(Key, Result<Loaded, Failed>)> {
        self.shared.queues.lock().unwrap_or_else(|e| e.into_inner()).results.pop_front()
    }

    /// How many requests go at once now (pace.rs)
    pub fn at_once(&self) -> usize {
        self.shared.queues.lock().unwrap_or_else(|e| e.into_inner()).pace.at_once()
    }

    pub fn requests(&self) -> u64 {
        self.shared.requests.load(Ordering::Relaxed)
    }

    pub fn received(&self) -> u64 {
        self.shared.received.load(Ordering::Relaxed)
    }
}

impl Drop for Loader {
    /// The threads told to stop; not waited for (one may be in the middle of a request): threads.rs has them
    fn drop(&mut self) {
        // (told under the queues' lock: a thread between its look at the flag and its wait would miss it otherwise,
        // and wait for good)
        let queues = self.shared.queues.lock().unwrap_or_else(|e| e.into_inner());
        self.shared.stopped.store(true, Ordering::Relaxed);
        self.shared.jobs_ready.notify_all();
        self.shared.fetched_ready.notify_all();
        drop(queues);
        crate::threads::let_go(self.threads.drain(..));
    }
}
