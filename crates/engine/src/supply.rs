//! What a smooth chart's trees ask for (smooth::Need), answered from the mesh itself. The float trees' roots (the
//! faces within two rings of a face, as a shape and its points), the shapes' children and limit masks (subdivide's
//! Shape), and the exact trees: a regular face's patch in whole numbers over D 2^E, what's at a node down an irregular
//! face's path (a regular piece's patch, or a split and its corner that's an extraordinary vertex with the vertex's
//! limit point), a node's corner's limit point.
//!
//! The mesh's float32 coordinates are whole numbers over 2^E, exactly: every answer in whole numbers and fractions
//! is to the last digit what the surface is.
//!
//! All quads (Catmull-Clark), all triangles (Loop with Warren's weights) or both together (Stam and Loop's: along the
//! sides between them no piece is ever regular), closed or with open edges (along which one is as inside, but by the
//! edges' own uneven corners: [`Control`]).

use crate::chart::V3;
use crate::mesh::shrink_by;
use crate::smooth::{Kind, Need, OffCorners, Patch, Sides, Smooth, Stop};
use crate::subdivide::{
    Control, LocalMesh, SchemePatch, Shape, ShapeKey, canonical, catmull_clark_patch, faces_within, loop_patch,
};
use crate::weights::{WHOLE_UNDER, Weights, WholeWeights};
use dashu::base::BitTest;
use dashu::integer::IBig;
use dashu::rational::RBig;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Where a node of the faces' exact trees is kept: by its face and its path from the face's root; or, straight down
/// toward a crowded vertex ([`CROWDED`]), by the vertex and how many splits down, one node for all the vertex's faces
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Place {
    Face(usize, Vec<u8>),
    Vertex(usize, usize),
}

/// A node of the exact trees kept
#[derive(Debug)]
enum Kept {
    /// A face's root, or one straight down toward a crowded vertex
    Round(Box<Node>),
    /// Any other
    Piece(Piece),
}

/// A node of the exact trees as the faces round it, a mesh of their own
#[derive(Debug, Clone)]
struct Node {
    mesh: LocalMesh<IBig>,
    /// Which face of the mesh is each of the mesh's faces' own piece there, by the face and its corner at the crowded
    /// vertex (corner 0 where the node is a face's own)
    pieces: HashMap<(usize, u8), usize>,
    /// The mesh split, once anything under the node was asked for: the finer mesh, and each face's children there
    split: Option<(LocalMesh<IBig>, Vec<[Option<usize>; 4]>)>,
}

/// A node of the exact trees by its shape: its shape's number among the exact trees' own ([`Supplier::ways`]), and its
/// points in the shape's order, over a scale. A child's points are its own times a matrix, the same for every node of the
/// shape. (Split as a mesh each was 0.45 ms, by a side between quads and triangles, where a floor asks for thousands.)
#[derive(Debug)]
struct Piece {
    way: usize,
    points: Vec<[IBig; 3]>,
    scale: IBig,
}

/// A shape as the exact trees go down it, and once they've gone down from one its children: each one's number and matrix
/// (None: one that floats don't tell, a node of which is split as a mesh every time), None where it can't be worked out
#[derive(Debug)]
struct Way {
    shape: Shape,
    #[allow(clippy::type_complexity)]
    children: Option<Vec<Option<(usize, Option<WholeWeights>)>>>,
}

/// A node, looked up: a face of a mesh with its rings round it, or a shape's
enum Found<'a> {
    Round(&'a LocalMesh<IBig>, usize),
    Piece(&'a Shape, &'a Piece),
}

#[derive(Debug)]
pub struct Supplier {
    /// How many sides the mesh's faces have (4 or 3; 0: some of each), the chart's order (its schemes' most) and the
    /// schemes' patches
    pub sides: usize,
    pub order: usize,
    quad: Option<SchemePatch>,
    triangle: Option<SchemePatch>,
    pub(crate) loops: Vec<Vec<usize>>,
    pub(crate) positions: Vec<V3>,
    valence: Vec<usize>,
    pub(crate) faces_of: Vec<Vec<usize>>,
    boundary: BTreeSet<(usize, usize)>,
    /// The coordinates as whole numbers over 2^e
    pub e: usize,
    ints: Vec<Vec<IBig>>,
    /// Each face's regular patch's control points (None: an irregular face)
    pub controls: Vec<Option<Vec<Control>>>,
    nodes: HashMap<Place, Kept>,
    /// The nodes kept before the last time there were too many (Supplier::turn()): what's found here goes back among
    /// today's, the rest goes at the next turn
    old_nodes: HashMap<Place, Kept>,
    /// How many nodes are kept before a turn (EXACT_NODES_KEPT), and how many of today's the last turn held on to
    exact_kept: usize,
    held: usize,
    /// The crowded vertices a node was asked for by since the last turn, how much of theirs a turn holds on to at most
    /// (CROWDS_HELD), and how much has been worked out since (bytes, about)
    crowds: HashSet<usize>,
    crowds_held: usize,
    crowds_new: usize,
    /// How many of their nodes questions have had worked out (not those worked out ahead, [`Supplier::next_toward`])
    pub crowds_asked: u64,
    /// The exact trees' shapes below their roots, numbered as they're come to (the chart's own are numbered as it's given
    /// them)
    ways: Vec<Way>,
    way_ids: HashMap<ShapeKey, usize>,
    /// What a shape's matrix is told in whole numbers up to ([`WHOLE_UNDER`])
    whole_under: i64,
    /// The shapes given to the chart, as it numbers them, each with its children once worked out
    shapes: Vec<Shape>,
    shape_ids: HashMap<ShapeKey, usize>,
    children: HashMap<usize, Children>,
}

/// A vertex of more faces than this is a crowded one: the nodes of its faces' exact trees straight down toward it are one
/// for all of them, three rings of faces round it. Each face its own, they were as many times the same work as it has
/// faces, each time over all of them: the middle of a round cap of 256 sides had a mesh of 256 faces round it worked out
/// 256 times a level. By a vertex of few faces the third ring costs more than that saves, where not all are asked for.
pub const CROWDED: usize = 8;

/// What's said of a piece that can't be worked out
fn cannot(f: usize, path: &[u8]) -> Stop {
    Stop::Bad(format!("face {f}: a child down {path:?} can't be worked out from its rings"))
}

impl Node {
    /// A node of a mesh: which of the finer mesh's faces each is, and the faces' own pieces among those
    fn new(mesh: LocalMesh<IBig>, order: &[usize], own: Vec<((usize, u8), usize)>) -> Node {
        // (the order is least first)
        let pieces = own.into_iter().map(|(key, t)| (key, order.binary_search(&t).expect("a face within its rings")));
        Node { mesh, pieces: pieces.collect(), split: None }
    }

    /// About how much it takes with its split, made or not (bytes): four faces there for one here, and as many points and
    /// two more for each face, every point three whole numbers as long as the scale
    fn bytes(&self) -> usize {
        let (points, faces) = (self.mesh.points.len(), self.mesh.loops.len());
        (2 * points + 2 * faces) * 3 * (self.mesh.scale.bit_len() / 8 + 64) + 5 * faces * 150
    }

    fn split(&mut self) -> &(LocalMesh<IBig>, Vec<[Option<usize>; 4]>) {
        self.split.get_or_insert_with(|| self.mesh.subdivide())
    }

    /// The node of a child of one of its pieces; None if it can't be worked out here
    fn child(&mut self, piece: (usize, u8), child: u8) -> Option<Shaped> {
        let t = self.pieces[&piece];
        let (finer, children) = self.split();
        shaped(finer, children[t][child as usize]?)
    }

    /// The node a split further toward its crowded vertex
    fn toward_vertex(&mut self) -> Option<Node> {
        self.split();
        let (finer, children) = self.split.as_ref()?;
        let child = |(key, t): (&(usize, u8), &usize)| Some((*key, children[*t][key.1 as usize]?));
        let own: Vec<_> = self.pieces.iter().map(child).collect::<Option<_>>()?;
        let (mesh, order) = finer.within(&own.iter().map(|(_, t)| *t).collect::<Vec<_>>(), 2);
        Some(Node::new(mesh, &order, own))
    }
}

/// A node by its shape: the key, and its points in the shape's order, over a scale
type Shaped = (ShapeKey, Vec<[IBig; 3]>, IBig);

/// A mesh's face with the two rings round it; None if they aren't joined by their edges
fn shaped(mesh: &LocalMesh<IBig>, t: usize) -> Option<Shaped> {
    let (mesh, t) = mesh.around(t, 2);
    let (key, order) = canonical(&mesh, t)?;
    let points = order.iter().map(|x| [0, 1, 2].map(|k| mesh.points[x][k].clone())).collect();
    Some((key, points, mesh.scale))
}

impl Piece {
    /// Its shape's faces as a mesh with its points, itself the first of them
    fn mesh(&self, shape: &Shape) -> LocalMesh<IBig> {
        let (sides, loops, valence, boundary) = &shape.key;
        LocalMesh::new(
            *sides,
            self.points.iter().map(|point| point.to_vec()).enumerate().collect(),
            valence.iter().copied().enumerate().collect(),
            loops.clone(),
            self.scale.clone(),
            boundary.iter().copied().collect(),
        )
    }
}

/// A shape's children: each one's shape and its matrix, the one the chart is given (None where it can't be worked out),
/// and what its weights are whole numbers over
type Children = Vec<Option<(ShapeKey, Arc<Weights>, IBig)>>;

fn children_of(shape: &Shape) -> Children {
    shape.children().into_iter().map(|c| c.map(|(key, matrix, under)| (key, Arc::new(matrix), under))).collect()
}

/// How many threads work out a level's shapes side by side at most ([`Supplier::give_shapes`]): the headset's
/// processor has about as many cores free of the frame's own work
const SHAPE_THREADS: usize = 4;

/// Each item's answer, in the items' order, worked out on up to SHAPE_THREADS threads, each taking the next item left
pub fn side_by_side<A: Sync, B: Send>(items: &[A], work: impl Fn(&A) -> B + Sync) -> Vec<B> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(SHAPE_THREADS).min(items.len());
    if threads < 2 {
        return items.iter().map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let taking = || {
        let mut done = Vec::new();
        while let Some((i, item)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, items.get(i)?))) {
            done.push((i, work(item)));
        }
        done
    };
    let mut all: Vec<(usize, B)> = std::thread::scope(|scope| {
        let others: Vec<_> = (1..threads).map(|_| scope.spawn(taking)).collect();
        let mut all = taking();
        for other in others {
            all.extend(other.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)));
        }
        all
    });
    all.sort_unstable_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, answer)| answer).collect()
}

/// A float's value as a whole number over a power of two: (the number, the power's exponent)
fn ratio(x: f64) -> (IBig, usize) {
    if x == 0.0 || !x.is_finite() {
        return (IBig::ZERO, 0);
    }
    let bits = x.to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i64;
    let fraction = bits & ((1u64 << 52) - 1);
    let (mut mantissa, mut power) =
        if exponent == 0 { (fraction, -1074) } else { (fraction | (1u64 << 52), exponent - 1075) };
    let spare = mantissa.trailing_zeros() as i64;
    mantissa >>= spare;
    power += spare;
    let whole = IBig::from(mantissa) * if x < 0.0 { IBig::from(-1) } else { IBig::ONE };
    if power >= 0 { (whole << power as usize, 0) } else { (whole, (-power) as usize) }
}

impl Supplier {
    /// A mesh's faces (loops of vertex numbers, all of four sides or all of three) and its vertices' positions (their
    /// float32 coordinates)
    pub fn new(positions: Vec<V3>, loops: Vec<Vec<usize>>) -> Result<Supplier, String> {
        if loops.is_empty() || loops.iter().any(|l| l.len() != 3 && l.len() != 4) {
            return Err("a smooth chart needs faces of three or four sides".into());
        }
        let (quads, triangles) = (loops.iter().any(|l| l.len() == 4), loops.iter().any(|l| l.len() == 3));
        let sides = if quads && triangles {
            0
        } else if quads {
            4
        } else {
            3
        };
        let mut faces_of: Vec<Vec<usize>> = vec![Vec::new(); positions.len()];
        let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
        for (f, face) in loops.iter().enumerate() {
            for (s, &x) in face.iter().enumerate() {
                if x >= positions.len() {
                    return Err("a face names a vertex the mesh hasn't".into());
                }
                if faces_of[x].last() != Some(&f) {
                    faces_of[x].push(f);
                }
                let y = face[(s + 1) % face.len()];
                *edges.entry((x.min(y), x.max(y))).or_insert(0) += 1;
            }
        }
        if edges.values().any(|count| *count > 2) {
            return Err("a smooth chart needs a manifold mesh (no edge of three faces or more)".into());
        }
        let boundary: BTreeSet<(usize, usize)> =
            edges.iter().filter(|(_, count)| **count == 1).map(|(e, _)| *e).collect();
        let mut rim: HashMap<usize, usize> = HashMap::new();
        for (a, b) in &boundary {
            *rim.entry(*a).or_insert(0) += 1;
            *rim.entry(*b).or_insert(0) += 1;
        }
        if rim.values().any(|count| *count != 2) {
            return Err("a smooth chart needs a boundary of simple loops (a vertex on it on two of its edges)".into());
        }
        let valence: Vec<usize> = faces_of.iter().map(|f| f.len()).collect();
        // The float32 coordinates as whole numbers over 2^E
        let ratios: Vec<(IBig, usize)> = positions.iter().flat_map(|p| p.iter().map(|x| ratio(*x))).collect();
        let e = ratios.iter().map(|r| r.1).max().unwrap_or(0);
        let ints: Vec<Vec<IBig>> = ratios.chunks(3).map(|p| p.iter().map(|(n, d)| n << (e - d)).collect()).collect();
        let quad = quads.then(catmull_clark_patch);
        let triangle = if triangles { Some(loop_patch().ok_or("the Loop patch can't be worked out")?) } else { None };
        let order = if triangles { 5 } else { 4 };
        let mut supplier = Supplier {
            sides,
            order,
            quad,
            triangle,
            loops,
            positions,
            valence,
            faces_of,
            boundary,
            e,
            ints,
            controls: Vec::new(),
            nodes: HashMap::new(),
            old_nodes: HashMap::new(),
            exact_kept: EXACT_NODES_KEPT,
            held: 0,
            crowds: HashSet::new(),
            crowds_held: CROWDS_HELD,
            crowds_new: 0,
            crowds_asked: 0,
            ways: Vec::new(),
            way_ids: HashMap::new(),
            whole_under: WHOLE_UNDER,
            shapes: Vec::new(),
            shape_ids: HashMap::new(),
            children: HashMap::new(),
        };
        // Each face's control points, from the whole mesh as one local mesh (every vertex's ring whole)
        let whole = supplier.local(&(0..supplier.loops.len()).collect::<Vec<_>>());
        supplier.controls = (0..supplier.loops.len()).map(|f| whole.control(f)).collect();
        Ok(supplier)
    }

    /// Whether the mesh has borders: open edges, or sides between quads and triangles
    pub fn border(&self) -> bool {
        !self.boundary.is_empty() || self.rough()
    }

    /// Whether the surface has pieces no split makes regular: along the sides between quads and triangles
    pub fn rough(&self) -> bool {
        self.sides == 0
    }

    /// A face's scheme's patch and own order (4: a quad's; 5: a triangle's)
    fn scheme(&self, sides: usize) -> Result<(&SchemePatch, usize), Stop> {
        let found =
            if sides == 4 { self.quad.as_ref().map(|p| (p, 4)) } else { self.triangle.as_ref().map(|p| (p, 5)) };
        found.ok_or_else(|| Stop::Bad("a face of a kind the mesh hasn't".into()))
    }

    /// Faces of the mesh as a local mesh of whole numbers over 2^E
    fn local(&self, faces: &[usize]) -> LocalMesh<IBig> {
        let loops: Vec<Vec<usize>> = faces.iter().map(|f| self.loops[*f].clone()).collect();
        let used: BTreeSet<usize> = loops.iter().flatten().copied().collect();
        LocalMesh::new(
            self.sides,
            used.iter().map(|x| (*x, self.ints[*x].clone())).collect(),
            used.iter().map(|x| (*x, self.valence[*x])).collect(),
            loops,
            IBig::ONE << self.e,
            self.boundary.iter().copied().filter(|e| used.contains(&e.0) && used.contains(&e.1)).collect(),
        )
    }

    /// The faces within two rings of these, in order
    fn rings(&self, faces: &[usize]) -> Vec<usize> {
        faces_within(faces, 2, &self.loops, |x| &self.faces_of[x])
    }

    /// A shape's number, as the chart is given it (the first time: its vertices and control points)
    fn shape_number(&mut self, key: ShapeKey, chart: Option<&Smooth>) -> Result<usize, Stop> {
        if let Some(found) = self.shape_ids.get(&key) {
            return Ok(*found);
        }
        let shape = Shape::new(key.clone());
        let number = self.shapes.len();
        if let Some(chart) = chart {
            let given = chart.add_shape(shape.n, shape.control.clone())?;
            if given != number {
                return Err(Stop::Bad("the chart numbers its shapes another way than its supplier".into()));
            }
        }
        self.shapes.push(shape);
        self.shape_ids.insert(key, number);
        Ok(number)
    }

    /// The shapes given so far, as numbered
    pub fn shapes(&self) -> &[Shape] {
        &self.shapes
    }

    /// The faces round face f, two rings of them, as a shape: its key, its vertices (the mesh's) in its order, and
    /// whether each of the face's corners is a regular one for its scheme
    pub(crate) fn shape_round(&self, f: usize) -> Result<(ShapeKey, Vec<usize>, Vec<bool>), Stop> {
        let order = self.rings(&[f]);
        let at = order.iter().position(|g| *g == f).unwrap_or(0);
        let loops: Vec<Vec<usize>> = order.iter().map(|g| self.loops[*g].clone()).collect();
        let used: BTreeSet<usize> = loops.iter().flatten().copied().collect();
        let mesh: LocalMesh<f64> = LocalMesh::new(
            self.sides,
            used.iter().map(|x| (*x, self.positions[*x].to_vec())).collect(),
            used.iter().map(|x| (*x, self.valence[*x])).collect(),
            loops,
            IBig::ONE,
            self.boundary.iter().copied().filter(|e| used.contains(&e.0) && used.contains(&e.1)).collect(),
        );
        let regular = self.loops[f].iter().map(|x| mesh.corner_regular(*x, self.loops[f].len())).collect();
        let (key, vertices) = canonical(&mesh, at)
            .ok_or_else(|| Stop::Bad(format!("face {f}: its faces aren't joined by their edges")))?;
        Ok((key, vertices, regular))
    }

    /// Face f's float tree's root: its shape's number, its points in the shape's order, and whether each of the
    /// face's corners is a regular one for its scheme
    pub fn root(&mut self, f: usize, chart: Option<&Smooth>) -> Result<(usize, Vec<V3>, Vec<bool>), Stop> {
        let (key, vertices, regular) = self.shape_round(f)?;
        let points = vertices.iter().map(|x| self.positions[*x]).collect();
        Ok((self.shape_number(key, chart)?, points, regular))
    }

    /// A shape's child: its shape's number and its matrix, or None if it can't be worked out
    pub fn child(
        &mut self,
        shape: usize,
        child: usize,
        chart: Option<&Smooth>,
    ) -> Result<Option<(usize, Arc<Weights>)>, Stop> {
        if !self.children.contains_key(&shape) {
            let of = self.shapes.get(shape).ok_or_else(|| Stop::Bad("a shape the supplier hasn't".into()))?;
            self.children.insert(shape, children_of(of));
        }
        let Some((key, matrix, _)) = self.children[&shape].get(child).cloned().flatten() else { return Ok(None) };
        Ok(Some((self.shape_number(key, chart)?, matrix)))
    }

    /// A shape's corners' limit masks
    pub fn limits(&self, shape: usize) -> Result<Weights, Stop> {
        Ok(self.shapes.get(shape).ok_or_else(|| Stop::Bad("a shape the supplier hasn't".into()))?.limits())
    }

    /// A regular patch's coefficients from its control points (whole numbers over scale): the denominator, and the
    /// coefficients times it (of u^a v^b, each its three coordinates)
    fn patch_ints(&self, sides: usize, points: &[Vec<IBig>], scale: &IBig) -> Result<(IBig, Vec<IBig>), Stop> {
        let ((m, d, controls), own) = self.scheme(sides)?;
        let n = self.order;
        let mut out = Vec::with_capacity(n * n * 3);
        // (the chart's order may be more than the scheme's own: its coefficients past it are 0)
        for a in 0..n {
            for b in 0..n {
                for k in 0..3 {
                    let mut sum = IBig::ZERO;
                    if a < own && b < own {
                        for i in 0..*controls {
                            let weight = &m[(a * own + b) * controls + i];
                            if *weight != IBig::ZERO {
                                sum += weight * &points[i][k];
                            }
                        }
                    }
                    out.push(sum);
                }
            }
        }
        Ok((d * scale, out))
    }

    /// Regular face f's patch exactly: whole numbers over D 2^E
    pub fn patch(&self, f: usize) -> Result<(IBig, Vec<IBig>), Stop> {
        let control = self
            .controls
            .get(f)
            .and_then(|c| c.as_ref())
            .ok_or_else(|| Stop::Bad(format!("face {f} isn't regular")))?;
        let points: Vec<Vec<IBig>> = control.iter().map(|c| c.of_whole(|x| &self.ints[x])).collect();
        self.patch_ints(self.loops[f].len(), &points, &(IBig::ONE << self.e))
    }

    /// A shape's number among the exact trees' own
    fn way(&mut self, key: ShapeKey) -> usize {
        *self.way_ids.entry(key).or_insert_with_key(|key| {
            self.ways.push(Way { shape: Shape::new(key.clone()), children: None });
            self.ways.len() - 1
        })
    }

    /// The node of a node's child, both by their shapes; None if it can't be worked out from the node's rings, or that
    /// one isn't kept by its shape
    fn below(&mut self, place: &Place, child: u8) -> Option<Piece> {
        let Some(&Kept::Piece(Piece { way: from, .. })) = self.nodes.get(place) else { return None };
        if self.ways[from].children.is_none() {
            // (what the chart's own trees have of the shape, if they've been there)
            let of = &self.ways[from].shape;
            let had = self.shape_ids.get(&of.key).and_then(|shape| self.children.get(shape));
            let children = had.cloned().unwrap_or_else(|| children_of(of));
            let most = self.whole_under;
            let mut child =
                |(key, matrix, under): (ShapeKey, Arc<Weights>, IBig)| (self.way(key), matrix.whole(&under, most));
            let children = children.into_iter().map(|found| found.map(&mut child)).collect();
            self.ways[from].children = Some(children);
        }
        let (way, matrix) = self.ways[from].children.as_ref()?.get(child as usize)?.as_ref()?;
        let Some(Kept::Piece(piece)) = self.nodes.get(place) else { return None };
        let (points, scale) = match matrix {
            Some(matrix) => (matrix.times(&piece.points), &piece.scale * matrix.under),
            None => {
                let (finer, children) = piece.mesh(&self.ways[from].shape).subdivide();
                let (_, points, scale) = shaped(&finer, children[0][child as usize]?)?;
                (points, scale)
            }
        };
        Some(Piece { way: *way, points, scale })
    }

    /// Where the node so many levels down irregular face f's path is kept, and which corner of the face it goes toward
    /// there (0 for a node of the face's own). The first of a path to somewhere beside a crowded vertex are the vertex's
    /// too, as long as it goes straight there; the root is in any case.
    fn place(&self, f: usize, path: &[u8], level: usize) -> (Place, u8) {
        let face = &self.loops[f];
        let crowded = |corner: &usize| self.valence[face[*corner]] > CROWDED;
        let first = path.first().map(|corner| *corner as usize).filter(|corner| *corner < face.len());
        let most = || (0..face.len()).filter(crowded).max_by_key(|corner| self.valence[face[*corner]]);
        match first.filter(crowded).or_else(most) {
            Some(corner) if path[..level].iter().all(|child| *child as usize == corner) => {
                (Place::Vertex(face[corner], level), corner as u8)
            }
            _ => (Place::Face(f, path[..level].to_vec()), 0),
        }
    }

    /// The node down irregular face f's path made, if it isn't kept. Worked out from the nearest one kept above it, a
    /// level at a time (in a loop: a call a level ran out of its thread's stack some thousand levels down, by a corner of
    /// the smooth Darb torus whose nodes above had been let go)
    fn reach(&mut self, f: usize, path: &[u8], level: usize) -> Result<(), Stop> {
        let mut kept = level;
        loop {
            let (place, _) = self.place(f, path, kept);
            if self.nodes.contains_key(&place) {
                break;
            }
            if let Some(node) = self.old_nodes.remove(&place) {
                self.nodes.insert(place, node);
                break;
            }
            if kept == 0 {
                let node = self.root_node(&place, f);
                self.nodes.insert(place, Kept::Round(Box::new(node)));
                break;
            }
            kept -= 1;
        }
        for level in kept..level {
            let ((above, corner), (here, _)) = (self.place(f, path, level), self.place(f, path, level + 1));
            let found = match self.nodes.get_mut(&above).expect("the node above, kept or just made") {
                Kept::Round(node) => match here {
                    Place::Vertex(..) => node.toward_vertex().map(|node| Kept::Round(Box::new(node))),
                    Place::Face(..) => node
                        .child((f, corner), path[level])
                        .map(|(key, points, scale)| Kept::Piece(Piece { way: self.way(key), points, scale })),
                },
                Kept::Piece(_) => self.below(&above, path[level]).map(Kept::Piece),
            };
            let found = found.ok_or_else(|| cannot(f, &path[..=level]))?;
            if let Kept::Round(node) = &found {
                self.crowds_new += node.bytes();
                self.crowds_asked += 1;
            }
            self.nodes.insert(here, found);
        }
        Ok(())
    }

    /// The node at irregular face f's root: the faces within two rings of it, or of a crowded vertex's
    fn root_node(&self, place: &Place, f: usize) -> Node {
        let own = match place {
            Place::Face(..) => vec![((f, 0), f)],
            Place::Vertex(v, _) => {
                let faces = self.faces_of[*v].iter();
                let corners = |g: &usize| {
                    let g = *g;
                    (0..self.loops[g].len()).filter(move |k| self.loops[g][*k] == *v).map(move |k| ((g, k as u8), g))
                };
                faces.flat_map(corners).collect()
            }
        };
        let order = self.rings(&own.iter().map(|(_, g)| *g).collect::<Vec<_>>());
        Node::new(self.local(&order), &order, own)
    }

    /// The piece down irregular face f's path: under a root, or a node by a crowded vertex, a face of that one's split
    fn piece(&mut self, f: usize, path: &[u8]) -> Result<Found<'_>, Stop> {
        let above = path.len().saturating_sub(1);
        self.reach(f, path, above)?;
        let (mut place, corner) = self.place(f, path, above);
        if let Place::Vertex(v, _) = self.place(f, path, 0).0 {
            self.crowds.insert(v);
        }
        if matches!(self.nodes[&place], Kept::Piece(_)) {
            self.reach(f, path, path.len())?;
            place = self.place(f, path, path.len()).0;
        }
        match self.nodes.get_mut(&place).expect("the node, just reached") {
            Kept::Piece(piece) => Ok(Found::Piece(&self.ways[piece.way].shape, piece)),
            Kept::Round(node) => {
                let piece = node.pieces[&(f, corner)];
                let Some(child) = path.last() else { return Ok(Found::Round(&node.mesh, piece)) };
                let (finer, children) = node.split();
                Ok(Found::Round(finer, children[piece][*child as usize].ok_or_else(|| cannot(f, path))?))
            }
        }
    }

    /// What's at the node down face f's path: a regular piece's patch (its denominator and whole numbers), or a
    /// split, and (where no piece is one that no split makes regular) its corner that's an extraordinary vertex with the
    /// vertex's limit point
    #[allow(clippy::type_complexity)]
    pub fn at_node(
        &mut self,
        f: usize,
        path: &[u8],
    ) -> Result<(Option<(IBig, Vec<IBig>)>, Option<(usize, [RBig; 3])>), Stop> {
        let (rough, sides) = (self.rough(), self.loops[f].len());
        self.turn();
        let corner = |mesh: &LocalMesh<IBig>, t: usize| {
            let corner = mesh.loops[t].iter().enumerate().find(|(_, x)| !mesh.kind_regular(**x));
            corner.map(|(k, x)| (k, three(mesh.limit(*x))))
        };
        let (points, scale): (Vec<Vec<IBig>>, IBig) = match self.piece(f, path)? {
            Found::Round(mesh, t) => match mesh.control(t) {
                Some(control) => {
                    (control.iter().map(|c| c.of_whole(|x| &mesh.points[&x])).collect(), mesh.scale.clone())
                }
                None => return Ok((None, if rough { None } else { corner(mesh, t) })),
            },
            Found::Piece(shape, piece) => match &shape.control {
                Some(control) => {
                    (control.iter().map(|c| c.of_whole(|x| &piece.points[x])).collect(), piece.scale.clone())
                }
                None => return Ok((None, if rough { None } else { corner(&piece.mesh(shape), 0) })),
            },
        };
        Ok((Some(self.patch_ints(sides, &points, &scale)?), None))
    }

    /// The limit point of corner k of the node down face f's path, exactly
    pub fn corner(&mut self, f: usize, path: &[u8], k: usize) -> Result<[RBig; 3], Stop> {
        self.turn();
        let limit = |mesh: &LocalMesh<IBig>, t: usize| {
            let x = *mesh.loops[t].get(k).ok_or_else(|| Stop::Bad("a corner a face hasn't".into()))?;
            Ok(three(mesh.limit(x)))
        };
        match self.piece(f, path)? {
            Found::Round(mesh, t) => limit(mesh, t),
            Found::Piece(shape, piece) => limit(&piece.mesh(shape), 0),
        }
    }

    /// With more nodes of the exact trees than are kept, today's become the old ones and the old ones are let go:
    /// they were never let go, and a flight over the smooth Darb torus kept some 23 MB more of them a minute (the
    /// Mac's replays of the headset's soak of 20 December 2026: 120 MB at its 30th second, 225 MB at its 290th; the
    /// headset's lowest rose 13 MB a minute), each a mesh of whole numbers that grow a bit a level down. A node let
    /// go is worked out again from the nearest one kept above it, as it was the first time: in that replay 836 of
    /// 8,336 nodes were worked out again, the nodes' work 1,860 ms in all against 1,852 with every one kept.
    ///
    /// The old ones are freed on a thread of their own: 403 nodes' whole numbers took a builder 68 ms in the cloud, the
    /// frame's questions waiting for it (dives and climbs over the smooth Darb torus, once in 84 s, 25 December 2026).
    ///
    /// The crowded vertices asked about since the last turn keep theirs: each is a mesh of all the vertex's faces, 2 to
    /// 4 ms to work out again, and a climb by one asks for those a dive went down through long before (a frame of 97 ms by
    /// the pole of a sphere, 24 triangles about it, the user's flight of 1 January 2027). Past CROWDS_HELD every second
    /// level's alone, or fourth's, or as few as fit: a mesh grows with its depth, 440 levels of them took 124 MB more, and
    /// with as much new there's a turn too, however few they are.
    fn turn(&mut self) {
        if self.nodes.len() > self.exact_kept + self.held || self.crowds_new > self.crowds_held {
            let mut old = std::mem::replace(&mut self.old_nodes, std::mem::take(&mut self.nodes));
            let crowds = std::mem::take(&mut self.crowds);
            let of = |(place, node): (&Place, &Kept)| match (place, node) {
                (Place::Vertex(v, level), Kept::Round(node)) if crowds.contains(v) => Some((*level, *v, node.bytes())),
                _ => None,
            };
            let theirs: Vec<_> = old.iter().chain(&self.old_nodes).filter_map(of).collect();
            let deepest = theirs.iter().map(|(level, ..)| *level).max().unwrap_or(0);
            let bytes = |every: usize| -> usize {
                theirs.iter().filter(|(level, ..)| level % every == 0).map(|(.., bytes)| bytes).sum()
            };
            let every = (0..usize::BITS).map(|k| 1 << k).take_while(|every| *every <= 2 * deepest.max(1));
            if let Some(every) = every.into_iter().find(|every| bytes(*every) <= self.crowds_held) {
                for (level, v, _) in theirs.iter().filter(|(level, ..)| level % every == 0) {
                    let place = Place::Vertex(*v, *level);
                    if let Some(node) = self.old_nodes.remove(&place).or_else(|| old.remove(&place)) {
                        self.nodes.insert(place, node);
                    }
                }
            }
            self.held = self.nodes.len();
            self.crowds_new = 0;
            if !old.is_empty() {
                // (no thread to be had: freed here)
                let freeing = std::thread::Builder::new().name("er nodes let go".into());
                crate::threads::let_go(freeing.spawn(move || drop(old)));
            }
        }
    }

    /// The next node to work out straight down toward face f's corner k till the one so many levels down is kept with its
    /// split (what the nodes under it are faces of): the nearest kept above it, its own split then made, and the node
    /// under it. None once that's so, or if it isn't a crowded vertex. It's worked out without the supplier
    /// ([`Downward::work_out`]), and then kept ([`Supplier::keep`]): the frame's own questions needn't wait for it.
    pub fn next_toward(&mut self, f: usize, k: usize, level: usize) -> Option<Downward> {
        self.turn();
        let vertex = self.loops.get(f).filter(|_| self.controls[f].is_none()).and_then(|face| face.get(k).copied());
        let vertex = vertex.filter(|v| self.valence[*v] > CROWDED)?;
        self.crowds.insert(vertex);
        let has = |level: &usize| {
            let place = Place::Vertex(vertex, *level);
            self.nodes.contains_key(&place) || self.old_nodes.contains_key(&place)
        };
        let above = (0..=level).rev().find(has).unwrap_or(0);
        // (by a path that goes on toward the corner: a face's root alone may be another of its corners')
        self.reach(f, &vec![k as u8; above + 1], above).ok()?;
        let Some(Kept::Round(node)) = self.nodes.get(&Place::Vertex(vertex, above)) else { return None };
        let left = above < level || node.split.is_none();
        left.then(|| Downward { vertex, level: above, node: node.clone(), next: None })
    }

    /// The next node to work out straight down toward a crowded vertex for what the chart's trees asked for
    /// ([`Supplier::next_toward`]): that's a face of the split of the last one its path goes straight down to
    pub fn next_for(&mut self, need: &Need) -> Option<Downward> {
        let (Need::Node(f, path) | Need::Corner(f, path, _)) = need else { return None };
        let k = *path.first()?;
        let straight = path.iter().take_while(|child| **child == k).count();
        self.next_toward(*f, k as usize, straight.min(path.len() - 1))
    }

    /// A node worked out straight down toward a crowded vertex, kept with the others
    pub fn keep(&mut self, found: Downward) {
        let Downward { vertex, level, node, next } = found;
        let place = Place::Vertex(vertex, level);
        let kept = self.nodes.get_mut(&place).or_else(|| self.old_nodes.get_mut(&place));
        if let Some(Kept::Round(kept)) = kept
            && kept.split.is_none()
        {
            kept.split = node.split;
        }
        let under = Place::Vertex(vertex, level + 1);
        if let Some(next) = next
            && !self.nodes.contains_key(&under)
            && !self.old_nodes.contains_key(&under)
        {
            self.crowds_new += next.bytes();
            self.nodes.insert(under, Kept::Round(next));
        }
    }

    /// What the chart's trees asked for, given
    pub fn give(&mut self, chart: &Smooth, need: &Need) -> Result<(), Stop> {
        match need {
            Need::Root(f) => {
                let (shape, points, regular) = self.root(*f, Some(chart))?;
                chart.set_root(*f, shape, points, regular)
            }
            Need::Child(shape, child) => {
                let found = self.child(*shape, *child, Some(chart))?;
                chart.set_child(*shape, *child, found)
            }
            Need::Limits(shape) => chart.set_limits(*shape, self.limits(*shape)?),
            Need::Patch(f) => {
                let (d, c) = self.patch(*f)?;
                chart.set_patch(*f, d, c)
            }
            Need::Node(f, path) => {
                let (leaf, corner) = self.at_node(*f, path)?;
                chart.set_node(*f, path, leaf, corner)
            }
            Need::Corner(f, path, k) => {
                let point = self.corner(*f, path, *k)?;
                chart.set_corner(*f, path, *k, point)
            }
        }
    }

    /// What the chart's trees asked for, given with what they will likely ask for next ([`Supplier::give`] gives only
    /// what was asked): on a builder's thread, so that the frame's own questions find it there. Given ahead:
    ///
    /// - a float tree's root: every irregular face's float tree, all at once ([`Supplier::give_floats`]): what the
    ///   add-on's chart has once it has sampled its faces for the search's polynomials, which a host's chart is given
    ///   made;
    /// - a shape's child or limit masks: those of every irregular shape below it;
    /// - a node of an irregular face's exact tree: the splits under it down to twice its depth (and [`AHEAD_LEAST`]
    ///   levels at least), each split's four children: only a piece by an extraordinary vertex is a split, so that is
    ///   one chain of them a vertex, and a walk down 200 levels toward a point by one asks 7 times, not 200 (on a mesh
    ///   of quads and triangles every piece along a side between them is a split: there only what was asked).
    ///
    /// Each answer is the one [`Supplier::give`] makes when it's asked, to the bit: what a call never walks to costs
    /// the giving only.
    pub fn give_ahead(&mut self, chart: &Smooth, need: &Need) -> Result<(), Stop> {
        match need {
            Need::Root(_) => {
                self.give(chart, need)?;
                self.give_floats(chart)
            }
            Need::Child(shape, _) | Need::Limits(shape) => {
                self.give(chart, need)?;
                self.give_shapes(chart, vec![*shape])
            }
            Need::Node(..) => {
                if let Some(mut ahead) = self.give_ahead_from(chart, need)? {
                    while self.give_ahead_step(chart, &mut ahead) {}
                }
                Ok(())
            }
            _ => self.give(chart, need),
        }
    }

    /// [`Supplier::give_ahead`], with the nodes it gives ahead of an exact node left to give a split at a time
    /// ([`Supplier::give_ahead_step`]): what was asked is given now, and what's ahead of it handed back, so a host can
    /// let go of the supplier between the splits (a question of the frame's waited 37 ms behind a give ahead in the
    /// headset's soak of 20 December 2026; one split's making is under a millisecond there). None where there's
    /// nothing more ahead to give, or it was given all at once here (a root's, a shape's: given with the map).
    pub fn give_ahead_from(&mut self, chart: &Smooth, need: &Need) -> Result<Option<Ahead>, Stop> {
        match need {
            Need::Node(f, path) => {
                self.give(chart, need)?;
                // (by a side between a quad and a triangle every piece is a split: there only what was asked)
                Ok((!self.rough()).then(|| Ahead {
                    deepest: (2 * path.len()).max(path.len() + AHEAD_LEAST),
                    splits: vec![(*f, path.clone())],
                }))
            }
            _ => self.give_ahead(chart, need).map(|_| None),
        }
    }

    /// The next split of a give ahead given: its four children, each worked out unless the chart has it already;
    /// false once none is left. Each split of face f's exact tree under the node asked for, down to twice its depth
    /// ([`AHEAD_LEAST`] levels at least). What can't be worked out is left for a walk to ask for, if one ever does
    /// (and hear why then).
    pub fn give_ahead_step(&mut self, chart: &Smooth, ahead: &mut Ahead) -> bool {
        while let Some((f, at)) = ahead.splits.pop() {
            if at.len() >= ahead.deepest || chart.exact_split(f, &at) != Some(true) {
                continue;
            }
            for c in 0..4u8 {
                let mut down = at.clone();
                down.push(c);
                if chart.exact_split(f, &down).is_none() {
                    let Ok((leaf, corner)) = self.at_node(f, &down) else { continue };
                    if chart.set_node(f, &down, leaf, corner).is_err() {
                        continue;
                    }
                }
                ahead.splits.push((f, down));
            }
            return !ahead.splits.is_empty();
        }
        false
    }

    /// Every irregular face's float tree as deep as a walk goes, given at once: each one's root, and from the roots'
    /// shapes on, every irregular shape's children and limit masks ([`Supplier::give_shapes`]): on the smooth Darb-i
    /// Imam torus 1,976 roots and 5,101 shapes in a second, the smooth Penrose monkey's in 40 ms. A host gives them
    /// where it makes the chart, so that no call of its asks for them one at a time. A face whose root can't be worked
    /// out is left for a walk to ask for, if one ever does (and hear why then).
    pub fn give_floats(&mut self, chart: &Smooth) -> Result<(), Stop> {
        let mut shapes = Vec::new();
        for f in 0..self.loops.len() {
            if self.controls[f].is_some() {
                continue;
            }
            if let Some(shape) = chart.root_shape(f) {
                shapes.push(shape);
                continue;
            }
            let Ok((shape, points, regular)) = self.root(f, Some(chart)) else { continue };
            chart.set_root(f, shape, points, regular)?;
            shapes.push(shape);
        }
        self.give_shapes(chart, shapes)
    }

    /// The shapes below these given: every irregular one's children and its limit masks, down to the shapes that
    /// are regular (a leaf: no walk asks for anything below one). An irregular piece's children by an extraordinary
    /// vertex are that vertex's own pattern a level or two down, so the shapes come to an end; MOST_SHAPE_LEVELS
    /// levels down at most, past the deepest a float walk goes.
    ///
    /// Each level's splits and masks are worked out side by side first (side_by_side(): nearly all of the time), then
    /// numbered and given one after another, so the shapes' numbers are the same however many threads there were.
    fn give_shapes(&mut self, chart: &Smooth, mut level: Vec<usize>) -> Result<(), Stop> {
        let mut seen: std::collections::HashSet<usize> = level.iter().copied().collect();
        for _ in 0..MOST_SHAPE_LEVELS {
            if level.is_empty() {
                break;
            }
            // (each once: many faces' roots are one shape)
            let mut once = std::collections::HashSet::new();
            level.retain(|shape| self.shapes[*shape].control.is_none() && once.insert(*shape));
            let mut worked = side_by_side(&level, |&shape| {
                let of = &self.shapes[shape];
                let children = (!self.children.contains_key(&shape)).then(|| children_of(of));
                let limits = (!chart.has_limits(shape)).then(|| self.limits(shape));
                (children, limits)
            })
            .into_iter();
            let mut next = Vec::new();
            for shape in level {
                let (children, limits) = worked.next().expect("an answer a shape");
                if let Some(children) = children {
                    self.children.insert(shape, children);
                }
                if let Some(limits) = limits {
                    chart.set_limits(shape, limits?)?;
                }
                for c in 0..4 {
                    let child = match chart.child_given(shape, c) {
                        Some(given) => given,
                        None => {
                            let found = self.child(shape, c, Some(chart))?;
                            let to = found.as_ref().map(|(to, _)| *to);
                            chart.set_child(shape, c, found)?;
                            to
                        }
                    };
                    if let Some(to) = child.filter(|to| seen.insert(*to)) {
                        next.push(to);
                    }
                }
            }
            level = next;
        }
        Ok(())
    }
}

/// A give ahead's splits still to give, the faces' exact trees under the nodes asked for (each its face, the path:
/// [`Supplier::give_ahead_from`])
pub struct Ahead {
    deepest: usize,
    splits: Vec<(usize, Vec<u8>)>,
}

/// A node straight down toward a crowded vertex and the next one under it, worked out from it
/// ([`Supplier::next_toward`])
pub struct Downward {
    vertex: usize,
    level: usize,
    node: Box<Node>,
    next: Option<Box<Node>>,
}

impl Downward {
    /// The next node worked out; false where it can't be
    pub fn work_out(&mut self) -> bool {
        self.next = self.node.toward_vertex().map(Box::new);
        self.next.is_some()
    }
}

/// How many nodes of the faces' exact trees are kept before those not used since the last time there were as many
/// are let go (Supplier::turn()): some 20 MB of them 40 levels down (points alone; as meshes, each with its split, 512
/// were 30 MB). A flight asks for new ones nearly every time (the chart keeps its answers, and asks for those further
/// down): 7,736 in 300 s of the headset's soak of 20 December 2026 replayed on the Mac, 500 a time for every 500 asked.
const EXACT_NODES_KEPT: usize = 2048;
/// How much of the crowded vertices' nodes asked for lately is held on to past that, and how much new there is at most
/// before those not asked for are let go (bytes, about)
const CROWDS_HELD: usize = 48 << 20;
/// How many levels of a face's exact tree are given ahead of the node a walk asked for, at least
const AHEAD_LEAST: usize = 4;
/// How many levels of shapes below the roots' are given ahead at most: past the deepest a float walk goes (60)
const MOST_SHAPE_LEVELS: usize = 64;

/// How far off an extraordinary corner a normal is taken, as a share of the face: at a corner of fewer faces than
/// regular (or on a rim), where the derivatives go to 0; and at one of more, where they grow and the faces' normals
/// close in slowly
const CORNER_NUDGE: f64 = 1.0 / 1024.0;
const CROWDED_NUDGE: f64 = 1.0 / 16_777_216.0;

/// The corners of the face of n corners beyond a side, its own side j, that are the side's end, its start, and the
/// start's other neighbor there. (Two faces wound alike go along the side they share opposite ways.)
pub(crate) fn beyond_corners(j: usize, n: usize, against: bool) -> [usize; 3] {
    if against { [(j + 1) % n, j, (j + n - 1) % n] } else { [j, (j + 1) % n, (j + 2) % n] }
}

/// The affine map from a face's parameters to those of the face beyond its side k (corners p, in its loop's order),
/// whose side j that is (its corners g; `against`: wound the other way than the first, [`Sides::against`]): (L, a
/// 2 x 2; t), q = L p + t. The two joined as the regular lattice joins them: a quad's neighbor the square beside it, a
/// triangle's the triangle completing a parallelogram.
pub fn side_map(
    p: &[(f64, f64)],
    k: usize,
    g: &[(f64, f64)],
    (j, against): (usize, bool),
) -> ([[f64; 2]; 2], [f64; 2]) {
    let (m, n) = (p.len(), g.len());
    let (a, b) = (p[k], p[(k + 1) % m]);
    let out = if m == 4 {
        let before = p[(k + m - 1) % m];
        (a.0 - before.0, a.1 - before.1)
    } else {
        let across = p[(k + 2) % m];
        ((a.0 + b.0) * 0.5 - across.0, (a.1 + b.1) * 0.5 - across.1)
    };
    let far = if n == 4 { (a.0 + out.0, a.1 + out.1) } else { ((a.0 + b.0) * 0.5 + out.0, (a.1 + b.1) * 0.5 + out.1) };
    // Columns: the side back (a - b) and out to the far corner (far - b), here; their images there
    let (f00, f10, f01, f11) = (a.0 - b.0, a.1 - b.1, far.0 - b.0, far.1 - b.1);
    let [g0, g1, g2] = beyond_corners(j, n, against).map(|c| g[c]);
    let (h00, h10, h01, h11) = (g1.0 - g0.0, g1.1 - g0.1, g2.0 - g0.0, g2.1 - g0.1);
    let det = f00 * f11 - f01 * f10;
    let (i00, i01, i10, i11) = (f11 / det, -f01 / det, -f10 / det, f00 / det);
    let l = [[h00 * i00 + h01 * i10, h00 * i01 + h01 * i11], [h10 * i00 + h11 * i10, h10 * i01 + h11 * i11]];
    let t = [g0.0 - l[0][0] * b.0 - l[0][1] * b.1, g0.1 - l[1][0] * b.0 - l[1][1] * b.1];
    (l, t)
}

impl Supplier {
    /// The mesh's smooth chart, for points in floats and exactly: every face's kind, the regular ones' patches, the
    /// sides' table, the scheme's patch and where normals are taken by extraordinary corners; its trees empty, what
    /// they ask for given as they ask (give())
    pub fn chart(&self) -> Result<Smooth, Stop> {
        let faces = self.loops.len();
        let n = self.order;
        let kinds: Vec<Kind> =
            self.loops.iter().map(|l| if l.len() == 4 { Kind::Quad } else { Kind::Triangle }).collect();
        // Each scheme's patch in floats, grown to the chart's order with zeros
        let floats = |patch: &SchemePatch, own: usize| -> Patch {
            let (m, d, controls) = patch;
            let mut grown = vec![0.0; n * n * controls];
            for a in 0..own {
                for b in 0..own {
                    for i in 0..*controls {
                        grown[(a * n + b) * controls + i] = m[(a * own + b) * controls + i].to_f64().value();
                    }
                }
            }
            Patch { m: grown, d: d.to_f64().value(), controls: *controls }
        };
        let quad = self.quad.as_ref().map(|p| floats(p, 4));
        let triangle = self.triangle.as_ref().map(|p| floats(p, 5));
        // A regular face's coefficients of u^a v^b
        let mut patches = vec![0.0; faces * n * n * 3];
        for (f, control) in self.controls.iter().enumerate() {
            let Some(control) = control else { continue };
            let Some(scheme) = (if kinds[f] == Kind::Quad { quad.as_ref() } else { triangle.as_ref() }) else {
                continue;
            };
            let points: Vec<V3> = control.iter().map(|c| c.of(&self.positions)).collect();
            for cell in 0..n * n {
                for k in 0..3 {
                    patches[(f * n * n + cell) * 3 + k] = (0..scheme.controls)
                        .map(|i| scheme.m[cell * scheme.controls + i] / scheme.d * points[i][k])
                        .sum();
                }
            }
        }
        // Each face's sides as half-planes of its parameters, the face beyond each, which side of its that is, and
        // the map to its parameters
        let edge = |a: usize, b: usize| (a.min(b), a.max(b));
        let mut place: HashMap<(usize, usize), Vec<(usize, usize)>> = HashMap::new();
        for (f, face) in self.loops.iter().enumerate() {
            for k in 0..face.len() {
                place.entry(edge(face[k], face[(k + 1) % face.len()])).or_default().push((f, k));
            }
        }
        let mut sides = Sides {
            normal: vec![[[0.0; 2]; 4]; faces],
            point: vec![[[0.0; 2]; 4]; faces],
            beyond: vec![[-1; 4]; faces],
            map: vec![[[[0.0; 3]; 2]; 4]; faces],
            beyond_side: vec![[-1; 4]; faces],
        };
        for (f, face) in self.loops.iter().enumerate() {
            let (corners, m) = (kinds[f].corners(), face.len());
            for k in 0..m {
                let (a, b) = (corners[k], corners[(k + 1) % m]);
                sides.normal[f][k] = [b.1 - a.1, a.0 - b.0];
                sides.point[f][k] = [a.0, a.1];
                let two = &place[&edge(face[k], face[(k + 1) % m])];
                let Some(&(g, j)) = two.iter().find(|side| **side != (f, k)) else { continue };
                // (a face turned inside out goes along the side the same way)
                let (l, t) = side_map(corners, k, kinds[g].corners(), (j, self.loops[g][j] == face[k]));
                (sides.beyond[f][k], sides.beyond_side[f][k]) = (g as i64, j as i64);
                sides.map[f][k] = [[l[0][0], l[0][1], t[0]], [l[1][0], l[1][1], t[1]]];
            }
        }
        let regular = self.controls.iter().map(|c| c.is_some()).collect();
        let mut chart = Smooth::new(n, self.border(), kinds.clone(), regular, patches, sides, quad, triangle)?;
        chart.rough = self.rough();
        // Where normals are taken by extraordinary corners: each face's corners' places (a triangle's last twice),
        // its middle, and how far off each corner (0: a regular one for its kind, among faces of its kind only)
        let rim: BTreeSet<usize> = self.boundary.iter().flat_map(|e| [e.0, e.1]).collect();
        let mut off = OffCorners::default();
        for (f, face) in self.loops.iter().enumerate() {
            let (corners, m) = (kinds[f].corners(), face.len());
            let regular_valence = if m == 4 { 4 } else { 6 };
            let middle = kinds[f].middle();
            let (mut corner, mut nudge, mut shrink) = ([[0.0; 2]; 4], [0.0; 4], [0.0; 4]);
            for k in 0..4 {
                let at = corners[k.min(m - 1)];
                corner[k] = [at.0, at.1];
            }
            for (k, x) in face.iter().enumerate() {
                let on_rim = rim.contains(x);
                let same_kind = self.faces_of[*x].iter().all(|g| self.loops[*g].len() == m);
                let as_many = if on_rim { regular_valence / 2 } else { regular_valence };
                nudge[k] = if self.valence[*x] == as_many && same_kind {
                    0.0
                } else if self.valence[*x] > regular_valence && !on_rim {
                    CROWDED_NUDGE
                } else {
                    CORNER_NUDGE
                };
                if nudge[k] > 0.0 && !on_rim && same_kind {
                    shrink[k] = shrink_by(self.valence[*x], m);
                }
            }
            off.corner.push(corner);
            off.middle.push([middle.0, middle.1]);
            off.nudge.push(nudge);
            off.shrink.push(shrink);
        }
        chart.off_corners = Some(off);
        Ok(chart)
    }
}

fn three(point: Vec<RBig>) -> [RBig; 3] {
    let mut point = point.into_iter();
    [point.next().unwrap_or(RBig::ZERO), point.next().unwrap_or(RBig::ZERO), point.next().unwrap_or(RBig::ZERO)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exact trees' nodes kept are bounded (they were all kept, a flight's whole, Supplier::turn()), and a node let
    /// go and worked out again gives what it gave the first time, to the bit: a cube (every corner of three faces, an
    /// extraordinary one, every face irregular), each face's chains toward each corner 24 levels down, asked of a
    /// supplier that keeps them all and of one that keeps 64, and asked again from the top after the turns.
    #[test]
    fn exact_nodes_kept_are_bounded_and_answer_the_same_once_worked_out_again() {
        let mut positions = Vec::new();
        for x in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                for z in [-1.0, 1.0] {
                    positions.push([x, y, z]);
                }
            }
        }
        let loops = vec![
            vec![0, 1, 3, 2],
            vec![4, 6, 7, 5],
            vec![0, 4, 5, 1],
            vec![2, 3, 7, 6],
            vec![0, 2, 6, 4],
            vec![1, 5, 7, 3],
        ];
        let mut all = Supplier::new(positions.clone(), loops.clone()).unwrap();
        all.exact_kept = usize::MAX;
        let mut few = Supplier::new(positions, loops).unwrap();
        few.exact_kept = 64;
        let mut questions = Vec::new();
        for f in 0..6 {
            for c in 0..4u8 {
                for depth in 0..24 {
                    questions.push((f, vec![c; depth]));
                }
            }
        }
        // (and again from the top: by then the first ones were let go)
        let again: Vec<_> = questions.iter().step_by(7).cloned().collect();
        let mut most = 0;
        for (f, path) in questions.iter().chain(&again) {
            let want =
                (all.at_node(*f, path).unwrap(), all.corner(*f, path, 0).unwrap(), all.corner(*f, path, 2).unwrap());
            let got =
                (few.at_node(*f, path).unwrap(), few.corner(*f, path, 0).unwrap(), few.corner(*f, path, 2).unwrap());
            assert_eq!(got, want, "face {f} down {path:?}");
            most = most.max(few.nodes.len() + few.old_nodes.len());
        }
        // (a call adds at most its path's nodes past the kept ones, one a level and the root)
        assert!(most <= 2 * (64 + 25), "{most} nodes kept");
        assert!(all.nodes.len() > 4 * 64, "the cube's chains ({}) are too few to turn the trees over", all.nodes.len());
        eprintln!("exact nodes: all {}, kept at most {most} of them", all.nodes.len());
    }

    /// The nodes straight down toward a crowded vertex, worked out ahead a level at a time, answer as those worked out
    /// when asked for. They're every one of them kept as long as one is asked for now and then, however many others are
    /// let go meanwhile; with no room for them all every second one is, or every fourth; and with nothing asked for
    /// none. Two points of 12 triangles each, a ring of 12 between them.
    #[test]
    fn nodes_toward_a_crowded_vertex_are_worked_out_ahead_and_kept_while_asked_for() {
        const LEVELS: usize = 24;
        let turn = |k: usize| (std::f64::consts::TAU * k as f64 / 12.0).sin_cos();
        let mut positions = vec![[0.0, 0.1, 1.5], [0.0, 0.0, -1.5]];
        positions.extend((0..12).map(|k| [turn(k).1, turn(k).0, 0.1 * (k % 3) as f64]));
        let at = |k: usize| 2 + k % 12;
        let loops: Vec<_> = (0..12).flat_map(|k| [vec![0, at(k), at(k + 1)], vec![1, at(k + 1), at(k)]]).collect();
        let mut asked = Supplier::new(positions.clone(), loops.clone()).unwrap();
        asked.exact_kept = usize::MAX;
        let mut ahead = Supplier::new(positions, loops).unwrap();
        ahead.exact_kept = 64;
        let node = |supplier: &Supplier, level: usize| {
            let place = Place::Vertex(0, level);
            match supplier.nodes.get(&place).or(supplier.old_nodes.get(&place)) {
                Some(Kept::Round(node)) => Some(node.bytes()),
                _ => None,
            }
        };
        let kept =
            |supplier: &Supplier| (0..=LEVELS).filter(|level| node(supplier, *level).is_some()).collect::<Vec<_>>();
        let all: Vec<_> = (0..=LEVELS).collect();
        let down = |ahead: &mut Supplier, level: usize| {
            let mut steps = 0;
            while let Some(mut next) = ahead.next_toward(0, 0, level) {
                assert!(next.work_out());
                ahead.keep(next);
                steps += 1;
            }
            steps
        };
        let last = LEVELS - 1;
        assert_eq!((down(&mut ahead, 9), down(&mut ahead, last), down(&mut ahead, last)), (10, LEVELS - 10, 0));
        assert_eq!(kept(&ahead), all);
        // (none by a corner of four faces)
        assert!(ahead.next_toward(0, 1, last).is_none());
        let mut same = |ahead: &mut Supplier, f: usize, path: &[u8]| {
            assert_eq!(ahead.at_node(f, path).unwrap(), asked.at_node(f, path).unwrap(), "face {f} down {path:?}");
        };
        for f in (0..24).step_by(2) {
            for depth in 0..=LEVELS {
                same(&mut ahead, f, &vec![0; depth]);
            }
        }
        assert_eq!((ahead.crowds_asked, kept(&ahead)), (0, all.clone()));
        // (down the ring's corners, each face's nodes its own)
        let others = || (0..24).flat_map(|f| (1..=LEVELS).map(move |depth| (f, vec![1; depth])));
        for (k, (f, path)) in others().enumerate() {
            same(&mut ahead, f, &path);
            assert_eq!(kept(&ahead), all, "after {k} others");
            let count = ahead.nodes.len() + ahead.old_nodes.len();
            assert!(count <= 2 * (64 + LEVELS + 1) + LEVELS + 1, "{count} nodes kept");
            if k % 30 == 0 {
                same(&mut ahead, 0, &[0]);
            }
        }
        assert_eq!(ahead.crowds_asked, 0);
        // (room for those of every fourth level, and not for every second's)
        ahead.crowds_held = (0..=LEVELS).step_by(4).filter_map(|level| node(&ahead, level)).sum::<usize>() * 3 / 2;
        for (k, (f, path)) in others().enumerate() {
            same(&mut ahead, f, &path);
            if k % 30 == 0 {
                same(&mut ahead, 0, &[0]);
            }
        }
        assert_eq!(kept(&ahead), (0..=LEVELS).step_by(4).collect::<Vec<_>>());
        // (what a tree asks for has the one whose split it's in worked out again, also where the next one is kept)
        for depth in 1..=LEVELS {
            let path = vec![0; depth];
            while let Some(mut next) = ahead.next_for(&Need::Node(0, path.clone())) {
                assert!(next.work_out());
                ahead.keep(next);
            }
            let asked_for = ahead.crowds_asked;
            same(&mut ahead, 0, &path);
            assert_eq!(ahead.crowds_asked, asked_for, "{depth} down worked out when asked for");
        }
        // (under the other point only: its faces' roots are that one's)
        for (f, path) in others().filter(|(f, _)| f % 2 == 1) {
            same(&mut ahead, f, &path);
        }
        assert!(kept(&ahead).is_empty(), "{:?} kept that nothing asks for", kept(&ahead));
    }

    /// A face with two crowded corners has a way down toward each: points 0 and 1 side by side with 12 triangles each, in
    /// a ring of 20, and the 20 of point 2 under it.
    #[test]
    fn a_face_goes_down_toward_each_of_two_crowded_corners() {
        const LEVELS: usize = 6;
        let turn = |k: usize| (std::f64::consts::TAU * k as f64 / 20.0).sin_cos();
        let mut positions = vec![[0.0, 0.4, 1.0], [0.0, -0.4, 1.0], [0.0, 0.0, -1.0]];
        positions.extend((0..20).map(|k| [turn(k).1, turn(k).0, 0.0]));
        let at = |k: usize| 3 + k % 20;
        let mut loops = vec![vec![1, at(0), 0], vec![0, at(10), 1]];
        loops.extend((0..20).map(|k| vec![k / 10, at(k), at(k + 1)]));
        loops.extend((0..20).map(|k| vec![2, at(k + 1), at(k)]));
        let mut ahead = Supplier::new(positions.clone(), loops.clone()).unwrap();
        for corner in [0, 2] {
            let mut steps = 0;
            while let Some(mut next) = ahead.next_toward(0, corner, LEVELS - 1) {
                assert!(next.work_out());
                ahead.keep(next);
                steps += 1;
            }
            assert_eq!(steps, LEVELS, "toward corner {corner}");
            let mut asked = Supplier::new(positions.clone(), loops.clone()).unwrap();
            let path = vec![corner as u8; LEVELS];
            assert_eq!(ahead.at_node(0, &path).unwrap(), asked.at_node(0, &path).unwrap());
            assert_eq!((ahead.crowds_asked, asked.crowds_asked), (0, LEVELS as u64 - 1));
        }
    }

    /// Every piece of the exact trees' first levels is the whole mesh's, split as often: its patch, or its corner's limit
    /// point, as fractions. Two points with 12 quads each, two with 12 triangles, and one with 9 of each: crowded
    /// vertices, whose nodes are one a level for all their faces, and beside them corners of three and of four; closed,
    /// and with some faces left out by one of the points. Below the roots a node's points are its shape's matrix times
    /// those above, in whole numbers told from floats; so too where they can't be told, and each is split as a mesh.
    #[test]
    fn exact_nodes_by_crowded_vertices_are_the_whole_meshs() {
        const LEVELS: usize = 3;
        // (a ring of 2 n points between them, up and down by turns under the quads, flat under the triangles)
        let body = |n: usize, quads: [bool; 2]| {
            let turn = |k: usize| (std::f64::consts::PI * k as f64 / n as f64).sin_cos();
            let height =
                |k: usize| if quads == [true; 2] { 0.4 * (-1.0f64).powi(k as i32) } else { 0.1 * (k % 3) as f64 };
            let mut positions = vec![[0.0, 0.1, 1.5], [0.0, 0.0, -1.5]];
            positions.extend((0..2 * n).map(|k| [turn(k).1, turn(k).0, height(k)]));
            let at = |k: usize| 2 + k % (2 * n);
            let mut loops = Vec::new();
            for (point, quads) in quads.into_iter().enumerate() {
                for k in 0..if quads { n } else { 2 * n } {
                    // (the lower ones a step on, the other way round)
                    let mut ring = if quads { vec![2 * k, 2 * k + 1, 2 * k + 2] } else { vec![k, k + 1] };
                    if point == 1 {
                        ring = ring.into_iter().rev().map(|k| k + 1).collect();
                    }
                    loops.push([point].into_iter().chain(ring.into_iter().map(at)).collect::<Vec<_>>());
                }
            }
            (positions, loops)
        };
        let kinds = [(12, [true, true]), (6, [false, false]), (9, [true, false])];
        let each = kinds.into_iter().flat_map(|(n, quads)| {
            [(0, WHOLE_UNDER), (0, 0), (3, WHOLE_UNDER), (3, 0)].map(|(open, under)| (n, quads, open, under))
        });
        for (n, quads, open, whole_under) in each {
            let (positions, mut loops) = body(n, quads);
            loops.truncate(loops.len() - open);
            let mut supplier = Supplier::new(positions, loops).unwrap();
            (supplier.exact_kept, supplier.whole_under) = (usize::MAX, whole_under);
            let mut whole = supplier.local(&(0..supplier.loops.len()).collect::<Vec<_>>());
            let irregular = (0..supplier.loops.len()).filter(|f| supplier.controls[*f].is_none());
            let mut pieces: Vec<_> = irregular.map(|f| (f, Vec::new(), f)).collect();
            let (mut leaves, mut points) = (0, 0);
            for level in 0..=LEVELS {
                let (finer, children) = whole.subdivide();
                let mut under = Vec::new();
                for (f, path, t) in &pieces {
                    let sides = supplier.loops[*f].len();
                    let (leaf, corner) = supplier.at_node(*f, path).unwrap();
                    let want = whole.control(*t).map(|control| {
                        let points: Vec<_> = control.iter().map(|c| c.of_whole(|x| &whole.points[&x])).collect();
                        supplier.patch_ints(sides, &points, &whole.scale).unwrap()
                    });
                    let fractions =
                        |(d, c): (IBig, Vec<IBig>)| c.into_iter().map(move |c| RBig::from(c) / RBig::from(d.clone()));
                    let said = format!("{n} {quads:?} less {open}: face {f} down {path:?}");
                    assert_eq!(leaf.is_some(), want.is_some(), "{said}");
                    if let (Some(leaf), Some(want)) = (leaf, want) {
                        assert!(fractions(leaf).eq(fractions(want)), "{said}: its patch");
                        leaves += 1;
                        continue;
                    }
                    for k in 0..sides {
                        let want = three(whole.limit(whole.loops[*t][k]));
                        assert_eq!(supplier.corner(*f, path, k).unwrap(), want, "{said}: its corner {k}");
                        assert!(corner.as_ref().is_none_or(|(of, point)| *of != k || *point == want), "{said}");
                        points += 1;
                    }
                    under.extend((0..4).map(|c| {
                        let down = path.iter().copied().chain([c as u8]).collect();
                        (*f, down, children[*t][c].unwrap())
                    }));
                }
                if level < LEVELS {
                    (whole, pieces) = (finer, under);
                }
            }
            // (one a level for each of the two)
            let crowded = supplier.nodes.keys().filter(|place| matches!(place, Place::Vertex(..))).count();
            assert_eq!(crowded, 2 * LEVELS, "{n} {quads:?} less {open}: the crowded vertices' nodes");
            assert!(leaves > 100 && points > 50, "{n} {quads:?} less {open}: {leaves} leaves, {points} corners");
        }
    }

    /// Down toward a point on the side between a quad and a triangle no piece is ever regular, and every one is told by its
    /// shape: 300 levels down there are no more shapes than some 20 down, and none is split as a mesh but the face itself
    #[test]
    fn a_side_between_quads_and_triangles_is_told_by_a_few_shapes() {
        // (a box with a pyramid for its top)
        let mut positions: Vec<V3> =
            (0..8).map(|c| [0, 1, 2].map(|a| if c >> a & 1 == 1 { 1.0 } else { -1.0 })).collect();
        positions.push([0.0, 0.0, 2.0]);
        let mut loops = vec![vec![0, 2, 3, 1], vec![0, 1, 5, 4], vec![2, 6, 7, 3], vec![0, 4, 6, 2], vec![1, 3, 7, 5]];
        let top = [4, 5, 7, 6];
        loops.extend((0..4).map(|k| vec![top[k], top[(k + 1) % 4], 8]));
        let mut supplier = Supplier::new(positions, loops).unwrap();
        supplier.exact_kept = usize::MAX;
        // (face 1's side from its third corner to its fourth is one of the top's: a third of the way along it)
        let mut ways = Vec::new();
        for depth in 1..=300 {
            let path: Vec<u8> = (0..depth).map(|level| 2 + (level % 2) as u8).collect();
            let (leaf, _) = supplier.at_node(1, &path).unwrap();
            assert!(leaf.is_none(), "a regular piece {depth} levels down");
            ways.push(supplier.ways.len());
        }
        assert_eq!(ways[19], ways[299], "shapes met 20 and 300 levels down");
        let meshes = supplier.nodes.values().filter(|node| matches!(node, Kept::Round(_))).count();
        assert_eq!(meshes, 1, "nodes kept as meshes");
    }

    /// A node asked for a long way under the nearest one kept is worked out in a loop, not a call a level (a corner's
    /// node a thousand levels down, its thread's stack 2 MB: a crash): 600 levels in a thread with 256 KB, on a cube
    #[test]
    fn a_node_far_under_the_kept_ones_takes_no_more_stack() {
        let positions = (0..8).map(|i| [(i >> 2 & 1) as f64, (i >> 1 & 1) as f64, (i & 1) as f64]).collect();
        let loops = vec![
            vec![0, 1, 3, 2],
            vec![4, 6, 7, 5],
            vec![0, 4, 5, 1],
            vec![2, 3, 7, 6],
            vec![0, 2, 6, 4],
            vec![1, 5, 7, 3],
        ];
        let mut supplier = Supplier::new(positions, loops).unwrap();
        let small = std::thread::Builder::new().stack_size(256 * 1024);
        let asked = small.spawn(move || {
            let (leaf, corner) = supplier.at_node(0, &[0; 600]).unwrap();
            assert!(leaf.is_none() && corner.is_some(), "the node at the cube's corner is a split");
        });
        asked.unwrap().join().unwrap();
    }

    /// Every shape given at once, worked out side by side (give_floats()), is the shape a walk's own asks are given one at
    /// a time: the same children, matrices and limit masks to the bit; and given twice over, the shapes keep their
    /// numbers. A cube whose corners are pulled about: every face irregular.
    #[test]
    fn shapes_given_at_once_are_those_given_one_at_a_time() {
        let positions: Vec<V3> = (0..8)
            .map(|i| {
                [(i >> 2 & 1) as f64 * 2.0 - 1.0, (i >> 1 & 1) as f64 * 2.0 - 1.0, (i & 1) as f64 + 0.25 * i as f64]
            })
            .collect();
        let loops = vec![
            vec![0, 1, 3, 2],
            vec![4, 6, 7, 5],
            vec![0, 4, 5, 1],
            vec![2, 3, 7, 6],
            vec![0, 2, 6, 4],
            vec![1, 5, 7, 3],
        ];
        let give = || {
            let mut supplier = Supplier::new(positions.clone(), loops.clone()).unwrap();
            let chart = supplier.chart().unwrap();
            supplier.give_floats(&chart).unwrap();
            (supplier, chart)
        };
        let (mut supplier, chart) = give();
        let keys = |s: &Supplier| s.shapes.iter().map(|shape| shape.key.clone()).collect::<Vec<_>>();
        let first = keys(&supplier);
        assert!(first.len() > 4, "{} shapes", first.len());
        supplier.give_floats(&chart).unwrap();
        assert_eq!(keys(&supplier), first, "given again, the shapes are numbered as they were");
        assert_eq!(keys(&give().0), first, "another run numbers them alike");
        for (number, shape) in supplier.shapes.iter().enumerate() {
            if shape.control.is_some() {
                assert!(!supplier.children.contains_key(&number), "a regular shape has nothing below it");
                continue;
            }
            assert!(chart.has_limits(number), "shape {number}'s limit masks given");
            let alone = children_of(shape);
            assert_eq!(supplier.children[&number], alone, "shape {number}'s children");
            for (c, child) in alone.iter().enumerate() {
                let given = chart.child_given(number, c).expect("the child given");
                assert_eq!(given.map(|to| &supplier.shapes[to].key), child.as_ref().map(|(key, ..)| key));
            }
        }
    }
}
