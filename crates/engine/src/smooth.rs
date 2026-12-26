//! A smooth chart's points in floats: a mesh's subdivision limit surface (Catmull-Clark among quads, Loop's among
//! triangles), each face its own (u, v).
//!
//! A *regular* face (every corner of its kind's valence, its neighbors of its kind) is one polynomial patch. An
//! *irregular* one is a tree: split in four again and again, each child regular (a leaf: a patch of its own on its
//! part of the face) or split again, on toward the face's extraordinary corners forever. A point is found by walking
//! down to the leaf that holds it. Right at an extraordinary corner there's no leaf: the patch beside it stands in,
//! moved to meet the corner's limit point (a *corner leaf*); nearer one than the walk goes deep, the patch beside it
//! does (a *stand-in*). Along a mesh's open edge a piece is regular too, where its corners there have as many faces as
//! half of a regular one's ([`Control`]). By a side between a quad and a triangle none ever is: past a depth a piece is
//! its corners' limit points' blend (a *rough leaf*).
//!
//! What a node's points make is linear in them, so a node is a *shape* (its local mesh as a pattern, the same for
//! every node alike anywhere) and its points; a child's points are the shape's matrix for it times the node's. The
//! shapes are found by splitting meshes, which this module doesn't do: they're given to it as they're wanted
//! ([`Need`]), a few dozen for a whole mesh, and from then on every point is worked out here.
//!
//! A point past its face's sides is the surface's beyond them: across the side the way from the face's middle
//! leaves by, into the face there (a face's own polynomial carried on past its sides is nowhere near the surface).

use crate::chart::{Nearest, V3};
use crate::hash::Map;
use crate::numbers::{Q5, Small, bits_of, int_float, integer_ratio, ldexp, quotient};
use crate::patch;
use crate::subdivide::Control;
use crate::weights::Weights;
use dashu::base::{BitTest, UnsignedAbs};
use dashu::integer::IBig;
use dashu::rational::{RBig, Relaxed};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, RwLock};

mod exact;
mod nearest;
mod rings;
pub(crate) mod steps;
use exact::*;
pub use exact::{ExactLeaf, Number, Orders};
use steps::*;
pub(crate) use steps::{of_float, shifted, to_float};

/// How many levels toward an extraordinary corner floats look.
pub const FLOAT_DEPTH: usize = 40;
/// ... and how many in the search for the point below, on a chart with the vertex fix (all but as deep as a [`Path`] is
/// told). Toward a corner of many faces pieces shrink by three fifths or two thirds a level only: what stands in for the
/// surface 40 levels down was many cells wide with 2^27 to 2^32 of them across a face, and straight over a corner of
/// eight quads or more the height came out up to half off (crates/surface's random dives, 25 December 2026)
const BELOW_DEPTH: usize = 58;
/// How many levels toward an extraordinary corner a point right at it looks for its derivatives' stand-in.
pub const CORNER_DEPTH: usize = 8;
/// How many levels down floats look for a regular piece by a border, unless told.
pub const BORDER_DEPTH: usize = 24;
/// A point is past a face's side by more than this (in its parameters, times the side's length).
pub const PAST_SIDE: f64 = 1e-12;
/// A point goes across at most this many sides to the face it's on.
pub const MOST_HOPS: usize = 8;
/// How many nodes the trees keep before those not used since the last time there were as many are let go (the roots
/// and the corner leaves stay).
pub const NODES_KEPT: usize = 60000;
/// How many exact points a chart keeps (Smooth::exact_point_kept(); all let go when there are this many): a deep
/// surface build's are some hundreds, half of them the next loop's too
pub const POINTS_KEPT: usize = 16384;
/// How many levels an exact walk goes at most.
pub const EXACT_DEPTH: usize = 1 << 16;
/// How many levels down floats look for a regular piece by a border, for points in bulk.
pub const COARSE_DEPTH: usize = 10;
/// How many levels down floats look for a regular piece by a border, for a normal a point at a time ([`Smooth::normal`]).
pub const NORMAL_DEPTH: usize = 14;
/// By a border, a normal's walk that comes right to a corner of a piece goes this many levels further toward it, and
/// down to the second level at least, before it takes the piece there (or its rough blend): a lattice point of level
/// 2^k is a corner of a piece k levels down, and a coarse level's corners' normals from pieces three levels down were
/// a degree off.
pub const CORNER_NORMAL: (usize, usize) = (3, 8);
/// By a border, a step's float points come from pieces this many levels finer than its tiles.
pub const STEP_EXTRA: usize = 6;
/// The least step floats hold a face's points apart at: under it, a tile's steps come from its leaf's patch or
/// exactly.
pub const FLOAT_STEP: f64 = 1.0 / (1u64 << 24) as f64;
/// A tile of an irregular face is stepped from its float leaf's patch if it's at most this share of the leaf across,
/// the leaf at least LEAF_LEAST of the face across, and its point in the leaf to within LEAF_SLACK of its size.
pub const LEAF_SHARE: f64 = 1.0 / 64.0;
pub const LEAF_LEAST: f64 = 1.0 / 16384.0;
pub const LEAF_SLACK: f64 = 1e-9;
/// A point of a triangle is on its long side when its offsets add up to the side's room to within this share of it.
pub const ON_LONG_SIDE: f64 = 1e-12;

/// What a face is: a quad (Catmull-Clark's) or a triangle (Loop's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Quad,
    Triangle,
}

impl Kind {
    /// The corners' places in a face's own parameters, in its loop's order.
    pub fn corners(self) -> &'static [(f64, f64)] {
        match self {
            Kind::Quad => &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
            Kind::Triangle => &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)],
        }
    }

    /// Each child's corner 0's place in its parent's parameters, in halves, and its sign (-1: turned half round).
    pub fn children(self) -> [((f64, f64), f64); 4] {
        match self {
            Kind::Quad => [((0.0, 0.0), 1.0), ((1.0, 0.0), 1.0), ((1.0, 1.0), 1.0), ((0.0, 1.0), 1.0)],
            Kind::Triangle => [((0.0, 0.0), 1.0), ((1.0, 0.0), 1.0), ((0.0, 1.0), 1.0), ((1.0, 1.0), -1.0)],
        }
    }

    /// Which child the point (s, t) of a face's own parameters is in.
    pub fn child(self, s: f64, t: f64) -> usize {
        match self {
            Kind::Quad => [[0, 3], [1, 2]][(s >= 0.5) as usize][(t >= 0.5) as usize],
            Kind::Triangle => {
                if s >= 0.5 {
                    1
                } else if t >= 0.5 {
                    2
                } else if s + t < 0.5 {
                    0
                } else {
                    3
                }
            }
        }
    }

    /// The child standing in for the one at an extraordinary corner.
    pub fn across(self, corner: usize) -> usize {
        match self {
            Kind::Quad => (corner + 2) % 4,
            Kind::Triangle => (corner + 1) % 3,
        }
    }

    pub fn middle(self) -> (f64, f64) {
        match self {
            Kind::Quad => (0.5, 0.5),
            Kind::Triangle => (1.0 / 3.0, 1.0 / 3.0),
        }
    }

    /// The face's point nearest (u, v).
    // (max then min, not clamp: a NaN parameter comes out 0, on the face, where clamp would pass it on)
    #[allow(clippy::manual_clamp)]
    pub fn clamp(self, u: f64, v: f64) -> (f64, f64) {
        match self {
            Kind::Quad => (u.max(0.0).min(1.0), v.max(0.0).min(1.0)),
            Kind::Triangle => {
                let (mut u, mut v) = (u.max(0.0), v.max(0.0));
                let mut over = u + v - 1.0;
                if over > 0.0 {
                    (u, v) = ((u - over / 2.0).max(0.0), (v - over / 2.0).max(0.0));
                    over = u + v - 1.0;
                    if over > 0.0 {
                        (u, v) = if u > v { (u - over, v) } else { (u, v - over) };
                    }
                }
                (u, v)
            }
        }
    }
}

/// A node's way down its face's tree: its children's numbers from the root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Path {
    len: u8,
    bits: u128,
}

impl Path {
    fn with(self, child: usize) -> Path {
        Path { len: self.len + 1, bits: self.bits | ((child as u128) << (2 * self.len as u32)) }
    }

    fn parent(self) -> (Path, usize) {
        let len = self.len - 1;
        let shift = 2 * len as u32;
        (Path { len, bits: self.bits & !(3u128 << shift) }, ((self.bits >> shift) & 3) as usize)
    }

    fn children(self) -> impl Iterator<Item = usize> {
        (0..self.len as u32).map(move |k| ((self.bits >> (2 * k)) & 3) as usize)
    }
}

/// A piece of a face with a patch of its own: where it is in the face's parameters (its corner 0, its size, its
/// sign: its own s = sign (u - u0) / size) and its patch's coefficients.
#[derive(Debug, Clone, PartialEq)]
pub struct Leaf {
    pub u0: f64,
    pub v0: f64,
    pub size: f64,
    pub sign: f64,
    pub q: Vec<f64>,
    /// Whether it's a regular piece's own patch (not a corner leaf's moved one, nor a rough leaf's blend)
    pub proper: bool,
}

/// A child of a shape: not asked for yet, one that can't be worked out from the node's rings, or its shape and the
/// matrix taking the node's points to its.
#[derive(Debug, Clone)]
enum Child {
    Unknown,
    None,
    Is { shape: usize, matrix: Arc<Weights> },
}

#[derive(Debug, Clone)]
struct Shape {
    /// How many points a node of this shape has
    n: usize,
    /// Its regular patch's control points (by their numbers), or None if it isn't regular
    control: Option<Vec<Control>>,
    children: [Child; 4],
    /// Its corners' limit masks, once given
    limits: Option<Arc<Weights>>,
}

#[derive(Debug, Clone)]
struct Node {
    shape: usize,
    points: Vec<V3>,
}

/// A patch exactly: its coefficients are whole numbers over one denominator, `c[(a n + b) 3 + k] / d`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactPatch {
    pub d: IBig,
    pub c: Vec<IBig>,
}

/// What's at a node of an irregular face's exact tree: a leaf (a regular piece: its patch), or a split (and,
/// where there are no borders, its corner that's an extraordinary vertex, if one is, with the vertex's limit point).
#[derive(Debug, Clone)]
enum ExactNode {
    Leaf(Arc<ExactPatch>),
    Split(Option<(usize, [RBig; 3])>),
}

#[derive(Debug, Default)]
struct Trees {
    /// The exact trees' nodes, as given: by face and path (the children's numbers from the root)
    exact: Map<(usize, Vec<u8>), ExactNode>,
    /// Regular faces' patches exactly, as given
    exact_patches: Map<usize, Arc<ExactPatch>>,
    /// By a border: nodes' corners' limit points, as given
    exact_corners: Map<(usize, Vec<u8>, usize), [RBig; 3]>,
    shapes: Vec<Shape>,
    /// Each irregular face's root, and which of its corners are regular
    roots: Map<usize, (Arc<Node>, Vec<bool>)>,
    nodes: Map<(usize, Path), Arc<Node>>,
    leaves: Map<(usize, Path), Option<Arc<Leaf>>>,
    rough: Map<(usize, Path), Arc<Leaf>>,
    /// The nodes, leaves and rough leaves kept before the last time there were too many (Trees::turn()): what's
    /// found here goes back among today's, the rest goes at the next turn
    old_nodes: Map<(usize, Path), Arc<Node>>,
    old_leaves: Map<(usize, Path), Option<Arc<Leaf>>>,
    old_rough: Map<(usize, Path), Arc<Leaf>>,
    corner_leaves: Map<(usize, usize), Option<Arc<Leaf>>>,
    /// Deep searches' bases on irregular faces (face, I, J, N): the base's exact point and its patches' expansions
    /// (Smooth::nearest()); the tick asks from the same base, the anchor's, until it moves
    searches: Map<(usize, IBig, IBig, IBig), Base>,
    /// The rings of regular pieces by extraordinary corners (face, corner, how many splits down: [`rings`])
    rings: Map<(usize, usize, usize), Option<Arc<rings::Ring>>>,
}

impl Trees {
    /// With more nodes than are kept, today's become the old ones and the old ones are let go. (They were all let go
    /// at once: on the smooth Darb torus near its top, where a level's tiles reach over many irregular faces, that
    /// was every half second of the user's flight of 10 December 2026 followed again, 135 times in 75 s, the four
    /// builders and the surface's working the same nodes out over and over, a build a second or more.) Those let go are
    /// freed on a thread of their own: 60,000 nodes and their leaves took 33 to 63 ms in the cloud, with the trees
    /// locked, in whichever thread's walk came upon it, the frame's too (a dive up and down the smooth Darb torus,
    /// 23 December 2026: one tick in some ten rounds)
    fn turn(&mut self) {
        if self.nodes.len() > NODES_KEPT {
            let nodes = std::mem::replace(&mut self.old_nodes, std::mem::take(&mut self.nodes));
            let leaves = std::mem::replace(&mut self.old_leaves, std::mem::take(&mut self.leaves));
            let rough = std::mem::replace(&mut self.old_rough, std::mem::take(&mut self.rough));
            // (no thread to be had: freed here)
            let freeing = std::thread::Builder::new().name("er pieces let go".into());
            crate::threads::let_go(freeing.spawn(move || drop((nodes, leaves, rough))));
        }
    }
}

/// A deep search's base on an irregular face: its exact point, the expansions about it of the patches searched
/// in, by their paths in the exact tree (None: the one by an extraordinary vertex), and the last few answers from it,
/// by their targets' bits (and vertex_fix, which a chart's owner may turn on or off between them)
#[derive(Debug, Clone)]
struct Base {
    s0: [RBig; 3],
    patches: Patches,
    answers: Vec<(([u64; 3], bool), Nearest)>,
}

/// How many answers a deep search's base keeps (Base::answers)
const ANSWERS_KEPT: usize = 4;

type Patches = Vec<(Option<Vec<u8>>, Expansion)>;

/// What a deep search has worked out: its base's patches (Base::patches), and while it lasts the nodes of the face's
/// tree its points came down through, the root first (Smooth::steps_expansion())
struct Expansions {
    patches: Patches,
    nodes: Vec<Passed>,
}

/// A node of an irregular face's tree as a deep search's points come through it: what tells which child each is in
struct Passed {
    /// Which way round it is in its face
    sign: f64,
    /// Half its size (the walk's steps: 2^low of them one of the level's), for a triangle's middle child
    half: f64,
    way: Way,
    /// Where its children are among the search's nodes (0: none of its points came to that one)
    children: [usize; 4],
}

/// Where a search's points go on from a node
enum Way {
    /// Into the child on their side of its middle (from the base, the walk's steps)
    On { middle: [f64; 2] },
    /// Nowhere: at a leaf, or by an extraordinary vertex (None); and where its expansion is among the search's
    /// patches, once it's asked for
    End { leaf: Option<Arc<ExactPatch>>, patch: Option<usize> },
}

/// A patch's expansion in steps about a deep search's base: the point d steps from the base is, in steps from the
/// base's point, c + sum e[a][b] x^a y^b, (x, y) = (d - about) / stride
#[derive(Debug, Clone)]
struct Expansion {
    e: Vec<f64>,
    c: V3,
    /// Where it's taken about, in steps from the base: the base itself, or for a patch far off it the patch's middle
    /// (Smooth::steps_expansion())
    about: [f64; 2],
    /// How many steps its offsets are taken in at a time (stride_of())
    stride: f64,
}

impl Expansion {
    /// Its own offset for d steps from the base
    fn strides(&self, d: [f64; 2]) -> [f64; 2] {
        [(d[0] - self.about[0]) / self.stride, (d[1] - self.about[1]) / self.stride]
    }

    /// Its derivatives (a times by u, b by v; by a stride, not a step) d steps from the base, the point itself (0, 0)
    /// without c
    fn derivative(&self, order: usize, d: [f64; 2], a: usize, b: usize) -> Result<V3, Stop> {
        patch::evaluate(&self.e, order, self.strides(d), a, b).map_err(|error| Stop::Bad(error.0))
    }

    /// The point d steps from the base, from the base's
    fn point(&self, order: usize, d: [f64; 2]) -> Result<V3, Stop> {
        let x = self.derivative(order, d, 0, 0)?;
        Ok([self.c[0] + x[0], self.c[1] + x[1], self.c[2] + x[2]])
    }

    /// Where it comes nearest a target (from the base's point), by Newton's steps from d
    fn nearest(&self, order: usize, r: V3, d: [f64; 2]) -> Result<[f64; 2], Stop> {
        let (about, c) = (self.about, self.c);
        let found = patch::newton(&self.e, order, [r[0] - c[0], r[1] - c[1], r[2] - c[2]], self.strides(d))
            .map_err(|error| Stop::Bad(error.0))?;
        let found = found.map(|x| x * self.stride);
        Ok(if about == [0.0, 0.0] { found } else { [found[0] + about[0], found[1] + about[1]] })
    }
}

/// Past 2^WALK_BITS steps across a face a walk down its exact tree takes its offsets in more steps at a time, a float's
/// range being 2^1024 (Smooth::steps_expansion(), Smooth::offsets()). (Deeper still a foot's own offset passes it, past
/// 2,000 halvings by a corner of three faces of the smooth Darb torus: 11 minutes of a dive at 3 heights a second)
pub(crate) const WALK_BITS: usize = 1000;

/// How many deep searches' bases are kept (Trees::searches) before they're all let go
const SEARCHES_KEPT: usize = 256;

/// Who gives a chart's trees what a question lacks ([`Need`]) when it comes to it, by [`Smooth::set_root`] and the like:
/// the question goes on from there. (It used to stop at each, and be asked again whole once it was given: a build of a
/// mesh of 25,000 faces went over all of them again for every one, for minutes.) May say no with the need itself
/// ([`Stop::Need`]): the question stops there.
pub trait Giver: std::fmt::Debug + Send + Sync {
    fn give(&self, chart: &Smooth, need: Need) -> Result<(), Stop>;
}

/// What an evaluation needs that hasn't been given yet. With no [`Giver`] the evaluation stops there, and is made again
/// once it's given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Need {
    /// An irregular face's root
    Root(usize),
    /// A shape's child
    Child(usize, usize),
    /// A shape's corners' limit masks
    Limits(usize),
    /// A regular face's patch exactly
    Patch(usize),
    /// What's at a node of an irregular face's exact tree (the face, the path)
    Node(usize, Vec<u8>),
    /// By a border: the limit point of a corner of a node of a face's exact tree (the face, the path, the corner)
    Corner(usize, Vec<u8>, usize),
}

/// Why an evaluation stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    Need(Need),
    /// Arrays that don't fit, a face the chart hasn't, a tree that can't be walked
    Bad(String),
}

fn bad<T>(text: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Bad(text.into()))
}

/// A scheme's regular patch: a coefficient is `sum_i M[a][b][i] P_i / D` over the control points.
#[derive(Debug, Clone)]
pub struct Patch {
    /// order x order x controls
    pub m: Vec<f64>,
    pub d: f64,
    pub controls: usize,
}

/// A mesh's faces' sides, for points past them: each side (padded to four) as a half-plane of its face's parameters
/// (outward normal, a point), the face beyond it (-1: none), and the affine map from this face's parameters to that
/// one's (two rows of three).
#[derive(Debug, Clone, Default)]
pub struct Sides {
    pub normal: Vec<[[f64; 2]; 4]>,
    pub point: Vec<[[f64; 2]; 4]>,
    pub beyond: Vec<[i64; 4]>,
    pub map: Vec<[[[f64; 3]; 2]; 4]>,
    /// Which side of the face beyond each side that is (-1: none): for the exact questions, whose maps are worked
    /// out from the two faces' corners
    pub beyond_side: Vec<[i64; 4]>,
}

impl Sides {
    /// Whether the face beyond a side is wound the other way (one of the two turned inside out): the map to its
    /// parameters turns them over
    pub(crate) fn against(&self, face: usize, side: usize) -> bool {
        let [[a, b, _], [c, d, _]] = self.map[face][side];
        a * d - b * c < 0.0
    }
}

/// Where a normal is taken near a face's extraordinary corners: each face's corners' (u, v) (padded to four with
/// its last), its middle's, and how near each corner a point is moved off it (0: a regular corner, left alone). At
/// an extraordinary vertex the surface has a normal, but its derivatives in a face's own (u, v) are 0 or unbounded
/// there, and their cross product rounding: a little way off, the normal is the vertex's to within the surface's
/// bend over that way.
#[derive(Debug, Clone, Default)]
pub struct OffCorners {
    pub corner: Vec<[[f64; 2]; 4]>,
    pub middle: Vec<[f64; 2]>,
    pub nudge: Vec<[f64; 4]>,
    /// What a split toward each corner leaves of the surface by it, beside the split before's: its scheme's own share
    /// there ([`crate::mesh::shrink_by`]); 0 for a regular corner, and by a border
    pub shrink: Vec<[f64; 4]>,
}

/// A smooth chart, for points in floats.
#[derive(Debug)]
pub struct Smooth {
    /// One more than the patches' degree in either parameter
    pub order: usize,
    /// Whether the mesh has borders: open edges, or sides between quads and triangles
    pub border: bool,
    /// Whether the surface has pieces no split makes regular (see the module's notes): along a side between a quad and a
    /// triangle; along open edges too if its trees are given without their pieces there (as made, [`Smooth::new`], and
    /// as the add-on's charts were: a [`crate::supply::Supplier`]'s has them)
    pub rough: bool,
    pub kinds: Vec<Kind>,
    pub regular: Vec<bool>,
    /// Every face's patch's coefficients (order x order x 3 each; an irregular face's aren't looked at)
    pub patches: Vec<f64>,
    pub sides: Sides,
    pub quad: Option<Patch>,
    pub triangle: Option<Patch>,
    /// Where normals are taken near extraordinary corners (none given: wherever they're asked for)
    pub off_corners: Option<OffCorners>,
    /// Whether a nearest point near an extraordinary corner is looked for the robust way (starts a few cells off the
    /// corner, only steps that bring the surface no further from the target, and the point below looking at every face
    /// round a corner it lands on): both hosts set it (Godot's map, the Python binding Blender's add-on uses). Off, the
    /// searches are the add-on's Python reference's, question by question, as the parity vectors check them; on, they
    /// differ from it only by a rounding (the reference's own point near such a corner is only good to some 1e-9) or
    /// where the reference is wrong (the smooth Darb torus's dive onto a vertex, tests/darb_surface_deep.rs)
    pub vertex_fix: bool,
    /// Who gives the trees what they lack (none: a question that comes to it stops)
    pub giver: Option<Arc<dyn Giver>>,
    trees: RwLock<Trees>,
    /// Exact points asked so far (Smooth::exact_point_kept(): face, and the point's place on it in lowest terms)
    points: Mutex<Map<(usize, IBig, IBig, IBig), [Relaxed; 3]>>,
    /// This chart among every one made (the threads' last leaves are kept by it: LAST_LEAVES)
    id: u64,
}

/// Charts made so far (a chart's id)
static CHARTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// How many of the leaves a thread last found are kept ([`Smooth::float_leaf_toward`])
const LAST_KEPT: usize = 8;

thread_local! {
    /// The leaves this thread's last walks ended on: each one's chart, face and how far down its tree it is. A
    /// point strictly inside one's piece is on it again, with no walk: a build's points are next to one another, and
    /// each walk took the trees' lock some ten times over, with six threads at it and the writers among them (the
    /// frames' builder in a dive on the smooth Darb torus: most of a build's time, 11 December 2026).
    static LAST_LEAVES: std::cell::RefCell<Vec<(u64, usize, usize, Arc<Leaf>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// From this many bits of a level's cells across a face, an irregular face's nearest point is searched on the exact
/// leaves (with vertex_fix; without, from 2^40). The name is from when that was by a corner only.
pub const CORNER_BITS: usize = 32;

impl Smooth {
    pub fn new(
        order: usize,
        border: bool,
        kinds: Vec<Kind>,
        regular: Vec<bool>,
        patches: Vec<f64>,
        sides: Sides,
        quad: Option<Patch>,
        triangle: Option<Patch>,
    ) -> Result<Smooth, Stop> {
        let faces = kinds.len();
        if order == 0 || regular.len() != faces || patches.len() != faces * order * order * 3 {
            return bad("a smooth chart's patches don't fit its faces");
        }
        if sides.normal.len() != faces
            || sides.point.len() != faces
            || sides.beyond.len() != faces
            || sides.map.len() != faces
        {
            return bad("a smooth chart's sides don't fit its faces");
        }
        if sides.beyond.iter().flatten().any(|&g| g >= faces as i64) || sides.beyond_side.len() != faces {
            return bad("a smooth chart's sides name faces it hasn't");
        }
        if sides.beyond_side.iter().flatten().any(|&j| j >= 4) {
            return bad("a smooth chart's sides name sides a face hasn't");
        }
        for patch in quad.iter().chain(triangle.iter()) {
            if patch.controls == 0 || patch.m.len() != order * order * patch.controls {
                return bad("a scheme's patch doesn't fit the chart's order");
            }
        }
        Ok(Smooth {
            order,
            border,
            rough: border,
            kinds,
            regular,
            patches,
            sides,
            quad,
            triangle,
            off_corners: None,
            vertex_fix: false,
            giver: None,
            trees: RwLock::new(Trees::default()),
            points: Mutex::default(),
            id: CHARTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        })
    }

    pub fn len(&self) -> usize {
        self.kinds.len()
    }

    /// A point (u, v) of face f as a normal is taken at it ([`OffCorners`]): one nearer an extraordinary corner of
    /// its face than that corner's nudge (in either parameter) is moved that far from it, the way it lies from the
    /// corner (right at it: toward the face's middle); the first such corner.
    pub fn off_corner(&self, f: usize, u: f64, v: f64) -> (f64, f64) {
        let Some(off) = &self.off_corners else { return (u, v) };
        let (Some(corners), Some(middle), Some(nudge)) = (off.corner.get(f), off.middle.get(f), off.nudge.get(f))
        else {
            return (u, v);
        };
        for k in 0..4 {
            let way = [u - corners[k][0], v - corners[k][1]];
            let reach = way[0].abs().max(way[1].abs());
            if reach < nudge[k] {
                let toward = if reach > 0.0 {
                    let over = reach.max(1e-300);
                    [way[0] / over, way[1] / over]
                } else {
                    let inward = [middle[0] - corners[k][0], middle[1] - corners[k][1]];
                    let most = inward[0].abs().max(inward[1].abs());
                    [inward[0] / most, inward[1] / most]
                };
                return (corners[k][0] + nudge[k] * toward[0], corners[k][1] + nudge[k] * toward[1]);
            }
        }
        (u, v)
    }

    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }

    // ----- what's given as it's wanted -----

    /// A new shape: how many points its nodes have, and its regular patch's control points if it's regular. Its
    /// number.
    pub fn add_shape(&self, n: usize, control: Option<Vec<Control>>) -> Result<usize, Stop> {
        if control.as_ref().is_some_and(|c| c.iter().any(|c| c.points().any(|x| x >= n))) {
            return bad("a shape's control points aren't its own");
        }
        let mut trees = self.trees.write().unwrap();
        trees.shapes.push(Shape {
            n,
            control,
            children: [Child::Unknown, Child::Unknown, Child::Unknown, Child::Unknown],
            limits: None,
        });
        Ok(trees.shapes.len() - 1)
    }

    /// A shape's child: None if it can't be worked out from the node's rings, else its shape and the matrix taking
    /// the node's points to its, kept as it's given: the supplier's own, shared (Supplier::child()).
    pub fn set_child(&self, shape: usize, child: usize, found: Option<(usize, Arc<Weights>)>) -> Result<(), Stop> {
        let mut trees = self.trees.write().unwrap();
        if shape >= trees.shapes.len() || child >= 4 {
            return bad("no such shape or child");
        }
        let entry = match found {
            None => Child::None,
            Some((to, matrix)) => {
                let fits = |to: &Shape| (matrix.len(), matrix.from()) == (to.n, trees.shapes[shape].n);
                if !trees.shapes.get(to).is_some_and(fits) {
                    return bad("a child's matrix doesn't fit the two shapes");
                }
                Child::Is { shape: to, matrix }
            }
        };
        trees.shapes[shape].children[child] = entry;
        Ok(())
    }

    /// A shape's corners' limit masks: the matrix taking a node's points to its corners' limit points.
    pub fn set_limits(&self, shape: usize, limits: Weights) -> Result<(), Stop> {
        let mut trees = self.trees.write().unwrap();
        let Some(entry) = trees.shapes.get_mut(shape) else { return bad("no such shape") };
        if limits.from() != entry.n || limits.len() < 3 {
            return bad("a shape's limit masks don't fit its points");
        }
        entry.limits = Some(Arc::new(limits));
        Ok(())
    }

    /// An irregular face's root: its shape, its points, and which of its corners are regular.
    pub fn set_root(&self, face: usize, shape: usize, points: Vec<V3>, corner_regular: Vec<bool>) -> Result<(), Stop> {
        let mut trees = self.trees.write().unwrap();
        if face >= self.len() || shape >= trees.shapes.len() || points.len() != trees.shapes[shape].n {
            return bad("a root that doesn't fit its face or its shape");
        }
        if corner_regular.len() != self.kinds[face].corners().len() {
            return bad("a root's corners aren't its face's");
        }
        trees.roots.insert(face, (Arc::new(Node { shape, points }), corner_regular));
        Ok(())
    }

    // ----- what's been given (for the supplier's giving ahead: supply::Supplier::give_ahead) -----

    /// Face's root's shape, if its root has been given
    pub(crate) fn root_shape(&self, face: usize) -> Option<usize> {
        self.trees.read().unwrap().roots.get(&face).map(|(root, _)| root.shape)
    }

    /// A shape's child as given: None while it hasn't been, Some(None) if it can't be worked out, else its shape
    pub(crate) fn child_given(&self, shape: usize, child: usize) -> Option<Option<usize>> {
        match self.trees.read().unwrap().shapes.get(shape)?.children.get(child)? {
            Child::Unknown => None,
            Child::None => Some(None),
            Child::Is { shape, .. } => Some(Some(*shape)),
        }
    }

    /// Whether a shape's limit masks have been given
    pub(crate) fn has_limits(&self, shape: usize) -> bool {
        self.trees.read().unwrap().shapes.get(shape).is_some_and(|s| s.limits.is_some())
    }

    /// The node down face's path in its exact tree as given: None while it hasn't been, else whether it's a split
    pub(crate) fn exact_split(&self, face: usize, path: &[u8]) -> Option<bool> {
        self.trees.read().unwrap().exact.get(&(face, path.to_vec())).map(|node| matches!(node, ExactNode::Split(_)))
    }

    // ----- the trees -----

    fn patch_of(&self, face: usize) -> Result<&Patch, Stop> {
        let found = match self.kinds[face] {
            Kind::Quad => &self.quad,
            Kind::Triangle => &self.triangle,
        };
        found.as_ref().ok_or_else(|| Stop::Bad(format!("face {face}'s kind has no patch")))
    }

    /// What the trees have, as it's found in them; what they lack given first
    fn had<T>(&self, find: impl Fn(&Trees) -> Option<T>, need: impl Fn() -> Need) -> Result<T, Stop> {
        loop {
            let found = find(&self.trees.read().unwrap());
            match (found, &self.giver) {
                (Some(found), _) => return Ok(found),
                (None, Some(giver)) => giver.give(self, need())?,
                (None, None) => return Err(Stop::Need(need())),
            }
        }
    }

    fn root(&self, face: usize) -> Result<(Arc<Node>, Vec<bool>), Stop> {
        self.had(|trees| trees.roots.get(&face).cloned(), || Need::Root(face))
    }

    /// The node down a face's path.
    fn node(&self, face: usize, path: Path) -> Result<Arc<Node>, Stop> {
        if path.len == 0 {
            return Ok(self.root(face)?.0);
        }
        let old = {
            let trees = self.trees.read().unwrap();
            if let Some(found) = trees.nodes.get(&(face, path)) {
                return Ok(found.clone());
            }
            trees.old_nodes.get(&(face, path)).cloned()
        };
        if let Some(found) = old {
            let mut trees = self.trees.write().unwrap();
            trees.turn();
            trees.nodes.insert((face, path), found.clone());
            return Ok(found);
        }
        let (up, child) = path.parent();
        let parent = self.node(face, up)?;
        let given = |trees: &Trees| match &trees.shapes[parent.shape].children[child] {
            Child::Unknown => None,
            Child::None => Some(None),
            Child::Is { shape, matrix } => Some(Some((*shape, matrix.clone()))),
        };
        let Some((shape, matrix)) = self.had(given, || Need::Child(parent.shape, child))? else {
            return bad(format!("face {face}: a child down its tree can't be worked out from its rings"));
        };
        let found = Arc::new(Node { shape, points: matrix.times(&parent.points) });
        let mut trees = self.trees.write().unwrap();
        trees.turn();
        trees.nodes.insert((face, path), found.clone());
        Ok(found)
    }

    /// Where the node down a face's path is in its parameters: (u0, v0, size, sign).
    fn place(&self, face: usize, path: Path) -> (f64, f64, f64, f64) {
        let children = self.kinds[face].children();
        let (mut u0, mut v0, mut size, mut sign) = (0.0, 0.0, 1.0, 1.0);
        for c in path.children() {
            let ((ou, ov), turn) = children[c];
            u0 += sign * size * ou / 2.0;
            v0 += sign * size * ov / 2.0;
            size /= 2.0;
            sign *= turn;
        }
        (u0, v0, size, sign)
    }

    /// A face's leaf down a path, or None if the node there isn't regular.
    fn leaf(&self, face: usize, path: Path) -> Result<Option<Arc<Leaf>>, Stop> {
        let old = {
            let trees = self.trees.read().unwrap();
            if let Some(found) = trees.leaves.get(&(face, path)) {
                return Ok(found.clone());
            }
            trees.old_leaves.get(&(face, path)).cloned()
        };
        if let Some(found) = old {
            self.trees.write().unwrap().leaves.insert((face, path), found.clone());
            return Ok(found);
        }
        let node = self.node(face, path)?;
        let control = self.trees.read().unwrap().shapes[node.shape].control.clone();
        let found = match control {
            None => None,
            Some(control) => {
                let patch = self.patch_of(face)?;
                if control.len() != patch.controls {
                    return bad(format!(
                        "face {face}: a regular piece of {} control points, its patch of {}",
                        control.len(),
                        patch.controls
                    ));
                }
                let n = self.order;
                let points: Vec<V3> = control.iter().map(|c| c.of(&node.points)).collect();
                let mut q = vec![0.0; n * n * 3];
                for cell in 0..n * n {
                    for (i, point) in points.iter().enumerate() {
                        let weight = patch.m[cell * patch.controls + i];
                        if weight != 0.0 {
                            for k in 0..3 {
                                q[cell * 3 + k] += weight * point[k];
                            }
                        }
                    }
                    for k in 0..3 {
                        q[cell * 3 + k] /= patch.d;
                    }
                }
                let (u0, v0, size, sign) = self.place(face, path);
                Some(Arc::new(Leaf { u0, v0, size, sign, q, proper: true }))
            }
        };
        self.trees.write().unwrap().leaves.insert((face, path), found.clone());
        Ok(found)
    }

    /// A node's corners' limit points.
    fn limits(&self, node: &Node, corners: usize) -> Result<Vec<V3>, Stop> {
        let masks = self.had(|trees| trees.shapes[node.shape].limits.clone(), || Need::Limits(node.shape))?;
        if masks.len() < corners {
            return bad("a shape's limit masks are fewer than its face's corners");
        }
        Ok(masks.times(&node.points))
    }

    /// The node down a path as its corners' limit points' blend (bilinear, or a triangle's linear).
    fn rough_leaf(&self, face: usize, path: Path) -> Result<Arc<Leaf>, Stop> {
        let old = {
            let trees = self.trees.read().unwrap();
            if let Some(found) = trees.rough.get(&(face, path)) {
                return Ok(found.clone());
            }
            trees.old_rough.get(&(face, path)).cloned()
        };
        if let Some(found) = old {
            self.trees.write().unwrap().rough.insert((face, path), found.clone());
            return Ok(found);
        }
        let node = self.node(face, path)?;
        let corners = self.kinds[face].corners().len();
        let c = self.limits(&node, corners)?;
        let n = self.order;
        let mut q = vec![0.0; n * n * 3];
        let mut set = |a: usize, b: usize, value: V3| q[(a * n + b) * 3..(a * n + b) * 3 + 3].copy_from_slice(&value);
        set(0, 0, c[0]);
        set(1, 0, [0, 1, 2].map(|k| c[1][k] - c[0][k]));
        if corners == 4 {
            set(0, 1, [0, 1, 2].map(|k| c[3][k] - c[0][k]));
            set(1, 1, [0, 1, 2].map(|k| c[0][k] - c[1][k] + c[2][k] - c[3][k]));
        } else {
            set(0, 1, [0, 1, 2].map(|k| c[2][k] - c[0][k]));
        }
        let (u0, v0, size, sign) = self.place(face, path);
        let found = Arc::new(Leaf { u0, v0, size, sign, q, proper: false });
        let mut trees = self.trees.write().unwrap();
        if trees.rough.len() > 65536 {
            trees.old_rough = std::mem::take(&mut trees.rough);
        }
        trees.rough.insert((face, path), found.clone());
        Ok(found)
    }

    /// The leaf standing in for child c of the node down a path, which isn't regular (right by an extraordinary
    /// corner): the kind's across(c), or any regular child.
    fn stand_in(&self, face: usize, path: Path, c: usize) -> Result<Arc<Leaf>, Stop> {
        let first = self.kinds[face].across(c);
        for d in std::iter::once(first).chain((0..4).filter(|&d| d != c)) {
            if let Some(leaf) = self.leaf(face, path.with(d))? {
                return Ok(leaf);
            }
        }
        bad(format!("face {face}: no regular child by an extraordinary corner"))
    }

    /// The leaf for points in child c of the node down a path, which isn't regular, that deep down.
    fn fallback(&self, face: usize, path: Path, c: usize) -> Result<Arc<Leaf>, Stop> {
        if self.rough { self.rough_leaf(face, path.with(c)) } else { self.stand_in(face, path, c) }
    }

    /// For a point right at a face's corner, if it's an extraordinary vertex: the leaf beside it CORNER_DEPTH
    /// levels toward it, moved to meet the vertex's limit point there; else None.
    fn corner_leaf(&self, face: usize, corner: usize) -> Result<Option<Arc<Leaf>>, Stop> {
        if let Some(found) = self.trees.read().unwrap().corner_leaves.get(&(face, corner)) {
            return Ok(found.clone());
        }
        let (root, regular) = self.root(face)?;
        let found = if regular[corner] {
            None
        } else {
            let kind = self.kinds[face];
            let limit = self.limits(&root, kind.corners().len())?[corner];
            let mut path = Path::default();
            while (path.len as usize) < CORNER_DEPTH && self.leaf(face, path)?.is_none() {
                path = path.with(corner);
            }
            let leaf = match self.leaf(face, path)? {
                Some(leaf) => leaf,
                None if self.rough => self.rough_leaf(face, path)?,
                None => self.stand_in(face, path.parent().0, corner)?,
            };
            let (cu, cv) = kind.corners()[corner];
            let (s, t) = (leaf.sign * (cu - leaf.u0) / leaf.size, leaf.sign * (cv - leaf.v0) / leaf.size);
            let at = patch::value(&leaf.q, self.order, s, t, 0, 0);
            let mut q = leaf.q.clone();
            for k in 0..3 {
                q[k] += limit[k] - at[k];
            }
            Some(Arc::new(Leaf { u0: leaf.u0, v0: leaf.v0, size: leaf.size, sign: leaf.sign, q, proper: false }))
        };
        self.trees.write().unwrap().corner_leaves.insert((face, corner), found.clone());
        Ok(found)
    }

    /// An irregular face's leaf for the point (u, v).
    fn float_leaf(&self, face: usize, u: f64, v: f64, depth: usize) -> Result<Arc<Leaf>, Stop> {
        self.float_leaf_toward(face, u, v, depth, None)
    }

    /// An irregular face's leaf for the point (u, v); with corner, by a border, a walk that comes right to a corner of
    /// a piece goes on toward it ([`CORNER_NORMAL`]: so many levels further, and down to so many at least) and takes
    /// the piece there, or its rough blend
    fn float_leaf_toward(
        &self,
        face: usize,
        u: f64,
        v: f64,
        depth: usize,
        corner: Option<(usize, usize)>,
    ) -> Result<Arc<Leaf>, Stop> {
        if corner.is_none()
            && let Some(leaf) = self.on_last_leaf(face, u, v, depth, Arc::clone)
        {
            return Ok(leaf);
        }
        self.walked_leaf(face, u, v, depth, corner)
    }

    /// What `take` makes of the leaf the point is on, if that's one of the thread's last ones ([`LAST_LEAVES`]): if the
    /// point is strictly inside its piece and the walk would have come as far down. The walk stops at the first regular
    /// piece on the point's way down, which is that one for every point inside it, and gives up for a rougher answer
    /// only where it's `depth` down with no regular piece next. (The newest first, which most points are on. The leaf
    /// is lent: a count of its holders, kept for every point, went from thread to thread among the builders.)
    fn on_last_leaf<R>(
        &self,
        face: usize,
        u: f64,
        v: f64,
        depth: usize,
        take: impl FnOnce(&Arc<Leaf>) -> R,
    ) -> Option<R> {
        let kind = self.kinds[face];
        LAST_LEAVES.with(|last| {
            let last = last.borrow();
            let on = last.iter().rev().find(|(chart, of, down, leaf)| {
                if *chart != self.id || *of != face || *down > depth + 1 {
                    return false;
                }
                let step = leaf.sign / leaf.size;
                let (a, b) = ((u - leaf.u0) * step, (v - leaf.v0) * step);
                match kind {
                    Kind::Quad => 0.0 < a && a < 1.0 && 0.0 < b && b < 1.0,
                    Kind::Triangle => 0.0 < a && 0.0 < b && a + b < 1.0,
                }
            });
            on.map(|(.., leaf)| take(leaf))
        })
    }

    /// float_leaf_toward()'s leaf by the walk down the face's tree
    fn walked_leaf(
        &self,
        face: usize,
        u: f64,
        v: f64,
        depth: usize,
        corner: Option<(usize, usize)>,
    ) -> Result<Arc<Leaf>, Stop> {
        let kind = self.kinds[face];
        // (a face's corner is strictly inside no piece: none of the last leaves was it)
        if let Some(corner) = kind.corners().iter().position(|&c| c == (u, v))
            && let Some(leaf) = self.corner_leaf(face, corner)?
        {
            return Ok(leaf);
        }
        let children = kind.children();
        let (mut path, mut s, mut t) = (Path::default(), u, v);
        let down = |path: Path, s: f64, t: f64, c: usize| {
            let ((ou, ov), turn) = children[c];
            (path.with(c), turn * (2.0 * s - ou), turn * (2.0 * t - ov))
        };
        // (past the splits found before, the trees' lock taken once for them all)
        if corner.is_none() {
            let trees = self.trees.read().unwrap();
            while (path.len as usize) < depth.min(60) && matches!(trees.leaves.get(&(face, path)), Some(None)) {
                (path, s, t) = down(path, s, t, kind.child(s, t));
            }
        }
        loop {
            if let Some(leaf) = self.leaf(face, path)? {
                if corner.is_none() && leaf.proper {
                    LAST_LEAVES.with(|last| {
                        let mut last = last.borrow_mut();
                        if last.len() >= LAST_KEPT {
                            last.remove(0);
                        }
                        last.push((self.id, face, path.len as usize, leaf.clone()));
                    });
                }
                return Ok(leaf);
            }
            if let (Some((extra, least)), true) = (corner, self.rough)
                && let Some(k) = kind.corners().iter().position(|&c| c == (s, t))
            {
                for _ in 0..extra.max(least.saturating_sub(path.len as usize)) {
                    if self.leaf(face, path)?.is_some() {
                        break;
                    }
                    path = path.with(k);
                }
                return match self.leaf(face, path)? {
                    Some(leaf) => Ok(leaf),
                    None => self.rough_leaf(face, path),
                };
            }
            let c = kind.child(s, t);
            if path.len as usize >= depth && self.leaf(face, path.with(c))?.is_none() {
                // Right by an extraordinary corner: the patch beside it (by a border: the piece's corners')
                return self.fallback(face, path, c);
            }
            if path.len >= 60 {
                return bad(format!("face {face}: a tree with no leaf 60 levels down"));
            }
            (path, s, t) = down(path, s, t, c);
        }
    }

    /// How far round (u, v), a point on the face, the face stays the one polynomial its derivatives there are of, in the
    /// face's parameters as its lattice measures (a triangle's at 60 degrees: ground::away()): to the nearest side of
    /// its piece that isn't the face's own. A regular face is one piece (infinite); 0 where a stand-in answers.
    pub fn piece_reach(&self, face: usize, u: f64, v: f64) -> Result<f64, Stop> {
        if self.regular[face] {
            return Ok(f64::INFINITY);
        }
        let depth = if self.rough { BORDER_DEPTH } else { FLOAT_DEPTH };
        let leaf = self.float_leaf(face, u, v, depth)?;
        if !leaf.proper {
            return Ok(0.0);
        }
        let (s, t) = ((u - leaf.u0) * leaf.sign, (v - leaf.v0) * leaf.sign);
        // (each side: how far, and whether it's the face's own; the pieces' places are halves of halves, exact)
        let far = |x0: f64| x0 + leaf.size == 1.0;
        let (sides, lean) = match self.kinds[face] {
            Kind::Quad => (
                vec![
                    (s, leaf.u0 == 0.0),
                    (leaf.size - s, far(leaf.u0)),
                    (t, leaf.v0 == 0.0),
                    (leaf.size - t, far(leaf.v0)),
                ],
                1.0,
            ),
            Kind::Triangle => {
                let upright = leaf.sign > 0.0;
                (
                    vec![
                        (s, upright && leaf.u0 == 0.0),
                        (t, upright && leaf.v0 == 0.0),
                        (leaf.size - s - t, upright && far(leaf.u0 + leaf.v0)),
                    ],
                    0.75f64.sqrt(),
                )
            }
        };
        let least = sides.iter().filter(|(_, own)| !own).map(|(x, _)| x.max(0.0)).fold(f64::INFINITY, f64::min);
        Ok(lean * least)
    }

    /// Face f's unit normal at (u, v), a point at a time: off the face's nudged corners, from a regular face's patch or
    /// an irregular one's float leaf ([`NORMAL_DEPTH`] down by a border, with the [`CORNER_NORMAL`] walk). (The batch
    /// normals, [`crate::chart::Chart::normals`], are the coarse levels' lattices', taken COARSE_DEPTH down: a giant
    /// piece's are this way.)
    pub fn normal(&self, f: usize, u: f64, v: f64) -> Result<V3, Stop> {
        if f >= self.len() {
            return bad(format!("face {f} of {}", self.len()));
        }
        let (u, v) = self.off_corner(f, u, v);
        let n = self.order;
        let size = n * n * 3;
        let leaf;
        let (q, s, t, scale): (&[f64], f64, f64, f64) = if self.regular[f] {
            (&self.patches[f * size..(f + 1) * size], u, v, 1.0)
        } else {
            leaf = self.float_leaf_toward(
                f,
                u,
                v,
                if self.rough { NORMAL_DEPTH } else { FLOAT_DEPTH },
                Some(CORNER_NORMAL),
            )?;
            let scale = leaf.sign / leaf.size;
            (&leaf.q, (u - leaf.u0) * scale, (v - leaf.v0) * scale, scale)
        };
        let (mut sp, mut tp) = (vec![1.0], vec![1.0]);
        for k in 1..n {
            sp.push(sp[k - 1] * s);
            tp.push(tp[k - 1] * t);
        }
        let dsp: Vec<f64> = (0..n).map(|k| if k == 0 { 0.0 } else { k as f64 * sp[k - 1] }).collect();
        let dtp: Vec<f64> = (0..n).map(|k| if k == 0 { 0.0 } else { k as f64 * tp[k - 1] }).collect();
        let (mut a, mut b) = ([0.0; 3], [0.0; 3]);
        for i in 0..n {
            for j in 0..n {
                let c = &q[(i * n + j) * 3..(i * n + j) * 3 + 3];
                let (ka, kb) = (dsp[i] * tp[j], sp[i] * dtp[j]);
                for m in 0..3 {
                    a[m] += ka * c[m];
                    b[m] += kb * c[m];
                }
            }
        }
        let (a, b) = (a.map(|x| scale * x), b.map(|x| scale * x));
        let normal = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        let length = if length == 0.0 { 1e-300 } else { length };
        Ok(normal.map(|x| x / length))
    }

    // ----- past a face's sides -----

    fn past_sides(&self, face: usize, u: f64, v: f64) -> bool {
        let (normal, point) = (&self.sides.normal[face], &self.sides.point[face]);
        (0..4).any(|k| normal[k][0] * (u - point[k][0]) + normal[k][1] * (v - point[k][1]) > PAST_SIDE)
    }

    /// A point (u, v) of a face past its sides as a point of the face it's on: across the side the way from the
    /// face's middle leaves by, into the face beyond, again while past one of its (MOST_HOPS at most, then clamped
    /// to the face). (face, u, v, L): L the map from the first face's parameters to the last's.
    pub fn relocated(&self, face: usize, u: f64, v: f64) -> (usize, f64, f64, [[f64; 2]; 2]) {
        let (mut f, mut u, mut v) = (face, u, v);
        let mut l = [[1.0, 0.0], [0.0, 1.0]];
        for _ in 0..MOST_HOPS {
            if !self.past_sides(f, u, v) {
                return (f, u, v, l);
            }
            let (mu, mv) = self.kinds[f].middle();
            let (normal, point) = (&self.sides.normal[f], &self.sides.point[f]);
            // The side the way from the middle leaves by: the least room / toward
            let mut side = 0;
            let mut least = f64::INFINITY;
            let mut none = true;
            for k in 0..4 {
                let toward = normal[k][0] * (u - mu) + normal[k][1] * (v - mv);
                let room = normal[k][0] * (point[k][0] - mu) + normal[k][1] * (point[k][1] - mv);
                let at = if toward > 0.0 { room / toward } else { f64::INFINITY };
                // (the first of the least; one that isn't a number is the least, as numpy's argmin has it)
                if none || (at.is_nan() && !least.is_nan()) || at < least {
                    (side, least, none) = (k, at, false);
                }
            }
            let beyond = self.sides.beyond[f][side];
            // (no face beyond: every hop after would be this one again)
            if beyond < 0 {
                break;
            }
            let a = self.sides.map[f][side];
            let (nu, nv) = (a[0][0] * u + a[0][1] * v + a[0][2], a[1][0] * u + a[1][1] * v + a[1][2]);
            l = [
                [a[0][0] * l[0][0] + a[0][1] * l[1][0], a[0][0] * l[0][1] + a[0][1] * l[1][1]],
                [a[1][0] * l[0][0] + a[1][1] * l[1][0], a[1][0] * l[0][1] + a[1][1] * l[1][1]],
            ];
            (f, u, v) = (beyond as usize, nu, nv);
        }
        if self.past_sides(f, u, v) {
            (u, v) = self.kinds[f].clamp(u, v);
        }
        (f, u, v, l)
    }

    // ----- points -----

    /// A point in its face (not past its sides): each of `wanted`'s derivatives there.
    fn at(
        &self,
        face: usize,
        u: f64,
        v: f64,
        wanted: &[(usize, usize)],
        depth: usize,
        out: &mut [V3],
    ) -> Result<(), Stop> {
        let n = self.order;
        if self.regular[face] {
            let size = n * n * 3;
            let patch = &self.patches[face * size..(face + 1) * size];
            if wanted == [(1, 0), (0, 1)] {
                (out[0], out[1]) = patch::first_derivatives(patch, n, u, v);
                return Ok(());
            }
            for (slot, &(a, b)) in out.iter_mut().zip(wanted) {
                *slot = patch::value(patch, n, u, v, a, b);
            }
            return Ok(());
        }
        let mut on = |leaf: &Arc<Leaf>| {
            let step = leaf.sign / leaf.size;
            let (s, t) = ((u - leaf.u0) * step, (v - leaf.v0) * step);
            if wanted == [(1, 0), (0, 1)] {
                let (by_u, by_v) = patch::first_derivatives(&leaf.q, n, s, t);
                out[0] = [step * by_u[0], step * by_u[1], step * by_u[2]];
                out[1] = [step * by_v[0], step * by_v[1], step * by_v[2]];
                return;
            }
            for (slot, &(a, b)) in out.iter_mut().zip(wanted) {
                let value = patch::value(&leaf.q, n, s, t, a, b);
                // (the point itself, which most calls are for, as it is)
                let scale = if a + b == 0 { 1.0 } else { step.powi((a + b) as i32) };
                *slot = [scale * value[0], scale * value[1], scale * value[2]];
            }
        };
        if self.on_last_leaf(face, u, v, depth, &mut on).is_none() {
            on(&self.walked_leaf(face, u, v, depth, None)?);
        }
        Ok(())
    }

    /// Faces' points at (u, v), or their derivatives: for each (du, dv) of `wanted` (to the second, past a face's
    /// sides), three numbers a point. `depth`: by a border, how many levels down a regular piece is looked for
    /// (BORDER_DEPTH unless given); elsewhere FLOAT_DEPTH whatever it says. A point past its face's sides is the
    /// surface's beyond them, its derivatives still in its own face's parameters.
    pub fn evaluate(
        &self,
        faces: &[i64],
        u: &[f64],
        v: &[f64],
        wanted: &[(usize, usize)],
        depth: Option<usize>,
    ) -> Result<Vec<Vec<f64>>, Stop> {
        if u.len() != faces.len() || v.len() != faces.len() {
            return bad(format!("{} faces, {} and {} parameters", faces.len(), u.len(), v.len()));
        }
        if let Some(face) = faces.iter().find(|&&f| f < 0 || f as usize >= self.len()) {
            return bad(format!("face {face} of {}", self.len()));
        }
        let depth = if self.rough { depth.unwrap_or(BORDER_DEPTH) } else { FLOAT_DEPTH };
        let mut outs: Vec<Vec<f64>> = wanted.iter().map(|_| Vec::with_capacity(3 * faces.len())).collect();
        let mut found = vec![[0.0; 3]; wanted.len()];
        // A point past its face's sides is the surface's where it is, its derivatives back in its own face's
        // parameters (d/dp_i = sum_x d/dq_x L[x][i], q the new face's parameters, L = dq/dp): each of the orders
        // `wanted` asks, all of it (the higher first, so first derivatives come as at()'s one-pass (1, 0), (0, 1)).
        // Each point goes its own way: one past its sides leaves the rest of a batch the plain one.
        let mut needed: Vec<(usize, usize)> = Vec::new();
        for &(a, b) in wanted {
            for first in (0..=a + b).rev() {
                if !needed.contains(&(first, a + b - first)) {
                    needed.push((first, a + b - first));
                }
            }
        }
        let slot = |a: usize, b: usize| needed.iter().position(|&x| x == (a, b)).unwrap();
        let mut moved = vec![[0.0; 3]; needed.len()];
        for i in 0..faces.len() {
            let face = faces[i] as usize;
            if !self.past_sides(face, u[i], v[i]) {
                self.at(face, u[i], v[i], wanted, depth, &mut found)?;
                for (out, value) in outs.iter_mut().zip(&found) {
                    out.extend_from_slice(value);
                }
                continue;
            }
            if wanted.iter().any(|&(a, b)| a + b > 2) {
                return bad("derivatives past a face's sides only to the second");
            }
            let (g, gu, gv, l) = self.relocated(face, u[i], v[i]);
            self.at(g, gu, gv, &needed, depth, &mut moved)?;
            for (out, &(a, b)) in outs.iter_mut().zip(wanted) {
                let value: V3 = match a + b {
                    0 => moved[slot(0, 0)],
                    1 => {
                        let i = if a == 1 { 0 } else { 1 };
                        let (by_u, by_v) = (moved[slot(1, 0)], moved[slot(0, 1)]);
                        [0, 1, 2].map(|k| l[0][i] * by_u[k] + l[1][i] * by_v[k])
                    }
                    _ => {
                        let (i, j) = if a == 2 {
                            (0, 0)
                        } else if b == 2 {
                            (1, 1)
                        } else {
                            (0, 1)
                        };
                        let second = [[moved[slot(2, 0)], moved[slot(1, 1)]], [moved[slot(1, 1)], moved[slot(0, 2)]]];
                        let mut sum = [0.0; 3];
                        for x in 0..2 {
                            for y in 0..2 {
                                for k in 0..3 {
                                    sum[k] += l[x][i] * l[y][j] * second[x][y][k];
                                }
                            }
                        }
                        sum
                    }
                };
                out.extend_from_slice(&value);
            }
        }
        Ok(outs)
    }
}
