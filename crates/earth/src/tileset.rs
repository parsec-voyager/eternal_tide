//! A 3D Tiles tileset streamed (the add-on's tiles3d.Tileset): its tree, the tiles loaded, the loader, what a view
//! draws of it, and the ground under the drone.
//!
//! What's drawn (select()): the tileset's tree walked from its root, each tile's screen-space error (its geometric
//! error over its distance to its bounding box, in pixels) against the target, with HYSTERESIS. A tile is replaced by
//! its children in view once they're loaded (REPLACE; ADD draws both); where one isn't yet, the tile stands in for it,
//! drawn only within its footprint (a fallback), so a tile coming into view never takes the finer ones beside it back
//! to their parent's detail. Tiles out of the view, or behind the horizon, are left out, but for those straight below
//! the camera and around it, whose ground the drone measures to, and refined tiles' children out of view are loaded
//! too (prefetched). What's needed is loaded in the order the view misses it: the drone's ground, then whatever is
//! coarsest on screen, and of that what's nearest the middle of the view. Detail that the view's motion smears (ground
//! streaking past) isn't loaded until it slows (MOTION_SHARP); what's loaded is drawn at any speed.
//!
//! The tree is a row a node, a tileset's nodes a block of rows in a row, breadth first, so every node's children are
//! in a row too. Flying on, the tilesets no selection has walked for the longest are freed past NODES, their rows used
//! again: kept, the tree grew by a few thousand nodes a second of flight. Tiles that haven't been needed for a while
//! are dropped once their data passes the memory kept, the ones a view from where the camera is would miss least
//! first. Nothing is kept on disk: Google's terms allow storing their content only as their responses' cache headers
//! say.
//!
//! Google: the root's request starts a session, whose id its children's links carry; it's the only request Google
//! bills, made once a run (the loader keeps the root: a tileset made again, for the map flown again after another,
//! starts in the same session), or again if the session expires. What's loaded stays then, and the tree's links are asked
//! for in the new session (InSession).
//!
//! All of it on the frame's thread but the loading: a selection walks a thousand or two of the tree's nodes, well
//! under a millisecond here.
//!
//! A host can have several views of a tileset (Blender's viewports), each with its own selection, by name; the ground
//! is measured in one of them, the drone's ([`View::drone`]).

use crate::content::{Content, Form};
use crate::geo::{Globe, M4, V3, add, dot, length, sub, times, unit};
use crate::google;
use crate::ground::{TileMesh, line_meets_box, outside_box, segment_meets_box};
use crate::loader::{Failed, Loaded, Loader};
use crate::made_up::{Planet, ROOT, SOURCE};
use crate::records::{GLB, JSON, NONE, Records, in_session, is_web, session_of};
use crate::session::SESSION_MIN;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

pub const GOOGLE: &str = "google";

/// The most requests a second, and how many may go at once after a pause. Google allows 12,000 tile requests a
/// minute, 200 a second, and answers 429 past it.
const RATE: f64 = 185.0;
const RATE_BURST: f64 = 40.0;
/// How long a failed tile waits to be asked for again (s; doubling each time, up to RETRY_MAX)
const RETRY: f64 = 2.0;
const RETRY_MAX: f64 = 120.0;
/// How many selections ago a tile was last needed for it to count as lately (trim())
const KEEP_SELECTIONS: i64 = 60;
/// A tile that comes in when the last STALE selections didn't want it isn't made, unless it's wanted in the latest
/// selection of some view (Tileset::is_wanted())
const STALE: i64 = 4;
/// Detail the view's motion smears isn't loaded: a tile whose place moves up to MOTION_SHARP pixels a frame (of FRAME
/// seconds) across the screen is refined to the target error, a faster one to as many times the target as it's
/// faster, up to MOTION_MOST times. The view's motion is smoothed over MOTION_SMOOTH seconds.
const MOTION_SHARP: f64 = 8.0;
const MOTION_MOST: f64 = 4.0;
const MOTION_SMOOTH: f64 = 0.15;
const FRAME: f64 = 1.0 / 60.0;
/// The selection is made again once the camera moves this share of its distance to the nearest ground, or turns
/// about this many radians, or tiles were loaded or dropped (at most every SELECT_INTERVAL seconds for that), and for
/// moves and turns no sooner than SELECT_MIN_INTERVAL after the last
const SELECT_MOVE: f64 = 0.05;
const SELECT_TURN: f64 = 0.03;
const SELECT_INTERVAL: f64 = 0.1;
const SELECT_MIN_INTERVAL: f64 = 0.05;
/// The tree's nodes kept: past it, the tilesets no selection has walked for the longest are freed, but not ones walked
/// in the last PRUNE_KEEP selections
const NODES: usize = 150_000;
const PRUNE_KEEP: i64 = 30;
/// A tile refined stays refined until its screen-space error is this many times under the target
const HYSTERESIS: f64 = 1.25;
/// Tiles out of view whose siblings are in view are loaded too, as this many levels deeper than they are
const PREFETCH_LEVELS: f64 = 3.0;
/// The ground the drone measures to is selected within this many times its distance to it, in view or not, and
/// straight down from anywhere within this less one times it
const AROUND: f64 = 1.25;
/// The most holes a tile stands in for, clipped to their footprints
pub const MAX_HOLES: usize = 8;
/// A tileset's session has expired, and its root is asked for again: tile requests refused this many times in a row (once
/// with none loaded), the session at least SESSION_MIN seconds old
const SESSION_FAILURES: u32 = 24;
/// loaded_around() keeps the loaded tiles near a point this long (s), while it moves (and the reach grows) less than
/// this share of the reach
const AROUND_KEPT: f64 = 0.2;
const AROUND_MOVE: f64 = 0.1;

/// A node's state: its content's, or for a tileset's link its tileset's
const NEW: u8 = 0;
const QUEUED: u8 = 1;
const READY: u8 = 2;
const FAILED: u8 = 3;
/// A selection's marks
const REPLACED: u8 = 1;
const COVERED: u8 = 2;

/// How many are asked of the loader beyond those the line has at once (pace.rs): the next, ready as one ends. (More would
/// be of the view as it was: on a slow line they'd wait there for minutes)
const NEXT: usize = 8;

/// What the globe hides from a camera, in space scaled so what's under all its ground is a ball of radius 1
/// (Globe::inside()). By a sphere under the ellipsoid at its poles instead, everything near the equator stood 21 km over
/// it, and tiles were chosen hundreds of kilometers past the horizon.
struct Horizon {
    scale: V3,
    /// The way to the camera, and how far round the ball what's on it can be seen (radians)
    toward: V3,
    reach: f64,
}

impl Horizon {
    /// None for a camera inside the ball, which it hides nothing from
    fn from(scale: V3, camera: V3) -> Option<Horizon> {
        let c = [0, 1, 2].map(|k| camera[k] * scale[k]);
        let far = length(c);
        (far > 1.0).then(|| Horizon { scale, toward: times(c, 1.0 / far), reach: (1.0 / far).acos() })
    }

    /// Whether all of a volume (its center, its sphere's radius, its box's axes and half lengths) is past the horizon:
    /// further round the ball than the camera sees to its edge and its highest point sees over it
    fn hides(&self, center: V3, radius: f64, axes: &[V3; 3], halves: V3) -> bool {
        let scaled = |v: V3| [0, 1, 2].map(|k| v[k] * self.scale[k]);
        let c = scaled(center);
        let (q, r) = (length(c).max(1e-9), radius * self.scale[0].max(self.scale[2]));
        let up = times(c, 1.0 / q);
        // Its highest point's distance from the ball's middle: no more than its box reaches up over its center and its
        // sphere across (a flat tile's sphere alone is as high as the tile is wide)
        let rise: f64 = (0..3).map(|a| dot(scaled(axes[a]), up).abs() * halves[a]).sum();
        let top = (q + r).min((q + rise).hypot(r));
        let angle = length(sub(up, self.toward));
        let angle = 2.0 * (0.5 * angle).min(1.0).asin();
        angle - (r / q).min(1.0).asin() > self.reach + (1.0 / top.max(1.0)).acos()
    }
}

/// How a tileset loads and how much it keeps: the loader's threads, the most requests queued or in flight at once,
/// and the bytes of tiles kept before ones not needed lately are dropped
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub workers: usize,
    pub decoders: usize,
    pub in_flight: usize,
    pub memory: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { workers: 48, decoders: 2, in_flight: 56, memory: 500_000_000 }
    }
}

#[derive(Clone)]
struct Node {
    center: V3,
    radius: f64,
    axes: [V3; 3],
    halves: V3,
    error: f64,
    /// Whether the last selection that visited it refined it (the hysteresis)
    refined: bool,
    parent: i32,
    first_child: u32,
    child_count: u32,
    depth: i32,
    kind: u8,
    add: bool,
    state: u8,
    has_tile: bool,
    /// The last selection that needed it
    drawn: i64,
    block: u32,
    /// How many times its row has been freed (a load asked for before isn't its own any more)
    epoch: u32,
    url: Option<String>,
}

impl Node {
    fn empty() -> Node {
        Node {
            center: [0.0; 3],
            radius: 0.0,
            axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            halves: [0.0; 3],
            error: 0.0,
            refined: false,
            parent: -1,
            first_child: 0,
            child_count: 0,
            depth: 0,
            kind: NONE,
            add: false,
            state: NEW,
            has_tile: false,
            drawn: -1,
            block: 0,
            epoch: 0,
            url: None,
        }
    }
}

/// A tileset's rows: where they start, how many, the node that links to it (-1: the root's own), the blocks linked
/// from its nodes, and the last selection that walked it
struct Block {
    first: usize,
    count: usize,
    link: i32,
    children: HashSet<u32>,
    seen: i64,
}

/// A loaded tile: what the ground under the drone is found from, and what it's counted as
pub struct Tile {
    pub mesh: TileMesh,
    pub radius: f64,
    pub copyright: String,
    pub bytes: usize,
}

/// A view: its name among the host's, whether it's the drone's (whose selection the ground is measured in), the camera
/// (meters, on the tileset's globe), the way it looks, its sides' planes (in meters from the camera: n.x + d >= 0
/// inside, n unit), k (pixels per unit of the view's tangent: the screen-space error's scale) and the target error
/// (pixels)
#[derive(Debug, Clone)]
pub struct View {
    pub name: String,
    pub drone: bool,
    pub camera: V3,
    pub forward: V3,
    pub planes: Vec<[f64; 4]>,
    pub k: f64,
    pub target: f64,
}

/// What a view draws of a tileset: the tiles (node indexes), the fallbacks (tiles standing in for children not in
/// yet, drawn only within those children's footprints: (index, the holes' nodes)), whether they cover everything in
/// view (complete), and the ground selected, in view or not: its tiles and its fallbacks with their holes
#[derive(Debug, Clone, Default)]
pub struct Selection {
    pub draw: Vec<usize>,
    pub fallbacks: Vec<(usize, Vec<usize>)>,
    pub ground: Vec<usize>,
    pub ground_fallbacks: Vec<(usize, Vec<usize>)>,
    pub complete: bool,
    /// Which selection it is
    pub number: i64,
    wanted: Vec<usize>,
    asked: usize,
    applied: bool,
    camera: V3,
    forward: V3,
    key: (i64, u64, usize),
    made: f64,
    version: u64,
    smear: f64,
}

impl Selection {
    /// How many nodes the view wants that weren't loaded when it was made
    pub fn wanted(&self) -> usize {
        self.wanted.len()
    }
}

/// A hole's footprint for a host's shader (Tileset::hole_footprint()): its box seen from its up, in meters from the
/// tile's center: its center, and its two axes across its up with their half lengths
#[derive(Debug, Clone, Copy)]
pub struct Footprint {
    pub center: [f32; 3],
    pub axes: [[f32; 3]; 2],
    pub halves: [f32; 2],
}

/// A view's motion as of its last frame: when, where, facing, its velocity (meters a second) and how fast it turns
/// (radians a second)
type Moved = (f64, V3, V3, V3, f64);

/// What's kept of a view: its latest selection, and its motion
#[derive(Default)]
struct Kept {
    latest: Option<Selection>,
    motion: Option<Moved>,
}

/// The session a tileset's tiles are asked for in, as Google's are: its root's request starts one, whose id the root's
/// links carry
#[derive(Default)]
struct InSession {
    /// Its id (none: the root isn't in yet, or its links carry none)
    id: Option<String>,
    /// How many there have been: an answer to what was asked for in an earlier one says nothing of this one
    count: u32,
    /// When its root came (Loader::session(): another tileset of the same may have renewed it since)
    came: Option<Instant>,
    /// The tiles refused in a row
    refused: u32,
    /// The next one's root is on its way
    renewing: bool,
    /// It took over from another with the tree as it was, and nothing has come in it yet
    taken_over: bool,
}

/// The session a tileset's links carry
fn session_in(records: &Records) -> Option<String> {
    records.urls.iter().flatten().find_map(|url| session_of(url)).map(String::from)
}

/// The loaded tiles near a point (loaded_around()): when and where it was made, how wide, and the tiles, finest first
struct Around {
    made: f64,
    point: V3,
    wide: f64,
    rows: Vec<usize>,
}

pub struct Tileset {
    pub google: bool,
    /// Why Google doesn't give its tiles to who asks, while it doesn't: google::refusal()'s words, "offline", "limit" (as
    /// many of its sessions as the host allows) or "uncounted" (one that couldn't be written down: session.rs), or "none"
    /// for no key to ask with (and in those three it isn't asked)
    pub refused: Option<&'static str>,
    pub globe: Globe,
    root_url: String,
    limits: Limits,
    loader: Loader,
    started: Instant,
    generation: u64,
    nodes: Vec<Node>,
    hole_sums: Vec<i32>,
    shown_sums: Vec<i32>,
    marks: Vec<u8>,
    /// The rows used so far, freed ones among them; the tree's nodes
    size: usize,
    live: usize,
    transforms: HashMap<usize, M4>,
    /// node -> (failures, when it may be asked for again), for the failed
    retries: HashMap<usize, (u32, f64)>,
    /// Freed rows, (first, count) in order, for the next tilesets
    free: Vec<(usize, usize)>,
    blocks: HashMap<u32, Block>,
    next_block: u32,
    block_ids: Vec<u32>,
    tiles: HashMap<usize, Tile>,
    /// The tiles dropped since the host last asked (dropped())
    dropped: Vec<usize>,
    drops: u64,
    bytes: usize,
    in_flight: usize,
    selections: i64,
    /// The host's views by name, and the drone's among them
    views: HashMap<String, Kept>,
    drone_view: String,
    allowance: f64,
    allowed_at: f64,
    stale: u64,
    eye: Option<V3>,
    /// Counts the tree's and the tiles' changes
    version: u64,
    session: InSession,
    /// When the soonest of the failed loads may be asked for again (s; infinite with none to come): a selection is
    /// made then, the view moved or not (selection())
    retry_next: f64,
    pub loaded: u64,
    pruned: u64,
    /// What went wrong last (None once tiles load again)
    pub error_message: Option<String>,
    /// What some of its tiles are that isn't read (another tileset's than Google's: "WebP photos"), once one has come.
    /// It stays: what was coarser is drawn in those tiles' place, or nothing, for as long as it's flown
    pub unread: Option<String>,
    /// The tile ground() last found the ground in
    ground_tile: Option<usize>,
    around: Option<Around>,
    /// Whether what a shape's inside hides is chosen all the same (choose_hidden())
    hidden_too: bool,
}

impl Tileset {
    /// source: "google", a tileset's URL or path, or a made-up planet's (made_up::SOURCE and its folder); key: Google's;
    /// form: how the host takes the tiles
    pub fn new(source: &str, key: Option<String>, mut limits: Limits, mut form: Form) -> Tileset {
        let of_google = source == GOOGLE;
        let mut source = source;
        let mut trouble = None;
        if source.starts_with(SOURCE) || matches!(form.globe, Globe::Shape(_)) {
            // (a made-up planet's pictures have the walls' in them, and are made again if dropped: slower than a decoding.
            // And on a shape a view takes in more ground than the round Earth's shows, half again as many tiles low over a
            // town: past what's kept, every turn of the head loaded them all again)
            limits.memory *= 3;
        }
        if let Some(folder) = source.strip_prefix(SOURCE) {
            match Planet::at_path(folder) {
                Ok(planet) => {
                    form.made_up = Some(planet);
                    source = ROOT;
                    // (nothing to wait for: the work is all in the decoders)
                    limits.workers = 2;
                    limits.decoders =
                        std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1).clamp(1, 4));
                }
                Err(message) => trouble = Some(message),
            }
        }
        let error_message = trouble
            .or_else(|| (of_google && key.is_none()).then(|| "Earth needs a Google Maps key of your own".to_string()));
        let mut tileset = Tileset {
            google: of_google,
            refused: (of_google && key.is_none()).then_some("none"),
            globe: form.globe,
            root_url: match source {
                GOOGLE => google::root(),
                // (Windows' own separator, in a path: links are resolved between slashes)
                path if cfg!(windows) && !is_web(path) => path.replace('\\', "/"),
                other => other.to_string(),
            },
            limits,
            loader: Loader::new(key.filter(|_| of_google), limits.workers, limits.decoders, form),
            started: Instant::now(),
            generation: 0,
            nodes: Vec::new(),
            hole_sums: Vec::new(),
            shown_sums: Vec::new(),
            marks: Vec::new(),
            size: 0,
            live: 0,
            transforms: HashMap::new(),
            retries: HashMap::new(),
            free: Vec::new(),
            blocks: HashMap::new(),
            next_block: 0,
            block_ids: Vec::new(),
            tiles: HashMap::new(),
            dropped: Vec::new(),
            drops: 0,
            bytes: 0,
            in_flight: 0,
            selections: 0,
            views: HashMap::new(),
            drone_view: String::new(),
            allowance: RATE_BURST,
            allowed_at: 0.0,
            stale: 0,
            eye: None,
            version: 0,
            session: InSession::default(),
            retry_next: f64::INFINITY,
            loaded: 0,
            pruned: 0,
            error_message,
            unread: None,
            ground_tile: None,
            around: None,
            hidden_too: false,
        };
        tileset.reset();
        tileset
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// The tree from nothing: the root's tileset asked of the loader again (which keeps the session's)
    fn reset(&mut self) {
        self.generation += 1;
        self.nodes.clear();
        self.hole_sums.clear();
        self.shown_sums.clear();
        self.marks.clear();
        (self.size, self.live) = (0, 0);
        self.transforms.clear();
        self.retries.clear();
        self.retry_next = f64::INFINITY;
        self.free.clear();
        self.blocks.clear();
        self.next_block = 0;
        self.block_ids.clear();
        self.in_flight = 0;
        self.views.clear();
        self.around = None;
        self.ground_tile = None;
        self.session = InSession::default();
        // The root: a link to the root's tileset, a block of its own
        let root = self.allocate(1);
        let node = &mut self.nodes[root];
        node.radius = 1.0e30;
        node.halves = [1.0e30; 3];
        node.error = 1.0e30;
        node.kind = JSON;
        node.url = Some(self.root_url.clone());
        self.new_block(root, 1, -1);
        self.live = 1;
    }

    // ----- the tree -----

    /// count rows in a row for a tileset's nodes: the first freed run they fit in (the rest of it stays free), else
    /// new ones
    fn allocate(&mut self, count: usize) -> usize {
        for k in 0..self.free.len() {
            let (first, room) = self.free[k];
            if room >= count {
                if room == count {
                    self.free.remove(k);
                } else {
                    self.free[k] = (first + count, room - count);
                }
                return first;
            }
        }
        let first = self.size;
        self.size += count;
        if self.nodes.len() < self.size {
            self.nodes.resize(self.size, Node::empty());
            self.hole_sums.resize(self.size, 0);
            self.shown_sums.resize(self.size, 0);
            self.marks.resize(self.size, 0);
        }
        first
    }

    /// Rows freed, joined with the freed runs beside them
    fn release(&mut self, first: usize, count: usize) {
        let k = self.free.partition_point(|run| run.0 < first);
        self.free.insert(k, (first, count));
        if k + 1 < self.free.len() && first + count == self.free[k + 1].0 {
            self.free[k].1 += self.free.remove(k + 1).1;
        }
        if k > 0 && self.free[k - 1].0 + self.free[k - 1].1 == first {
            self.free[k - 1].1 += self.free.remove(k).1;
        }
    }

    /// A block for a tileset's rows, linked from node link (-1: the root's own)
    fn new_block(&mut self, first: usize, count: usize, link: i32) -> u32 {
        let id = self.block_ids.pop().unwrap_or_else(|| {
            self.next_block += 1;
            self.next_block - 1
        });
        self.blocks.insert(id, Block { first, count, link, children: HashSet::new(), seen: self.selections });
        for node in &mut self.nodes[first..first + count] {
            node.block = id;
        }
        if link >= 0 {
            let above = self.nodes[link as usize].block;
            if let Some(block) = self.blocks.get_mut(&above) {
                block.children.insert(id);
            }
        }
        id
    }

    /// A tileset's tiles under the node that linked to it (its root becomes the node's child): a block of rows
    fn add_records(&mut self, link: usize, records: Records) {
        let count = records.len();
        let first = self.allocate(count);
        let above_depth = self.nodes[link].depth;
        for i in 0..count {
            let epoch = self.nodes[first + i].epoch;
            self.nodes[first + i] = Node {
                center: records.centers[i],
                radius: records.radii[i],
                axes: records.axes[i],
                halves: records.halves[i],
                error: records.errors[i],
                refined: false,
                parent: if i == 0 { link as i32 } else { records.parents[i] + first as i32 },
                first_child: (records.first_child[i] as usize + first) as u32,
                child_count: records.child_count[i] as u32,
                depth: records.depths[i] + above_depth + 1,
                kind: records.kinds[i],
                add: records.adds[i],
                // A node with no content has nothing to load
                state: if records.kinds[i] == NONE { READY } else { NEW },
                has_tile: false,
                drawn: -1,
                block: 0,
                epoch,
                url: None,
            };
            if let Some(t) = records.transforms[i] {
                self.transforms.insert(first + i, t);
            }
        }
        for (i, url) in records.urls.into_iter().enumerate() {
            self.nodes[first + i].url = url;
        }
        self.new_block(first, count, link as i32);
        self.live += count;
        self.nodes[link].first_child = first as u32;
        self.nodes[link].child_count = 1;
        self.version += 1;
    }

    /// A tileset's rows freed, with the tilesets linked from them and all their tiles: its link is as before its
    /// tileset came, and asks for it again when a view needs it
    fn free_block(&mut self, id: u32) {
        let children: Vec<u32> = self.blocks.get(&id).map(|b| b.children.iter().copied().collect()).unwrap_or_default();
        for child in children {
            self.free_block(child);
        }
        let Some(block) = self.blocks.remove(&id) else { return };
        let (first, stop) = (block.first, block.first + block.count);
        if block.link >= 0 {
            let link = block.link as usize;
            self.nodes[link].child_count = 0;
            self.nodes[link].state = NEW;
            let above = self.nodes[link].block;
            if let Some(b) = self.blocks.get_mut(&above) {
                b.children.remove(&id);
            }
        }
        for index in first..stop {
            if self.nodes[index].has_tile {
                self.drop_tile(index);
            }
            // What's still being loaded for them is thrown away when it comes
            let node = &mut self.nodes[index];
            node.epoch += 1;
            node.child_count = 0;
            node.url = None;
            node.state = NEW;
        }
        self.transforms.retain(|i, _| *i < first || *i >= stop);
        self.retries.retain(|i, _| *i < first || *i >= stop);
        self.block_ids.push(id);
        self.release(first, block.count);
        self.live -= block.count;
        self.pruned += block.count as u64;
        self.version += 1;
        // Its rows may be another tileset's soon: the loaded tiles near the drone are found again
        self.around = None;
    }

    /// Past NODES, the tilesets no selection has walked for the longest freed until the tree is a tenth under it, but
    /// not the ones walked in the last PRUNE_KEEP selections: the views' latest selections, drawn until their next, are
    /// of those (a view whose isn't, not drawn for as long, is forgotten)
    fn prune(&mut self) {
        if self.live <= NODES {
            return;
        }
        let recent = self.selections - PRUNE_KEEP;
        let mut ids: Vec<(i64, u32)> =
            self.blocks.iter().filter(|(_, b)| b.link >= 0).map(|(id, b)| (b.seen, *id)).collect();
        ids.sort();
        for (seen, id) in ids {
            if self.live as f64 <= 0.9 * NODES as f64 || seen >= recent {
                break;
            }
            // A tileset is walked no later than the ones linked from it, so those went with it already, or go now
            if self.blocks.contains_key(&id) {
                self.free_block(id);
            }
        }
        self.views.retain(|_, kept| kept.latest.as_ref().is_some_and(|s| s.number >= recent));
    }

    /// How many levels coarser than the target the view would be at a node with it drawn there (whole numbers: 0 a
    /// tile within the target, 1 one with up to twice its error...)
    fn coarseness(&self, node: usize, near: f64, k: f64, target: f64) -> f64 {
        let over = self.nodes[node].error * k / (near * target);
        over.max(1e-6).log2().ceil().clamp(-1.0, 60.0)
    }

    /// How near the middle of the view a node is: the cosine of its center's angle off the view's direction
    fn toward(&self, node: usize, camera: V3, forward: V3) -> f64 {
        let c = sub(self.nodes[node].center, camera);
        dot(c, forward) / length(c).max(1e-9)
    }

    /// What to say in the view of a tileset that doesn't load as it should, or None: `shows`, whether the view shows any
    /// tiles (a passing failure isn't worth a word then)
    pub fn trouble(&self, shows: bool) -> Option<String> {
        let unread = self.unread.as_ref().map(|what| format!("some tiles can't be shown: {what} aren't supported"));
        unread.or_else(|| self.error_message.clone().filter(|_| !shows))
    }

    // ----- loading -----

    /// The loader's results, as many as `more` allows (asked before each: the frame's budget): tilesets added to the
    /// tree, models made into Tiles and handed to `made` (the host's: its GPU's mesh and texture), each with its node.
    /// How many results were taken (none: nothing's in).
    pub fn take_results(&mut self, more: &mut dyn FnMut() -> bool, made: &mut dyn FnMut(usize, &Content)) -> usize {
        let mut taken = 0;
        while more() {
            let Some(((generation, index, epoch, session), result)) = self.loader.result() else { break };
            taken += 1;
            if generation != self.generation {
                continue; // asked for before a reset
            }
            self.in_flight = self.in_flight.saturating_sub(1);
            if index >= self.nodes.len() || epoch != self.nodes[index].epoch {
                continue; // its tileset was freed meanwhile
            }
            let now = self.now();
            match result {
                Err(_) if session != self.session.count => {
                    // Asked for in the session before: again, in this one
                    self.nodes[index].state = NEW;
                    self.version += 1;
                }
                Err(Failed { message, status, refusal, .. }) => {
                    let failures = self.retries.get(&index).map_or(0, |r| r.0) + 1;
                    let mut retry_at = now + RETRY_MAX.min(RETRY * 2f64.powi(failures as i32 - 1));
                    self.error_message = Some(message);
                    if self.google && index == 0 {
                        self.refused = refusal;
                        if refusal == Some("offline") {
                            self.error_message = Some("no connection to Google's tiles".into());
                        }
                    }
                    if index == 0 && matches!(status, Some(400 | 401 | 403 | 404)) {
                        // The root itself refused (no key, no API enabled): ask much less often, it's the billed request
                        retry_at = now + RETRY_MAX;
                    }
                    if index == 0 && status == Some(200) {
                        // It came whole and can't be read (another format than Google's today): asked for again as often
                        // as a session is renewed at the most, not every two minutes, each billed
                        retry_at = now + SESSION_MIN;
                    }
                    // (a refusal for asking too much, 429, is not the session's: counted as one, a quota run out
                    // threw every tile away and asked for the root again, the billed request. The code review of 19
                    // December 2026)
                    if status.is_some_and(|s| (400..500).contains(&s) && s != 429) && index != 0 {
                        self.session.refused += 1;
                    }
                    if index == 0 {
                        // (a root that came whole and can't be read is kept for the run, session.rs: not
                        // that one again)
                        self.loader.forget_session(&self.root_url);
                    }
                    self.retries.insert(index, (failures, retry_at));
                    self.retry_next = self.retry_next.min(retry_at);
                    if index == 0 && std::mem::take(&mut self.session.renewing) {
                        continue; // (the tree stands: renew() asks for the next session's root again)
                    }
                    self.nodes[index].state = FAILED;
                }
                Ok(loaded) => {
                    if index != 0 && session == self.session.count {
                        (self.session.refused, self.session.taken_over) = (0, false);
                    }
                    // Tiles load again: an earlier failure (Google sometimes refuses one, then serves it) is over
                    self.error_message = None;
                    self.refused = None;
                    self.retries.remove(&index);
                    match loaded {
                        Loaded::Tileset(records, _) if self.session.renewing && index == 0 => self.take_over(&records),
                        Loaded::Tileset(records, root) => {
                            if self.nodes[index].kind != JSON || records.is_empty() {
                                self.nodes[index].state = FAILED;
                                self.retries.insert(index, (1, now + RETRY_MAX));
                                self.retry_next = self.retry_next.min(now + RETRY_MAX);
                                continue;
                            }
                            if index == 0 {
                                self.session.id = session_in(&records);
                                self.session.came = self.loader.session(&self.root_url).map(|s| s.came);
                            }
                            self.add_records(index, records);
                            self.nodes[index].state = READY;
                            if let Some(content) = root {
                                let first = self.nodes[index].first_child as usize;
                                self.take_tile(first, content, made);
                            }
                        }
                        Loaded::Tile(content) => {
                            if self.nodes[index].drawn < self.selections - STALE && !self.is_wanted(index) {
                                // No selection has wanted it since it was asked for (the view has moved on): not made
                                self.nodes[index].state = NEW;
                                self.stale += 1;
                                continue;
                            }
                            self.take_tile(index, content, made);
                        }
                        Loaded::Unread(format) => {
                            self.unread = Some(format);
                            self.nodes[index].state = FAILED;
                            self.retries.insert(index, (1, now + RETRY_MAX));
                            self.retry_next = self.retry_next.min(now + RETRY_MAX);
                            continue;
                        }
                    }
                    self.version += 1;
                }
            }
        }
        self.renew();
        taken
    }

    /// Once the session has run out (its tiles refused: SESSION_FAILURES), the next one's root asked for: the billed request.
    /// The tree and its tiles stay meanwhile (take_over()): thrown away for the new ones, the planet was gone for a moment
    /// after three hours' flight, and as its coarsest tiles came back first, their ground hundreds of meters off, a drone
    /// low over a town was lifted by as much (the code review of 25 December 2026)
    fn renew(&mut self) {
        // (with nothing loaded, one refusal tells: come back to after hours on other maps, there's the kept root's one link
        // to ask for, and the wait between its tries grew to two minutes: 24 took over half an hour, the Earth blank)
        let enough = if self.tiles.is_empty() { 1 } else { SESSION_FAILURES };
        let waits = self.retries.get(&0).is_some_and(|root| self.now() < root.1);
        let sessions = self.google || self.session.id.is_some();
        if !sessions || self.session.refused < enough || self.session.renewing || waits {
            return;
        }
        if self.session.taken_over {
            // The tree's links aren't served in this session either (the planet's another edition by now): its own tree
            return self.start_over();
        }
        // (one that another tileset has renewed since is taken over as it's kept, without a request)
        if let Some(kept) = self.loader.session(&self.root_url).filter(|kept| Some(kept.came) == self.session.came) {
            if kept.age <= SESSION_MIN {
                return;
            }
            self.loader.forget_session(&self.root_url);
        }
        if self.tiles.is_empty() {
            return self.start_over();
        }
        self.session.renewing = true;
        self.in_flight += 1;
        let key = (self.generation, 0, self.nodes[0].epoch, self.session.count);
        self.loader.submit(key, self.root_url.clone(), JSON, None, false, self.nodes[0].error, true);
    }

    /// The next session's root is in: from now on the tree's links are asked for in it (request()), those the last one
    /// refused at once
    fn take_over(&mut self, root: &Records) {
        let Some(id) = session_in(root) else { return self.start_over() };
        let came = self.loader.session(&self.root_url).map(|s| s.came);
        let count = self.session.count + 1;
        self.session = InSession { id: Some(id), count, came, taken_over: true, ..InSession::default() };
        for (index, _) in self.retries.drain() {
            let node = &mut self.nodes[index];
            if node.state == FAILED {
                node.state = NEW;
            }
        }
        self.retry_next = f64::INFINITY;
    }

    fn start_over(&mut self) {
        self.drop_all();
        self.reset();
    }

    /// Whether some view's latest selection still waits for a node. A view that stands still makes no more selections,
    /// while another that moves counts them on: the still one's tiles, half a second on their way, were thrown away as
    /// they came and never asked for again. The code review of 23 December 2026.
    fn is_wanted(&self, index: usize) -> bool {
        self.views.values().any(|kept| kept.latest.as_ref().is_some_and(|s| s.wanted.contains(&index)))
    }

    /// A node's content, loaded, made its Tile
    fn take_tile(&mut self, index: usize, content: Content, made: &mut dyn FnMut(usize, &Content)) {
        if self.nodes[index].has_tile {
            self.drop_tile(index);
        }
        made(index, &content);
        let mesh = TileMesh::new(&content);
        let bytes = content.bytes();
        self.tiles.insert(index, Tile { mesh, radius: content.radius, copyright: content.copyright, bytes });
        // Needed as of now: with what it was last needed at, a tile that came in between a selection's walk and its
        // trim() was dropped as it came
        let node = &mut self.nodes[index];
        node.drawn = self.selections;
        node.has_tile = true;
        node.state = READY;
        self.bytes += bytes;
        self.loaded += 1;
    }

    /// The most requests queued or in flight now
    fn most_in_flight(&self) -> usize {
        self.limits.in_flight.min(self.loader.at_once() + NEXT)
    }

    /// Jobs for the wanted nodes (best first) not loaded or asked for, up to the limit at once, from the start-th of
    /// them on: returns how far down the list it got, to go on from when there's room again
    fn request(&mut self, wanted: &[usize], start: usize) -> usize {
        if self.refused == Some("none") {
            return wanted.len();
        }
        let most = self.most_in_flight();
        let now = self.now();
        // No more a second than the server allows (RATE): what the time since the last ones has made room for
        self.allowance = RATE_BURST.min(self.allowance + (now - self.allowed_at) * RATE);
        self.allowed_at = now;
        for at in start..wanted.len() {
            if self.in_flight >= most || self.allowance < 1.0 {
                return at;
            }
            let index = wanted[at];
            let node = &self.nodes[index];
            let retry = node.state == FAILED && now >= self.retries.get(&index).map_or(0.0, |r| r.1);
            if node.state == NEW || retry {
                let Some(url) = node.url.as_deref() else { continue };
                let url = self.session.id.as_ref().map_or_else(|| url.to_string(), |id| in_session(url, id));
                let (kind, add, error, epoch) = (node.kind, node.add, node.error, node.epoch);
                self.nodes[index].state = QUEUED;
                self.in_flight += 1;
                // A tileset is two requests: its own and its root's tile's
                self.allowance -= if kind == JSON { 2.0 } else { 1.0 };
                // (row 0 is the root's link, reset()'s: its tileset is the one a session starts with)
                let (root, transform) = (index == 0, self.transforms.get(&index).copied());
                let key = (self.generation, index, epoch, self.session.count);
                self.loader.submit(key, url, kind, transform, add, error, root);
            }
        }
        wanted.len()
    }

    fn drop_tile(&mut self, index: usize) {
        if let Some(tile) = self.tiles.remove(&index) {
            self.bytes -= tile.bytes;
            self.drops += 1;
            self.dropped.push(index);
            let node = &mut self.nodes[index];
            node.has_tile = false;
            node.state = NEW;
            self.version += 1;
            if self.ground_tile == Some(index) {
                self.ground_tile = None;
            }
        }
    }

    fn drop_all(&mut self) {
        let all: Vec<usize> = self.tiles.keys().copied().collect();
        for index in all {
            self.drop_tile(index);
        }
    }

    /// The tiles dropped since last asked: the host frees what it made of them (before it makes any tile anew: a
    /// row's next tile may have the same number)
    pub fn dropped(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.dropped)
    }

    /// Past the memory kept, the tiles not needed in the last KEEP_SELECTIONS selections dropped until it's back
    /// under it: the ones a view from here would miss least first, whichever way it looked (the least error their
    /// parent would show in their place)
    fn trim(&mut self) {
        if self.bytes <= self.limits.memory {
            return;
        }
        let mut old: Vec<(f64, usize)> = self
            .tiles
            .keys()
            .filter(|i| self.nodes[**i].drawn < self.selections - KEEP_SELECTIONS)
            .map(|i| {
                let missed = match self.eye {
                    Some(eye) => {
                        let above = &self.nodes[self.nodes[*i].parent.max(0) as usize];
                        above.error / (length(sub(above.center, eye)) - above.radius).max(1e-3)
                    }
                    None => 0.0,
                };
                (missed, *i)
            })
            .collect();
        old.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, index) in old {
            if self.bytes <= self.limits.memory {
                break;
            }
            self.drop_tile(index);
        }
    }

    // ----- what a view draws -----

    /// The tiles a view draws, and what it needs loaded (best first, in the selection). The ground is what's drawn
    /// and, in view or not, as finely as if in view, the drone's ground as it moves until the next selection: within
    /// AROUND times `around` (its distance to it, meters) of the camera, and straight down from anywhere within
    /// AROUND - 1 times around of it. motion: the camera's velocity (meters a second) and how fast the view turns
    /// (radians a second), if it counts. nearest: how far the nearest ground is from the camera, as far as it's known.
    ///
    /// The tree is walked a depth at a time: down, which nodes are in view and which of them refine into their
    /// children; up, how many holes each one's part of the view has (tiles not in yet); then what's drawn, what stands
    /// in for holes, and what's wanted.
    fn select(&mut self, view: &View, around: f64, nearest: f64, motion: Option<(V3, f64)>) -> Selection {
        struct Visit {
            index: usize,
            viewed: bool,
            under: bool,
            near: f64,
            kind: u8,
            count: u32,
            refine: bool,
            replaced: bool,
        }
        let (camera, forward, k, target) = (view.camera, view.forward, view.k, view.target);
        let (velocity, turning) = motion.unwrap_or(([0.0; 3], 0.0));
        let speed2 = dot(velocity, velocity);
        let moving = motion.is_some() && (speed2 > 0.0 || turning > 0.0);
        self.eye = Some(camera);
        let now = self.selections;
        let d_camera = length(camera);
        let down = times(self.globe.up_and_height(camera).0, -1.0);
        let horizon = self.globe.inside().and_then(|inside| Horizon::from(inside, camera));
        let (ball, margin) = (AROUND * around, (AROUND - 1.0) * around);
        // On a shape, what its inside hides instead of a horizon, from wherever the camera gets to before the next
        // selection (and each eye)
        let shadows = match self.globe {
            Globe::Shape(shape) if !self.hidden_too => shape.shadows(camera, SELECT_MOVE * nearest),
            _ => None,
        };
        let mut hidden: Vec<bool> = vec![false];
        let mut visits: Vec<Visit> = Vec::new();
        let mut bounds: Vec<usize> = vec![0];
        let mut prefetched: Vec<(usize, f64)> = Vec::new();
        let mut current: Vec<usize> = vec![0];
        let mut level = 0;
        while !current.is_empty() {
            let mut next: Vec<usize> = Vec::new();
            let mut next_hidden: Vec<bool> = Vec::new();
            for (at, &index) in current.iter().enumerate() {
                let node = &self.nodes[index];
                let c = sub(node.center, camera);
                let (r, distance) = (node.radius, length(c));
                // The nearest it can be: outside both its bounding sphere and its box. The sphere alone (a flat tile's
                // is as wide as the tile) put the camera inside the sphere of every tile under it within its width, and
                // so refined them a level or two finer than their screen-space error asked for, near the camera most.
                let near = (distance - r).max(outside_box(camera, node.center, &node.axes, node.halves)).max(1e-3);
                // Within each side of the view by the sphere's radius, or the box's reach across the side if less
                let mut seen = view.planes.iter().all(|p| {
                    let n = [p[0], p[1], p[2]];
                    let reach: f64 = (0..3).map(|a| dot(node.axes[a], n).abs() * node.halves[a]).sum();
                    dot(c, n) + p[3] >= -r.min(reach)
                });
                if let (true, Some(horizon)) = (seen, &horizon) {
                    seen = !horizon.hides(node.center, r, &node.axes, node.halves);
                }
                // (under one that is, so is everything)
                let mut behind = hidden[at];
                if let (true, Some(shadows)) = (seen && !behind && level > 0, &shadows) {
                    behind = shadows.hide(c, &node.axes, &node.halves);
                }
                seen &= !behind;
                let mut viewed = seen;
                // The ground straight below the camera and around it, in view or not: the drone measures to it. Only
                // down to the planet's center: beyond it is the far side, whose ground isn't below.
                let along = dot(c, down);
                let across = length(sub(c, times(down, along)));
                let under = (across <= r + margin && along >= -r && along <= d_camera + r) || near <= ball;
                seen |= under;
                // Refined last time, a tile stays refined until its error is HYSTERESIS times under the target: at
                // the target, every move across it swapped it with its children and back, and the ground under the
                // drone with them
                let error = node.error * k / near;
                let mut coarse = error <= if node.refined { target / HYSTERESIS } else { target };
                if moving && level > 0 && seen && !coarse && !under && node.child_count > 0 {
                    // A tile whose place on screen the view's motion smears (the camera's speed across the way to it,
                    // over its distance, and the view's turning) is refined only into children that are all in
                    // already: their detail is drawn while it's there, but not loaded for a blur. Not the drone's own
                    // ground (under), which is what it is at any speed.
                    let ahead = dot(c, velocity) / distance.max(1e-9);
                    let smear = ((speed2 - ahead * ahead).max(0.0).sqrt() / near + turning) * (k * FRAME);
                    if error <= target * (smear / MOTION_SHARP).clamp(1.0, MOTION_MOST) {
                        let first = node.first_child as usize;
                        let all_there = (first..first + node.child_count as usize).all(|child| {
                            let n = &self.nodes[child];
                            // In: a tile's content, or nothing to load, or a tileset's root's
                            n.has_tile
                                || n.kind == NONE
                                || (n.kind == JSON && n.child_count > 0 && self.nodes[n.first_child as usize].has_tile)
                        });
                        if !all_there {
                            coarse = true;
                        }
                    }
                }
                if level == 0 {
                    (seen, viewed) = (true, true);
                }
                let node = &mut self.nodes[index];
                node.refined = seen && !coarse;
                if let Some(block) = self.blocks.get_mut(&node.block) {
                    block.seen = now;
                }
                if !seen {
                    // Out of view, under a tile that's replaced by its children: loaded too (prefetch, below)
                    if level > 0 && self.marks[node.parent as usize] == REPLACED {
                        prefetched.push((index, near));
                    }
                    continue;
                }
                let (kind, count) = (node.kind, node.child_count);
                // A tile refines into its children if it's too coarse, or has nothing of its own to draw; a tileset's
                // link is its tileset's root, once that's in
                let link = kind == JSON;
                let refine = !link && count > 0 && !(coarse && kind == GLB);
                let replaced = refine && !(kind == GLB && node.add);
                self.marks[index] = if replaced { REPLACED } else { 0 };
                if count > 0 && (link || refine) {
                    let first = node.first_child as usize;
                    next.extend(first..first + count as usize);
                    next_hidden.resize(next.len(), behind);
                }
                visits.push(Visit { index, viewed, under, near, kind, count, refine, replaced });
            }
            bounds.push(visits.len());
            (current, hidden) = (next, next_hidden);
            level += 1;
        }
        let n = visits.len();
        // Needed, drawn or not (children waiting for a sibling to replace their parent): kept by trim()
        let loaded: Vec<bool> = visits.iter().map(|v| self.nodes[v.index].has_tile).collect();
        for (v, there) in visits.iter().zip(&loaded) {
            if *there {
                self.nodes[v.index].drawn = now;
            }
        }
        let content = |v: &Visit| v.kind == GLB;
        let added: Vec<bool> = visits.iter().map(|v| v.refine && content(v) && !v.replaced).collect();
        // A node's own hole: a tile drawn as it is, or drawn with its children (ADD), that isn't loaded; a link whose
        // tileset isn't in
        let missing: Vec<bool> = (0..n)
            .map(|i| {
                (content(&visits[i]) && !visits[i].replaced && !loaded[i])
                    || (visits[i].kind == JSON && visits[i].count == 0)
            })
            .collect();
        // Loaded, a tile replaced by its children stands in for their holes; else it passes them up, or if they're
        // many, its whole part of the view as one
        let stands: Vec<bool> = (0..n).map(|i| visits[i].replaced && content(&visits[i]) && loaded[i]).collect();
        let passes: Vec<bool> = (0..n).map(|i| visits[i].replaced && !stands[i]).collect();
        let mut below = vec![0i32; n];
        let mut own = vec![0i32; n];
        let mut many = vec![false; n];
        let mut shown_holes = 0;
        // Up: each node's holes, its children's added up (and how many of them are in view, for complete)
        for level in (0..bounds.len() - 1).rev() {
            for i in bounds[level]..bounds[level + 1] {
                let index = visits[i].index;
                let under_it = self.hole_sums[index];
                below[i] = under_it;
                let too_many = passes[i] && under_it > MAX_HOLES as i32;
                many[i] = too_many;
                let holes = if stands[i] {
                    0
                } else if too_many {
                    1
                } else {
                    under_it + missing[i] as i32
                };
                own[i] = holes;
                if holes > 0 {
                    let shown = if stands[i] {
                        0
                    } else if too_many {
                        visits[i].viewed as i32
                    } else {
                        self.shown_sums[index] + (missing[i] && visits[i].viewed) as i32
                    };
                    if level > 0 {
                        let parent = self.nodes[index].parent as usize;
                        self.hole_sums[parent] += holes;
                        self.shown_sums[parent] += shown;
                    } else {
                        shown_holes = shown;
                    }
                }
            }
        }
        // Too many holes to clip a stand-in to (MAX_HOLES): the tile itself instead of what's drawn under it
        let cover: Vec<bool> = (0..n).map(|i| stands[i] && below[i] > MAX_HOLES as i32).collect();
        let mut stand_in: Vec<bool> = (0..n).map(|i| stands[i] && below[i] > 0 && !cover[i]).collect();
        let mut drawn: Vec<bool> =
            (0..n).map(|i| (content(&visits[i]) && !visits[i].replaced && loaded[i]) || cover[i]).collect();
        if cover.iter().any(|c| *c) {
            // Down: what's under a cover isn't drawn
            for v in &visits {
                self.marks[v.index] = 0;
            }
            for level in 0..bounds.len() - 1 {
                for i in bounds[level]..bounds[level + 1] {
                    let index = visits[i].index;
                    let hidden = level > 0 && self.marks[self.nodes[index].parent as usize] == COVERED;
                    self.marks[index] = if cover[i] || hidden { COVERED } else { 0 };
                    if hidden {
                        drawn[i] = false;
                        stand_in[i] = false;
                    }
                }
            }
        }
        // Each stand-in's holes: the nodes whose parts of the view nothing's drawn in, as they're passed up to it
        let mut fallbacks: Vec<(usize, Vec<usize>, bool)> = Vec::new();
        if stand_in.iter().any(|s| *s) {
            let place: HashMap<usize, usize> = (0..n).filter(|i| own[*i] > 0).map(|i| (visits[i].index, i)).collect();
            // What a node passes up: itself, if it's a hole or has too many; else its children's, and itself with
            // them if it's drawn with them (ADD) and not in
            fn holes_of(
                index: usize,
                nodes: &[Node],
                place: &HashMap<usize, usize>,
                many: &[bool],
                missing: &[bool],
                added: &[bool],
                out: &mut Vec<usize>,
            ) {
                let i = place[&index];
                if many[i] || (missing[i] && !added[i]) {
                    out.push(index);
                    return;
                }
                holes_under(index, nodes, place, many, missing, added, out);
                if missing[i] {
                    out.push(index);
                }
            }
            fn holes_under(
                index: usize,
                nodes: &[Node],
                place: &HashMap<usize, usize>,
                many: &[bool],
                missing: &[bool],
                added: &[bool],
                out: &mut Vec<usize>,
            ) {
                let first = nodes[index].first_child as usize;
                for child in first..first + nodes[index].child_count as usize {
                    if place.contains_key(&child) {
                        holes_of(child, nodes, place, many, missing, added, out);
                    }
                }
            }
            for i in 0..n {
                if !stand_in[i] {
                    continue;
                }
                let index = visits[i].index;
                let mut holes = Vec::new();
                holes_under(index, &self.nodes, &place, &many, &missing, &added, &mut holes);
                let node = &self.nodes[index];
                let first = node.first_child as usize;
                if holes.len() == node.child_count as usize
                    && holes.iter().all(|h| (first..first + holes.len()).contains(h))
                {
                    // Every one of its children is a hole: drawn whole, as any tile (their footprints are all of it).
                    // While a city streams in, most stand-ins are these, waiting for a next level none of which is in
                    // yet, and clipped they cost a shader that tests every pixel against every hole.
                    drawn[i] = true;
                } else {
                    fallbacks.push((index, holes, visits[i].viewed));
                }
            }
        }
        // What's wanted, by how much it's needed: the ground under the drone first (a finer tile's comes in higher or
        // lower than the coarser one's, by up to its geometric error, and the sooner the drone flies over it, the less
        // often it's caught under it), then the view's, the coarsest on screen first, and of those as coarse as each
        // other, the ones nearest the middle of the view, where the flight is headed. Coarsest on screen, not coarsest
        // in the tree: a city seen from among its towers needs about as many tiles of each of ten depths, the deep
        // ones the near ground, and by depth the far rings came before the street ahead.
        // A tile's children as near the middle as each other (as their parent is), so they're asked for together and
        // come together: a tile with some of its children in is drawn clipped to the rest
        let mut wanted: Vec<(u8, f64, f64, usize)> = Vec::new();
        for i in 0..n {
            let index = visits[i].index;
            if (missing[i] && self.nodes[index].state != READY) || (passes[i] && content(&visits[i]) && below[i] > 0) {
                let parent = self.nodes[index].parent.max(0) as usize;
                wanted.push((
                    if visits[i].under { 0 } else { 1 },
                    -self.coarseness(index, visits[i].near, k, target),
                    -self.toward(parent, camera, forward),
                    index,
                ));
            }
        }
        // Children out of view of a tile that's replaced by its children, loaded too (other 3D Tiles clients'
        // loadSiblings): once the view turns to them, they're there. Through tilesets' links and tiles without
        // content, three levels on, to the tiles that can stand in. They come as if PREFETCH_LEVELS finer than they
        // are: the coarse ones (a few, whose stand-in covers the most) soon, the fine ones once the view's own are in.
        for depth in 0..4 {
            let mut through: Vec<(usize, f64)> = Vec::new();
            for &(index, edge) in &prefetched {
                let node = &self.nodes[index];
                let (tile, there, ready) = (node.kind == GLB, node.has_tile, node.state == READY);
                if tile && there {
                    self.nodes[index].drawn = now;
                }
                let node = &self.nodes[index];
                if (tile && !there) || (node.kind == JSON && !ready) {
                    let parent = node.parent.max(0) as usize;
                    wanted.push((
                        1,
                        PREFETCH_LEVELS - self.coarseness(index, edge, k, target),
                        -self.toward(parent, camera, forward),
                        index,
                    ));
                }
                if !tile && ready {
                    let first = node.first_child as usize;
                    // As near as the node they're under
                    through.extend((first..first + node.child_count as usize).map(|child| (child, edge)));
                }
            }
            if depth == 3 || through.is_empty() {
                break;
            }
            for (index, _) in &through {
                let block = self.nodes[*index].block;
                if let Some(block) = self.blocks.get_mut(&block) {
                    block.seen = now;
                }
            }
            prefetched = through;
        }
        // (in a total order: a number that isn't one, from a broken tileset, mustn't make the sort panic)
        wanted.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2)).then(a.3.cmp(&b.3)));
        let wanted: Vec<usize> = wanted.into_iter().map(|w| w.3).collect();
        // Wanted is needed (trim()): a tile that came in between a selection's walk and its trim() was only as needed
        // as when it was last loaded, and past the memory kept it was dropped as it came and asked for again
        for index in &wanted {
            self.nodes[*index].drawn = now;
        }
        for v in &visits {
            self.hole_sums[v.index] = 0;
            self.shown_sums[v.index] = 0;
            self.marks[v.index] = 0;
        }
        // Drawn: what's in view. The ground out of view only measured; its holes don't keep the view from complete.
        Selection {
            draw: (0..n).filter(|i| drawn[*i] && visits[*i].viewed).map(|i| visits[i].index).collect(),
            fallbacks: fallbacks.iter().filter(|f| f.2).map(|f| (f.0, f.1.clone())).collect(),
            ground: (0..n).filter(|i| drawn[*i]).map(|i| visits[i].index).collect(),
            ground_fallbacks: fallbacks.into_iter().map(|f| (f.0, f.1)).collect(),
            complete: shown_holes == 0,
            number: now,
            wanted,
            ..Selection::default()
        }
    }

    /// A view's motion as of this frame (from its last: `kept`): the camera's velocity (meters a second) and how fast
    /// the view turns (radians a second), smoothed over MOTION_SMOOTH seconds (a frame's own are its hitches too)
    fn view_motion(kept: &mut Option<Moved>, now: f64, camera: V3, forward: V3) -> (V3, f64) {
        let (mut velocity, mut turning) = ([0.0; 3], 0.0);
        if let Some((then, place, facing, v, t)) = *kept
            && now - then < 0.5
        {
            let dt = now - then;
            if dt < 1e-4 {
                return (v, t);
            }
            let share = 1.0 - (-dt / MOTION_SMOOTH).exp();
            velocity = add(v, times(sub(times(sub(camera, place), 1.0 / dt), v), share));
            turning = t + share * (length(sub(forward, facing)) / dt - t);
        }
        *kept = Some((now, camera, forward, velocity, turning));
        (velocity, turning)
    }

    /// The views' motion forgotten: their next selections made as if they were still. A host's view jumped (a follower
    /// given a state from a standing start, or after states were lost): measured across the jump, the motion was a
    /// flight of the jump's length in a frame, and the selections till it died down loaded none of the detail it
    /// smeared.
    pub fn forget_motion(&mut self) {
        for kept in self.views.values_mut() {
            kept.motion = None;
        }
    }

    /// A view's latest selection, every frame. A new one is made once the camera has moved SELECT_MOVE of its distance
    /// to the ground or turned SELECT_TURN since the last, or tiles came or went (then at most every SELECT_INTERVAL).
    /// Each new selection's loads are requested here, and what's not needed any more trimmed. around: select()'s, the
    /// drone's distance to the ground (meters; 0 for another view, or where it isn't known: under the ground, or with
    /// none loaded below. The distance to the ground is then the one to the nearest tile selected last). moving:
    /// whether the view's motion counts (off, it's selected for as if it were still). True if the selection is a new
    /// one.
    pub fn selection(&mut self, view: &View, around: f64, moving: bool) -> bool {
        if view.drone && self.drone_view != view.name {
            self.drone_view.clone_from(&view.name);
        }
        let mut kept = self.views.remove(&view.name).unwrap_or_default();
        let key = (((view.k.max(1e-30)).log2() * 16.0).round() as i64, view.target.to_bits(), view.planes.len());
        let now = self.now();
        let (velocity, turning) =
            if moving { Self::view_motion(&mut kept.motion, now, view.camera, view.forward) } else { ([0.0; 3], 0.0) };
        let nearest = if around > 0.0 { around } else { self.nearest_selected(kept.latest.as_ref(), view.camera) };
        // How the nearest ground moves on screen, pixels a frame, within what it changes of the selection
        let smear = ((length(velocity) / nearest.max(1e-9) + turning) * view.k * FRAME)
            .clamp(MOTION_SHARP, MOTION_SHARP * MOTION_MOST);
        let again = match &kept.latest {
            None => true,
            Some(last) => {
                last.key != key
                    || (last.version != self.version && now - last.made >= SELECT_INTERVAL)
                    // A failed load's turn to be asked for again: a selection's loads are walked once, so with the
                    // view still (a hover, the map's start) nothing asked again, and a tile refused once, or the
                    // root itself, stayed missing till the drone moved. The code review of 19 December 2026.
                    || now >= self.retry_next
                    || (now - last.made >= SELECT_MIN_INTERVAL
                        && (length(sub(view.camera, last.camera)) >= SELECT_MOVE * nearest
                            || length(sub(view.forward, last.forward)) >= SELECT_TURN
                            // Slowed down (or sped up) since: the detail its motion left out is wanted now. And once
                            // nothing's smeared any more, however little was: the view may stay still from here on,
                            // and with every load in by then, no other selection came (tiles up to 1.3 times the
                            // target's error stayed)
                            || !(0.75..=1.0 / 0.75).contains(&(smear / last.smear))
                            || (smear <= MOTION_SHARP && last.smear > MOTION_SHARP)))
            }
        };
        if again {
            let version = self.version;
            self.selections += 1;
            // (the next of the failed loads still to come due, if any)
            self.retry_next = self.retries.values().map(|r| r.1).filter(|at| *at > now).fold(f64::INFINITY, f64::min);
            let mut selection = self.select(view, around, nearest, moving.then_some((velocity, turning)));
            (selection.camera, selection.forward, selection.key) = (view.camera, view.forward, key);
            (selection.made, selection.version, selection.smear) = (self.now(), version, smear);
            kept.latest = Some(selection);
        }
        // Every frame, as results come in and make room: asked for only once a selection, a fifth of the loader's
        // connections waited for the next one
        let mut applied = true;
        if let Some(latest) = &mut kept.latest {
            if latest.asked < latest.wanted.len() && self.in_flight < self.most_in_flight() {
                latest.asked = self.request(&latest.wanted, latest.asked);
            }
            applied = std::mem::replace(&mut latest.applied, true);
        }
        self.views.insert(view.name.clone(), kept);
        if !applied {
            self.trim();
            self.prune();
        }
        again
    }

    /// Tiles a shape's inside hides chosen all the same, or left out again: a test's, to time what that saves
    pub fn choose_hidden(&mut self, on: bool) {
        self.hidden_too = on;
        self.version += 1;
    }

    /// The drone's view's latest selection (selection()): the one the ground is measured in
    pub fn latest(&self) -> Option<&Selection> {
        self.shown(&self.drone_view)
    }

    /// A view's latest selection, by its name
    pub fn shown(&self, name: &str) -> Option<&Selection> {
        self.views.get(name)?.latest.as_ref()
    }

    /// A node's tile, if it's loaded
    pub fn tile(&self, index: usize) -> Option<&Tile> {
        self.tiles.get(&index)
    }

    /// A hole's footprint from tile's center, as a host's shader clips a stand-in to it
    pub fn hole_footprint(&self, tile_center: V3, hole: usize) -> Footprint {
        let node = &self.nodes[hole];
        let up = self.hole_up(node);
        let mut order = [0usize, 1, 2];
        order.sort_by(|a, b| dot(node.axes[*a], up).abs().total_cmp(&dot(node.axes[*b], up).abs()));
        let f = |v: V3| [v[0] as f32, v[1] as f32, v[2] as f32];
        Footprint {
            center: f(sub(node.center, tile_center)),
            axes: [f(node.axes[order[0]]), f(node.axes[order[1]])],
            halves: [node.halves[order[0]] as f32, node.halves[order[1]] as f32],
        }
    }

    // ----- the ground -----

    /// Whether a tile's surface so far along the line from point is ground looked down on. On a globe it always is; a
    /// shape's far side can be close behind its near one (an ear's), met from inside, and while the near one's tile
    /// wasn't in yet, it was taken for the ground: the drone's size jumped seven times over with each tile.
    fn faces(&self, point: V3, direction: V3) -> impl Fn(f64) -> bool + use<> {
        let globe = self.globe;
        move |t| match globe {
            Globe::Shape(_) => dot(globe.up_and_height(add(point, times(direction, t))).0, direction) < 0.0,
            _ => true,
        }
    }

    /// Of these tiles, the nearest surface ahead along the line from point, else the nearest behind, and the tile it's
    /// in: no further than reach ahead and back behind
    fn first_surface(
        &self,
        indexes: impl Iterator<Item = usize>,
        point: V3,
        direction: V3,
        (reach, back): (f64, f64),
    ) -> Option<(f64, usize)> {
        let (mut ahead, mut behind): (Option<(f64, usize)>, Option<(f64, usize)>) = (None, None);
        let faces = self.faces(point, direction);
        for index in indexes {
            let Some(tile) = self.tiles.get(&index) else { continue };
            let (a, b) = tile.mesh.ground(sub(point, tile.mesh.center), direction, reach, &faces);
            if let Some(t) = a.filter(|t| ahead.is_none_or(|(best, _)| *t < best)) {
                ahead = Some((t, index));
            }
            if let Some(t) = b.filter(|t| *t >= -back && behind.is_none_or(|(best, _)| *t > best)) {
                behind = Some((t, index));
            }
        }
        ahead.or(behind)
    }

    /// Along the line from point (meters) in direction (unit, down), the nearest of the selection's ground tiles'
    /// surfaces ahead (t > 0), else behind (t < 0, so point is under the ground): t, or None if the line meets none of
    /// them. Only so far ahead and behind (within: Globe::plumb(), as far as the planet's center): from under the
    /// ground, the line's next surface ahead was the far side of the planet.
    pub fn ground(&mut self, point: V3, direction: V3, within: (f64, f64)) -> Option<f64> {
        let selection = self.latest()?;
        // The tile the ground was found in last, alone first: drawn tiles don't overlap, so it's usually still the one
        // (its triangle last hit only: the whole tile searched alone would take its skirt, which reaches under its
        // neighbors, for the ground once the drone has crossed over to one)
        if let Some(last) = self.ground_tile.filter(|i| selection.ground.contains(i))
            && let Some(tile) = self.tiles.get(&last)
            && let Some(t) = tile.mesh.last_hit_again(
                sub(point, tile.mesh.center),
                direction,
                within.0,
                &self.faces(point, direction),
            )
            && t >= -within.1
        {
            return Some(t);
        }
        let met = selection.ground.iter().copied().filter(|i| {
            let node = &self.nodes[*i];
            self.tiles.contains_key(i) && line_meets_box(point, direction, node.center, &node.axes, node.halves)
        });
        let (t, found) = self.first_surface(met, point, direction, within)?;
        self.ground_tile = Some(found);
        Some(t)
    }

    /// Where a step from one point to another (meters) first meets the selection's ground tiles, as the distance along
    /// it from the first, if it does; None as well where it meets none of them (a hole among them: what's drawn there
    /// is a stand-in's). The step's own stretch tried against each tile's box and triangles (TileMesh::first_hit()),
    /// whatever its way: the ground straight down from its start, taken as level across it, missed a slope rising
    /// ahead, and a fast drone went into a mountainside (the Earth at 1000 newtons, 14 December 2026).
    pub fn step_meets_ground(&self, from: V3, to: V3) -> Option<f64> {
        let selection = self.latest()?;
        let step = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let reach = (step[0] * step[0] + step[1] * step[1] + step[2] * step[2]).sqrt();
        if !(reach > 0.0 && reach.is_finite()) {
            return None;
        }
        let direction = [step[0] / reach, step[1] / reach, step[2] / reach];
        let mut first: Option<f64> = None;
        for &i in &selection.ground {
            let node = &self.nodes[i];
            let Some(tile) = self.tiles.get(&i) else { continue };
            if !segment_meets_box(from, direction, reach, node.center, &node.axes, node.halves) {
                continue;
            }
            let origin = [from[0] - tile.mesh.center[0], from[1] - tile.mesh.center[1], from[2] - tile.mesh.center[2]];
            if let Some(hit) = tile.mesh.first_hit(origin, direction, reach)
                && first.is_none_or(|best| hit < best)
            {
                first = Some(hit);
            }
        }
        first
    }

    /// ground() where the drawn tiles have a hole: of the stand-ins drawn there, the one with a hole whose footprint
    /// the point is over (as its shader clips it to them). A selection's stand-ins are coarser tiles of every size,
    /// one over another, each drawn only in its own holes: the nearest surface of them all along the line was often
    /// one standing in for a hole somewhere else, a hundred meters over what's drawn here. On a shape it's the surface
    /// itself that's in the footprint or not: over an ear's rim, high up, the point stood beside the footprints of
    /// what's under it, their boxes leaning away.
    pub fn hole_ground(&self, point: V3, direction: V3, within: (f64, f64)) -> Option<f64> {
        let selection = self.latest()?;
        let mut stand_ins: Vec<usize> = Vec::new();
        for (index, holes) in &selection.ground_fallbacks {
            if !self.tiles.contains_key(index) || stand_ins.contains(index) {
                continue;
            }
            let at = match self.globe {
                Globe::Shape(_) => {
                    let node = &self.nodes[*index];
                    if !line_meets_box(point, direction, node.center, &node.axes, node.halves) {
                        continue;
                    }
                    let Some((t, _)) = self.first_surface(std::iter::once(*index), point, direction, within) else {
                        continue;
                    };
                    add(point, times(direction, t))
                }
                _ => point,
            };
            let over = holes.iter().any(|h| {
                let footprint = self.hole_axes(*h);
                let from = sub(at, self.nodes[*h].center);
                (0..2).all(|a| dot(footprint.0[a], from).abs() <= footprint.1[a])
            });
            if over {
                stand_ins.push(*index);
            }
        }
        self.first_surface(stand_ins.into_iter(), point, direction, within).map(|f| f.0)
    }

    /// The way up at a node's box: from the planet's center, and on a shape the box's own (Shape::bounds())
    fn hole_up(&self, node: &Node) -> V3 {
        match self.globe {
            Globe::Shape(_) => node.axes[2],
            _ => unit(node.center),
        }
    }

    /// A hole's box's two axes across its up, and their half lengths
    fn hole_axes(&self, hole: usize) -> ([V3; 2], [f64; 2]) {
        let node = &self.nodes[hole];
        let up = self.hole_up(node);
        let mut order = [0usize, 1, 2];
        order.sort_by(|a, b| dot(node.axes[*a], up).abs().total_cmp(&dot(node.axes[*b], up).abs()));
        ([node.axes[order[0]], node.axes[order[1]]], [node.halves[order[0]], node.halves[order[1]]])
    }

    /// The loaded tiles a line from within reach meters of point (across the way up) to the planet's center can meet,
    /// for loaded_ground(): those whose boxes come within reach of the line through point and the center, the finest
    /// first. Kept for AROUND_KEPT seconds, while point's moves and the reach's growth add up to less than AROUND_MOVE
    /// of the reach. A tile loaded since isn't in it yet (the coarser one it refines is), one dropped since is passed
    /// over.
    pub fn loaded_around(&mut self, point: V3, reach: f64) -> Vec<usize> {
        let now = self.now();
        if let Some(kept) = &self.around
            && now - kept.made < AROUND_KEPT
            && reach + length(sub(point, kept.point)) <= kept.wide
        {
            return kept.rows.clone();
        }
        let up = match self.globe {
            Globe::Shape(_) => self.globe.up_and_height(point).0,
            _ => unit(point),
        };
        // Room for the point's moves and the reach's growth while it's kept
        let wide = reach * (1.0 + AROUND_MOVE);
        let mut rows: Vec<usize> = self
            .tiles
            .keys()
            .copied()
            .filter(|i| {
                let node = &self.nodes[*i];
                let from = sub(node.center, point);
                let across = sub(from, times(up, dot(from, up)));
                length(across) - length(node.halves) <= wide
            })
            .collect();
        rows.sort_by_key(|i| (-self.nodes[*i].depth, *i));
        self.around = Some(Around { made: now, point, wide, rows: rows.clone() });
        rows
    }

    /// ground() in the finest loaded tile the line meets, selected or not: where the selection's ground has a gap
    /// (the drone flown off it since), coarser or finer than it would be, but the ground nearby, not none. Only among
    /// those given (loaded_around()) if any.
    pub fn loaded_ground(
        &self,
        point: V3,
        direction: V3,
        (reach, back): (f64, f64),
        among: Option<&[usize]>,
    ) -> Option<f64> {
        let all: Vec<usize>;
        let rows: &[usize] = match among {
            Some(rows) => rows,
            None => {
                let mut rows: Vec<usize> = self.tiles.keys().copied().collect();
                rows.sort_by_key(|i| (-self.nodes[*i].depth, *i));
                all = rows;
                &all
            }
        };
        let faces = self.faces(point, direction);
        for index in rows {
            let (Some(tile), node) = (self.tiles.get(index), &self.nodes[*index]) else { continue };
            if !line_meets_box(point, direction, node.center, &node.axes, node.halves) {
                continue;
            }
            // (looked down from beside the drone: the triangle the drone's own search hit last is left as it is)
            let last = tile.mesh.last_hit.get();
            tile.mesh.last_hit.set(None);
            let (ahead, behind) = tile.mesh.ground(sub(point, tile.mesh.center), direction, reach, &faces);
            tile.mesh.last_hit.set(last);
            if let Some(t) = ahead.or(behind.filter(|t| *t >= -back)) {
                return Some(t);
            }
        }
        None
    }

    /// The distance from point (meters) to the nearest of the selection's ground tiles' surfaces, if under limit
    /// (meters), and that nearest point
    pub fn nearest_ground(&self, point: V3, limit: f64) -> Option<(f64, V3)> {
        let selection = self.latest()?;
        // How far each tile's box is, at least: nearest first, as far as the nearest found so far
        let mut gaps: Vec<(f64, usize)> = selection
            .ground
            .iter()
            .filter(|i| self.tiles.contains_key(i))
            .map(|i| {
                let node = &self.nodes[*i];
                (outside_box(point, node.center, &node.axes, node.halves), *i)
            })
            .filter(|g| g.0 < limit)
            .collect();
        gaps.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut best: Option<(f64, V3)> = None;
        let mut limit = limit;
        for (gap, index) in gaps {
            if gap >= limit {
                break;
            }
            let tile = &self.tiles[&index];
            if let Some((d, q)) = tile.mesh.nearest(sub(point, tile.mesh.center), limit) {
                limit = d;
                best = Some((d, add(tile.mesh.center, q)));
            }
        }
        best
    }

    /// The distance from the camera to the nearest tile of a selection's ground, outside its bounding sphere and box,
    /// meters (for selection()): near the ground the camera is inside the spheres of the tiles under it. With no ground
    /// selected, the camera's height.
    fn nearest_selected(&self, selection: Option<&Selection>, camera: V3) -> f64 {
        selection
            .iter()
            .flat_map(|s| &s.ground)
            .map(|i| {
                let node = &self.nodes[*i];
                (length(sub(node.center, camera)) - node.radius).max(outside_box(
                    camera,
                    node.center,
                    &node.axes,
                    node.halves,
                ))
            })
            .min_by(|a, b| a.total_cmp(b))
            .map_or_else(|| self.globe.up_and_height(camera).1.abs().max(1.0), |d| d.max(1e-3))
    }

    /// Whether any tile is loaded
    pub fn has_tiles(&self) -> bool {
        !self.tiles.is_empty()
    }

    /// Google's terms' line: the data providers of the tiles a view's selection shows, most frequent first
    pub fn attribution(&self, name: &str) -> String {
        let Some(selection) = self.shown(name) else { return String::new() };
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for index in selection.draw.iter().chain(selection.fallbacks.iter().map(|f| &f.0)) {
            if let Some(tile) = self.tiles.get(index) {
                for part in tile.copyright.split(';').map(|p| p.trim()).filter(|p| !p.is_empty()) {
                    *counts.entry(part).or_insert(0) += 1;
                }
            }
        }
        let mut names: Vec<(&str, usize)> = counts.into_iter().collect();
        names.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        names.into_iter().map(|n| n.0).collect::<Vec<_>>().join("; ")
    }

    pub fn info(&self) -> String {
        format!(
            "tiles {} loaded ({:.0} MB), {} loading, {} nodes, {} requests ({:.0} MB), {} stale, {} dropped",
            self.tiles.len(),
            self.bytes as f64 / 1e6,
            self.in_flight,
            self.live,
            self.loader.requests(),
            self.loader.received() as f64 / 1e6,
            self.stale,
            self.drops
        )
    }

    /// How many requests the loader has made, and how many are queued or in flight
    pub fn requests(&self) -> (u64, usize) {
        (self.loader.requests(), self.in_flight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::{HIGHEST, LOWEST, RADIUS, cross};
    use std::time::Duration;

    /// The horizon hides nothing that shows: of a tile it hides, no ground, down to the lowest and up to the highest the
    /// tile has, is in line of sight. And near it, it does hide: by a ball as big as the Earth is through its poles, a
    /// camera near the equator had tiles hundreds of kilometers past the horizon
    #[test]
    fn the_horizon_hides_only_what_it_hides() {
        let mut most = 0.0f64;
        for globe in [Globe::Ellipsoid, Globe::Sphere] {
            for k in 0..3000 {
                let share = |by: f64| (k as f64 * by).fract();
                let (lat, lon) = (1.5 * (2.0 * share(0.618034) - 1.0), 6.0 * share(0.754878));
                let camera = globe.at(lat, lon, 10f64.powf(7.0 * share(0.569840)));
                let horizon = Horizon::from(globe.inside().unwrap(), camera).unwrap();
                let (size, tall) = (10f64.powf(2.0 + 3.5 * share(0.819173)), HIGHEST * share(0.671044));
                let way = std::f64::consts::TAU * share(0.549700);
                // From nearly under the camera to twice as far as there's anything to see
                let far = 2.0 * globe.sight(camera) * share(0.438579) / RADIUS;
                let there = |out: f64, across: f64| {
                    let lat_there = lat + (out * way.cos() - across * way.sin());
                    let lon_there = lon + (out * way.sin() + across * way.cos()) / lat.cos().max(0.05);
                    (lat_there.clamp(-1.55, 1.55), lon_there)
                };
                let (lat_there, lon_there) = there(far, 0.0);
                let (up, north) = globe.up_and_north(lat_there, lon_there);
                let halves = [size, size, 0.5 * (tall - LOWEST)];
                let center = globe.at(lat_there, lon_there, 0.5 * (tall + LOWEST));
                let axes = [cross(north, up), north, up];
                if !horizon.hides(center, length(halves), &axes, halves) {
                    let off = length(sub(center, camera));
                    if off > length(halves) + globe.sight(camera) {
                        most = most.max((off - length(halves)) / globe.sight(camera));
                    }
                    continue;
                }
                for corner in 0..27 {
                    let part = |by: usize| (corner / by % 3) as f64 - 1.0;
                    let p = (0..3).fold(center, |p, a| add(p, times(axes[a], part([1, 3, 9][a]) * halves[a])));
                    if globe.up_and_height(p).1 < LOWEST {
                        continue;
                    }
                    let line = sub(p, camera);
                    let blocked =
                        (1..2000).any(|s| globe.up_and_height(add(camera, times(line, s as f64 / 2000.0))).1 < LOWEST);
                    assert!(blocked, "{globe:?} {k}: hidden, but its point {corner} shows");
                }
            }
        }
        assert!(most < 1.2, "a tile {most} times as far as anything shows isn't hidden");
    }

    /// A view that turned and stopped gets a last selection with no motion left in it, though all its tiles are in: the
    /// one before was made while its motion still smeared a little, which leaves tiles too coarse
    #[test]
    fn a_stopped_view_is_sharp() {
        let limits = Limits { workers: 1, decoders: 1, in_flight: 1, memory: 1_000_000 };
        let mut tiles = Tileset::new("/nowhere/tileset.json", None, limits, Form::default());
        let view = |angle: f64| View {
            name: String::new(),
            drone: true,
            camera: [7.0e6, 0.0, 0.0],
            forward: [-angle.cos(), angle.sin(), 0.0],
            planes: Vec::new(),
            k: 500.0,
            target: 16.0,
        };
        let mut most = 0.0f64;
        for frame in 0..60 {
            // Half a radian in 5 frames, then still
            tiles.selection(&view(0.1 * frame.min(5) as f64), 6.0e5, true);
            most = most.max(tiles.latest().unwrap().smear);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(most > MOTION_SHARP, "the turn smeared nothing: the test tests nothing");
        assert_eq!(tiles.latest().unwrap().smear, MOTION_SHARP);
    }
}
