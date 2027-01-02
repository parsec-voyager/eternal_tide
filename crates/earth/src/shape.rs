//! A closed shape without holes with the whole Earth wrapped onto it, every angle kept ([`crate::geo::Globe::Shape`]): a
//! monkey, a rabbit, whatever a mesh can be. A conformal map leaves one thing free, the scale, and it's what differs from
//! place to place: the ground of an ear may be blown up twenty times, a crease's squeezed to half. Everything over the
//! ground goes by the same scale (mountains, buildings, the air), so near enough to it any place looks as it does on
//! Earth, only bigger or smaller.
//!
//! The map is worked out once, when the shape's file is made (tools/wrap_shape.py), and read here as a fine mesh: for each
//! of its points the way there from the Earth's center (its latitude and longitude), its place on the shape, the way up,
//! and the scale. Between them it's straight. On a shape with sharp edges the mesh's own edges run along them, so the
//! ground folds exactly there; within CREASE_BAND of a cell of an edge the way up leans from one face's to the other's,
//! so what's at one height on both faces meets over the edge.
//!
//! The file also has the field the air's drawn from (a host's sky, [`Shape::field`]): how far a point is from the shape,
//! and the scale of the ground nearest it.
//!
//! A shape can be inside out ([`Shape::inside_out`]): its triangles, and the way up, face in, the ground is on the inside of
//! it and the drone flies in the hollow (tools/inverted_earth.py's Earth). Nothing here asks which it is but what one part
//! hides of another (in a hollow nothing's looked for), and where a point is over that Earth ([`Shape::near`]): by the way
//! from its middle, as the nearest triangle takes long to tell from there.

use crate::content::BEND_SHARE;
use crate::geo::{HIGHEST, LOWEST, V3, across, add, cross, dot, length, sub, times, unit};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// The share of a cell beside a sharp edge over which the way up turns from one face's to the other's
const CREASE_BAND: f64 = 0.05;
/// A tree's leaf's triangles
const LEAF: usize = 4;

/// A part of the Earth whose furthest place is more than some 78 degrees off its middle (the cosine) has the whole shape's
/// box: about its middle's way up there may be none
const WIDEST: f64 = 0.2;
/// Ways further apart than this (radians) miss what a shape does between them, and than FEW, how big the ground gets there
const APART: f64 = 0.005;
const FEW: f64 = 0.12;
/// How many points of a shape have a ball inside it looked for (Shape::inner_balls()), and the smallest that's kept, meters
const BALLS: usize = 1500;
const SMALLEST_BALL: f64 = 2.0e4;
/// How big a ball has to look to hide tiles (its half angle's sine)
const LEAST_HIDER: f64 = 0.1;
/// The Earth turned inside out (tools/inverted_earth.py): each way from its center mirrored, or back, so that from the
/// hollow it isn't
const MIRRORED: fn(V3) -> V3 = |[x, y, z]| [y, x, z];

/// The shapes read this run, by file: a map flown again has its shape already, and a Globe that's on one can be copied
/// about as any other
static READ: Mutex<Option<HashMap<String, &'static Shape>>> = Mutex::new(None);

pub struct Shape {
    /// The way from the Earth's center to each point's place there (unit)
    ways: Vec<V3>,
    /// ... its place on the shape (meters from the shape's middle), the way up there, the natural logarithm of the scale,
    /// and whether it's on a sharp edge
    places: Vec<V3>,
    ups: Vec<[f32; 3]>,
    logs: Vec<f32>,
    creased: Vec<bool>,
    triangles: Vec<[u32; 3]>,
    /// Whether the shape has sharp edges at all
    folded: bool,
    /// Whether its ground is on its inside: its triangles face in
    pub inside_out: bool,
    /// Whether it's the Earth's own ball inside out, each place MIRRORED's: near() is then told by the way from its middle
    hollow_ball: bool,
    by_way: Tree,
    by_place: Tree,
    /// The sphere around it
    pub center: V3,
    pub radius: f64,
    pub field: Field,
    /// Balls inside it (inner_balls()), once they're found
    balls: OnceLock<Vec<(V3, f64)>>,
}

/// The air's field: sizes along x, y and z, where its first voxel is and how far apart they are (meters), and each
/// voxel's two half floats (x fastest): its distance from the shape (km, negative inside), and the scale's base-2
/// logarithm
pub struct Field {
    pub sizes: [usize; 3],
    pub from: V3,
    pub step: f64,
    pub halves: Vec<u8>,
}

/// The ground under a place of the Earth: where it is on the shape, the way up (longer than a unit beside a sharp edge),
/// and the scale
#[derive(Debug, Clone, Copy)]
pub struct Spot {
    pub place: V3,
    pub up: V3,
    pub scale: f64,
}

/// A point against the shape: the nearest of the shape to it, the way up there (unit), its height (meters, negative
/// inside), the scale of the ground there, and the way from the Earth's center to it there (unit: where on Earth it is)
#[derive(Debug, Clone, Copy)]
pub struct Near {
    pub place: V3,
    pub way: V3,
    pub up: V3,
    pub height: f64,
    pub scale: f64,
}

/// What balls inside a shape hide from a camera (Shape::shadows()), as the planet hides what's past the horizon. Behind
/// one ball: within the cone round it from the camera, and past the plane its outline is in
pub struct Shadows {
    rows: Vec<Hiders>,
    margin: f32,
}

/// So many balls, the numbers of each kind side by side: a processor takes several at once, and some hundred boxes are
/// tried a selection, each with all the balls there are
const ABREAST: usize = 32;

/// The way to each one's center from the camera, how far off its outline's plane is that way, and its cone's half angle's
/// sine and cosine (a ball that isn't there: a plane further off than anything)
struct Hiders {
    x: [f32; ABREAST],
    y: [f32; ABREAST],
    z: [f32; ABREAST],
    from: [f32; ABREAST],
    sin: [f32; ABREAST],
    cos: [f32; ABREAST],
}

impl Hiders {
    /// Which of the balls a point (from the camera) is at least so deep behind (meters, not negative)
    fn over(&self, p: [f32; 3], least: f32) -> [bool; ABREAST] {
        let square = p[0] * p[0] + p[1] * p[1] + p[2] * p[2];
        let mut deep = [false; ABREAST];
        for (i, deep) in deep.iter_mut().enumerate() {
            // Past the plane by that much, and as far from the cone's side: along it to the ball, off that line
            let along = p[0] * self.x[i] + p[1] * self.y[i] + p[2] * self.z[i];
            let room = along * self.sin[i] - least;
            let off = (square - along * along) * self.cos[i] * self.cos[i];
            *deep = (along - self.from[i] >= least) & (room >= 0.0) & (room * room >= off);
        }
        deep
    }
}

impl Shadows {
    /// Whether a box (its center from the camera, unit axes, half lengths) is hidden, all of it behind one ball
    pub fn hide(&self, c: V3, axes: &[V3; 3], halves: &V3) -> bool {
        // (behind one there are no dents: a box is if its corners are, and then its center is deeper by its least half)
        let least = halves[0].min(halves[1]).min(halves[2]) as f32 + self.margin;
        let corners = [0, 1, 2, 3, 4, 5, 6, 7].map(|corner| {
            let side = |a: usize| if corner >> a & 1 == 1 { halves[a] } else { -halves[a] };
            (0..3).fold(c, |p, a| add(p, times(axes[a], side(a)))).map(|x| x as f32)
        });
        let c = c.map(|x| x as f32);
        self.rows.iter().any(|row| {
            let mut left = row.over(c, least);
            for corner in corners {
                if !left.contains(&true) {
                    return false;
                }
                let deep = row.over(corner, self.margin);
                for (left, deep) in left.iter_mut().zip(deep) {
                    *left &= deep;
                }
            }
            left.contains(&true)
        })
    }
}

impl PartialEq for Shape {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Shape {}

impl std::fmt::Debug for Shape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a shape of {} triangles{}", self.triangles.len(), if self.inside_out { ", inside out" } else { "" })
    }
}

/// Boxes around boxes around triangles: a node's least and most corner, and its children's first (its triangles', in
/// `order`, with how many there are)
struct Tree {
    nodes: Vec<Node>,
    order: Vec<u32>,
}

struct Node {
    low: [f64; 3],
    high: [f64; 3],
    first: u32,
    count: u32,
}

impl Tree {
    fn new(boxes: &[(V3, V3)]) -> Tree {
        let mut tree = Tree { nodes: Vec::new(), order: (0..boxes.len() as u32).collect() };
        tree.nodes.push(Node { low: [0.0; 3], high: [0.0; 3], first: 0, count: 0 });
        let mut waiting = vec![(0usize, 0usize, boxes.len())];
        while let Some((node, from, to)) = waiting.pop() {
            let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for t in &tree.order[from..to] {
                let (a, b) = boxes[*t as usize];
                for k in 0..3 {
                    low[k] = low[k].min(a[k]);
                    high[k] = high[k].max(b[k]);
                }
            }
            tree.nodes[node].low = low;
            tree.nodes[node].high = high;
            if to - from <= LEAF {
                tree.nodes[node].first = from as u32;
                tree.nodes[node].count = (to - from) as u32;
                continue;
            }
            let size = sub(high, low);
            let axis = (0..3).max_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(0);
            let middle = (from + to) / 2;
            tree.order[from..to].select_nth_unstable_by(middle - from, |a, b| {
                let at = |t: u32| boxes[t as usize].0[axis] + boxes[t as usize].1[axis];
                at(*a).total_cmp(&at(*b))
            });
            let first = tree.nodes.len();
            for _ in 0..2 {
                tree.nodes.push(Node { low: [0.0; 3], high: [0.0; 3], first: 0, count: 0 });
            }
            tree.nodes[node].first = first as u32;
            waiting.push((first, from, middle));
            waiting.push((first + 1, middle, to));
        }
        tree
    }
}

impl Node {
    /// How far a point is outside the box, squared
    fn outside(&self, p: V3) -> f64 {
        (0..3).map(|k| (self.low[k] - p[k]).max(p[k] - self.high[k]).max(0.0).powi(2)).sum()
    }
}

/// The nearest point of a triangle to p, as its corners' weights (Ericson's Real-Time Collision Detection, 5.1.5)
fn nearest_weights(p: V3, a: V3, b: V3, c: V3) -> [f64; 3] {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return [1.0 - v, v, 0.0];
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return [1.0 - w, 0.0, w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [0.0, 1.0 - w, w];
    }
    let whole = va + vb + vc;
    let (v, w) = (vb / whole, vc / whole);
    [1.0 - v - w, v, w]
}

/// A shape's file read from its front
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let (a, b) = self.0.split_at_checked(count).ok_or("a shape's file cut short")?;
        self.0 = b;
        Ok(a)
    }

    fn whole(&mut self) -> Result<usize, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap_or_default()) as usize)
    }

    fn doubles<const N: usize>(&mut self, count: usize) -> Result<Vec<[f64; N]>, String> {
        let bytes = self.take(count * N * 8)?;
        let all: Vec<f64> = bytes.as_chunks::<8>().0.iter().map(|b| f64::from_le_bytes(*b)).collect();
        Ok(all.as_chunks::<N>().0.to_vec())
    }

    fn floats<const N: usize>(&mut self, count: usize) -> Result<Vec<[f32; N]>, String> {
        let bytes = self.take(count * N * 4)?;
        let all: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        Ok(all.as_chunks::<N>().0.to_vec())
    }
}

impl Shape {
    /// The shape in a file tools/wrap_shape.py wrote: read once a run
    pub fn at_path(path: &str) -> Result<&'static Shape, String> {
        let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
        let known = read.get_or_insert_with(HashMap::new);
        if let Some(shape) = known.get(path) {
            return Ok(shape);
        }
        let bytes = std::fs::read(Path::new(path)).map_err(|e| format!("{path}: {e}"))?;
        let shape: &'static Shape = Box::leak(Box::new(Shape::read(&bytes).map_err(|e| format!("{path}: {e}"))?));
        // (meanwhile nothing is hidden)
        let looking = std::thread::Builder::new().name("shape-balls".into()).spawn(|| {
            shape.inner_balls();
        });
        crate::threads::let_go(looking);
        known.insert(path.to_string(), shape);
        Ok(shape)
    }

    /// A shape's file: "ETSHAPE1", how many points and triangles, whether it has sharp edges, nothing; the field's sizes,
    /// first voxel and step; then the points' ways, places, ups, scales and sharp edges, the triangles, the field
    pub fn read(bytes: &[u8]) -> Result<Shape, String> {
        let mut file = Reader(bytes);
        if file.take(8)? != b"ETSHAPE1" {
            return Err("not a wrapped shape".into());
        }
        let (points, faces, folded, _) = (file.whole()?, file.whole()?, file.whole()? == 1, file.whole()?);
        let sizes = [file.whole()?, file.whole()?, file.whole()?];
        let grid = file.doubles::<4>(1)?[0];
        let ways = file.doubles::<3>(points)?;
        let places = file.doubles::<3>(points)?;
        let ups = file.floats::<3>(points)?;
        let logs: Vec<f32> = file.floats::<1>(points)?.iter().map(|s| s[0].ln()).collect();
        let creased = file.take(points)?.iter().map(|b| *b != 0).collect();
        let triangles: Vec<[u32; 3]> = file.floats::<3>(faces)?.iter().map(|t| t.map(f32::to_bits)).collect();
        if triangles.is_empty() || triangles.iter().flatten().any(|i| *i as usize >= points) {
            return Err("no triangles, or one's corner past the points".into());
        }
        let halves = file.take(sizes[0] * sizes[1] * sizes[2] * 4)?.to_vec();
        let field = Field { sizes, from: [grid[0], grid[1], grid[2]], step: grid[3], halves };
        Ok(Shape::new(ways, places, ups, logs, creased, triangles, folded, field))
    }

    #[allow(clippy::too_many_arguments)]
    fn new(
        ways: Vec<V3>,
        places: Vec<V3>,
        ups: Vec<[f32; 3]>,
        logs: Vec<f32>,
        creased: Vec<bool>,
        triangles: Vec<[u32; 3]>,
        folded: bool,
        field: Field,
    ) -> Shape {
        let around = |points: &[V3], room: &dyn Fn(f64) -> f64| -> Vec<(V3, V3)> {
            triangles
                .iter()
                .map(|t| {
                    let c = t.map(|i| points[i as usize]);
                    let long = (0..3).map(|k| length(sub(c[k], c[(k + 1) % 3]))).fold(0.0, f64::max);
                    let least = [0, 1, 2].map(|k| c[0][k].min(c[1][k]).min(c[2][k]) - room(long));
                    let most = [0, 1, 2].map(|k| c[0][k].max(c[1][k]).max(c[2][k]) + room(long));
                    (least, most)
                })
                .collect()
        };
        // (a triangle of ways is flat, under the sphere: a way through it meets the sphere up to its sag outside its box)
        let by_way = Tree::new(&around(&ways, &|long| 0.2 * long * long + 1e-12));
        let by_place = Tree::new(&around(&places, &|_| 0.0));
        let (low, high) = (by_place.nodes[0].low, by_place.nodes[0].high);
        let center = times(add(low, high), 0.5);
        let radius = places.iter().map(|p| length(sub(*p, center))).fold(0.0, f64::max);
        // (what the shape holds, by its triangles' pyramids from the middle: less than nothing if they face in)
        let holds = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| sub(places[i as usize], center));
            dot(a, cross(b, c))
        };
        let inside_out = triangles.iter().map(holds).sum::<f64>() < 0.0;
        let on_ball = |way: &V3, place: &V3| length(sub(*place, add(center, times(MIRRORED(*way), radius))));
        let hollow_ball =
            inside_out && !folded && ways.iter().zip(&places).all(|(way, place)| on_ball(way, place) < 1e-9 * radius);
        let balls = OnceLock::new();
        Shape {
            ways,
            places,
            ups,
            logs,
            creased,
            triangles,
            folded,
            inside_out,
            hollow_ball,
            by_way,
            by_place,
            center,
            radius,
            field,
            balls,
        }
    }

    /// Balls inside the shape, the drawn ground over them everywhere: the largest that touch it from inside, at points
    /// spread over it, sunk as low as ground goes (LOWEST, as many times as the scale is) and as far as a coarse tile's
    /// straight sides cut under it (BEND_SHARE). Found once, some tenths of a second. None in a shape that's inside out: its
    /// inside is all there is round the hollow, and as good as nothing's behind any of it.
    pub fn inner_balls(&self) -> &[(V3, f64)] {
        self.balls.get_or_init(|| {
            if self.inside_out {
                return Vec::new();
            }
            let step = (self.places.len() / BALLS).max(1);
            let mut found: Vec<(V3, f64)> =
                (0..self.places.len()).step_by(step).filter_map(|i| self.ball_under(i)).collect();
            found.sort_by(|a, b| b.1.total_cmp(&a.1));
            let mut balls: Vec<(V3, f64)> = Vec::new();
            for (center, r) in found {
                if !balls.iter().any(|(c, big)| length(sub(*c, center)) + r <= 1.001 * big) {
                    balls.push((center, r));
                }
            }
            balls
        })
    }

    /// inner_balls()'s at one of the shape's points: from one far too big, each next one through that point and the
    /// nearest of the shape to the last one's center, till nothing's nearer that center than the point is
    fn ball_under(&self, point: usize) -> Option<(V3, f64)> {
        let (p, inward) = (self.places[point], times(unit(self.ups[point].map(|x| x as f64)), -1.0));
        let mut r = self.radius;
        for _ in 0..30 {
            let near = self.near(add(p, times(inward, r)));
            if (near.height < 0.0 && -near.height >= 0.999 * r) || r < SMALLEST_BALL {
                break;
            }
            let q = sub(near.place, p);
            let along = dot(q, inward);
            let next = if along > 0.0 { 0.5 * dot(q, q) / along } else { 0.0 };
            r = if next < r { next } else { 0.9 * r };
        }
        let center = add(p, times(inward, r));
        let near = self.near(center);
        let scale = (self.logs[point] as f64).exp().max(near.scale);
        let r = -near.height + LOWEST * scale - BEND_SHARE * self.radius;
        (r > SMALLEST_BALL).then_some((center, r))
    }

    /// What the shape's inside hides from a camera, and from within `margin` meters of it (None till inner_balls() are
    /// found: nothing's known to be hidden)
    pub fn shadows(&self, camera: V3, margin: f64) -> Option<Shadows> {
        let balls = self.balls.get()?;
        let (none, nowhere) = ([0.0; ABREAST], [f32::INFINITY; ABREAST]);
        let (mut rows, mut count) = (Vec::with_capacity(balls.len().div_ceil(ABREAST)), 0);
        for (center, r) in balls {
            let (d, r) = (sub(*center, camera), r - margin);
            let far = length(d);
            let sin = r / far;
            // (one that looks smaller than any tile hides none; and from within one, nothing's behind it)
            if sin > LEAST_HIDER && sin < 1.0 {
                if count % ABREAST == 0 {
                    rows.push(Hiders { x: none, y: none, z: none, from: nowhere, sin: none, cos: none });
                }
                if let Some(row) = rows.last_mut() {
                    let (i, way, cos) = (count % ABREAST, times(d, 1.0 / far), (1.0 - sin * sin).sqrt());
                    (row.x[i], row.y[i], row.z[i]) = (way[0] as f32, way[1] as f32, way[2] as f32);
                    (row.from[i], row.sin[i], row.cos[i]) = ((far * cos * cos) as f32, sin as f32, cos as f32);
                }
                count += 1;
            }
        }
        Some(Shadows { rows, margin: margin as f32 })
    }

    /// A way's three weights in a triangle's corners, not yet made to add up to 1: all of one sign where it goes through it
    fn weights(&self, triangle: usize, way: V3) -> [f64; 3] {
        let [a, b, c] = self.triangles[triangle].map(|i| self.ways[i as usize]);
        // (differences from the way itself, so three numbers near nothing don't come of ones near 1)
        let (a, b, c) = (sub(a, way), sub(b, way), sub(c, way));
        [dot(way, cross(b, c)), dot(way, cross(c, a)), dot(way, cross(a, b))]
    }

    /// The triangle a way from the Earth's center goes through, and its corners' weights there
    fn found(&self, way: V3) -> (usize, [f64; 3]) {
        let mut best = (0usize, [1.0, 0.0, 0.0], f64::NEG_INFINITY);
        let mut waiting = vec![0u32];
        while let Some(node) = waiting.pop() {
            let node = &self.by_way.nodes[node as usize];
            if node.outside(way) > 0.0 {
                continue;
            }
            if node.count == 0 {
                waiting.extend([node.first, node.first + 1]);
                continue;
            }
            for t in &self.by_way.order[node.first as usize..(node.first + node.count) as usize] {
                let w = self.weights(*t as usize, way);
                let whole = w[0] + w[1] + w[2];
                if whole <= 0.0 {
                    continue;
                }
                let w = w.map(|x| x / whole);
                let least = w[0].min(w[1]).min(w[2]);
                if least > best.2 {
                    best = (*t as usize, w, least);
                    if least >= 0.0 {
                        return (best.0, w);
                    }
                }
            }
        }
        // (between triangles by a rounding: the nearest one's edge)
        let w = best.1.map(|x| x.max(0.0));
        let whole = w[0] + w[1] + w[2];
        (best.0, w.map(|x| x / whole))
    }

    /// The ground at these weights of a triangle
    fn spot(&self, triangle: usize, w: [f64; 3]) -> Spot {
        let corners = self.triangles[triangle].map(|i| i as usize);
        let mix = |f: &dyn Fn(usize) -> V3| {
            let v = corners.map(f);
            [0, 1, 2].map(|k| w[0] * v[0][k] + w[1] * v[1][k] + w[2] * v[2][k])
        };
        let place = mix(&|i| self.places[i]);
        let up_of = |i: usize| self.ups[i].map(|x| x as f64);
        let up = if self.folded {
            let [a, b, c] = corners.map(|i| self.places[i]);
            let own = unit(cross(sub(b, a), sub(c, a)));
            // How much of the point is its corners' on sharp edges: only in the band beside the edge do they lean it
            let edge: f64 = (0..3).filter(|k| self.creased[corners[*k]]).map(|k| w[k]).sum();
            let lean = ((edge - (1.0 - CREASE_BAND)) / CREASE_BAND).max(0.0);
            if lean > 0.0 {
                let mut turned = [0.0; 3];
                for k in (0..3).filter(|k| self.creased[corners[*k]]) {
                    turned = add(turned, times(up_of(corners[k]), w[k] / edge));
                }
                add(times(own, 1.0 - lean), times(turned, lean))
            } else {
                own
            }
        } else {
            unit(mix(&up_of))
        };
        let log: f64 = (0..3).map(|k| w[k] * self.logs[corners[k]] as f64).sum();
        Spot { place, up, scale: log.exp() }
    }

    /// The ground at the way (unit) from the Earth's center to a latitude and longitude
    pub fn ground(&self, way: V3) -> Spot {
        let (triangle, weights) = self.found(way);
        self.spot(triangle, weights)
    }

    /// ground(), with the triangle it's in: `last`, if it's in that one (a tile's points are mostly in the same few)
    pub fn ground_near(&self, way: V3, last: usize) -> (Spot, usize) {
        let w = self.weights(last, way);
        let whole = w[0] + w[1] + w[2];
        // (on the far side of the Earth all three are under nothing)
        let (triangle, w) =
            if whole > 0.0 && w.iter().all(|x| *x >= 0.0) { (last, w.map(|x| x / whole)) } else { self.found(way) };
        (self.spot(triangle, w), triangle)
    }

    /// The point of the Earth that way from its center and h meters high, on the shape
    pub fn at(&self, way: V3, h: f64) -> V3 {
        let spot = self.ground(way);
        add(spot.place, times(spot.up, h * spot.scale))
    }

    /// A point against the hollow ball: the ground straight out from the middle through it, and up the way back. Looked for
    /// as the nearest triangle, it's some ms near the middle, where all are as near, and up is square to one flat triangle
    /// and then the next, in steps of a degree high up.
    fn near_in_ball(&self, p: V3) -> Near {
        let off = sub(p, self.center);
        // (the very middle: any way's as good)
        let out = if dot(off, off) > 0.0 { unit(off) } else { [0.0, 0.0, 1.0] };
        let (way, up) = (MIRRORED(out), times(out, -1.0));
        let spot = self.ground(way);
        Near { place: spot.place, way, up, height: dot(sub(p, spot.place), up), scale: spot.scale }
    }

    /// A point against the shape
    pub fn near(&self, p: V3) -> Near {
        if self.hollow_ball {
            return self.near_in_ball(p);
        }
        let mut best = (f64::INFINITY, 0usize, [1.0, 0.0, 0.0]);
        let mut waiting = vec![(0u32, self.by_place.nodes[0].outside(p))];
        while let Some((node, outside)) = waiting.pop() {
            if outside >= best.0 {
                continue;
            }
            let node = &self.by_place.nodes[node as usize];
            if node.count == 0 {
                let (a, b) = (node.first, node.first + 1);
                let (da, db) = (self.by_place.nodes[a as usize].outside(p), self.by_place.nodes[b as usize].outside(p));
                // (the nearer last, so taken first)
                waiting.extend(if da < db { [(b, db), (a, da)] } else { [(a, da), (b, db)] });
                continue;
            }
            for t in &self.by_place.order[node.first as usize..(node.first + node.count) as usize] {
                let [a, b, c] = self.triangles[*t as usize].map(|i| self.places[i as usize]);
                let w = nearest_weights(p, a, b, c);
                let q = [0, 1, 2].map(|k| w[0] * a[k] + w[1] * b[k] + w[2] * c[k]);
                let d = sub(p, q);
                if dot(d, d) < best.0 {
                    best = (dot(d, d), *t as usize, w);
                }
            }
        }
        let spot = self.spot(best.1, best.2);
        let (off, up) = (sub(p, spot.place), unit(spot.up));
        let side = if dot(off, up) < 0.0 { -1.0 } else { 1.0 };
        let far = best.0.sqrt();
        // Over a sharp edge up is the way from it, which turns from one face's to the other's as one flies over. Over a
        // smooth shape it's the ground's own near it, and by a cell of the mesh up the way from the nearest ground too:
        // the mesh's flat triangles lean a degree or so off the shape there, and straight down a planet's size away
        // passed that ground by, at the shape's edges into space.
        let up = if self.folded && far > 1.0 {
            times(off, side / far)
        } else if far > 0.0 {
            let [a, b, _] = self.triangles[best.1].map(|i| self.places[i as usize]);
            let t = ((far / length(sub(b, a)) - 0.2) / 0.8).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t);
            unit(add(times(up, 1.0 - t), times(off, t * side / far)))
        } else {
            up
        };
        let ways = self.triangles[best.1].map(|i| self.ways[i as usize]);
        let way = unit([0, 1, 2].map(|k| best.2[0] * ways[0][k] + best.2[1] * ways[1][k] + best.2[2] * ways[2][k]));
        Near { place: spot.place, way, up, height: side * far, scale: spot.scale }
    }

    /// How far from its center any of its ground is at most (the highest mountain on the most stretched ground: some 32
    /// times its size on the shapes there are)
    pub fn reach(&self) -> f64 {
        self.radius + 40.0 * HIGHEST
    }

    /// A box around what's between heights low and high (the Earth's meters) at these ways from its center, `apart` how
    /// far the furthest neighbors among them are on the Earth (radians): its center, radius, axes and half lengths, and
    /// the largest scale there. The whole shape for no ways, or ones all round the Earth.
    pub fn bounds(&self, ways: &[V3], low: f64, high: f64, apart: f64) -> (V3, f64, [V3; 3], V3, f64) {
        let mut spots: Vec<Spot> = ways.iter().map(|w| self.ground(*w)).collect();
        let mut scale = spots.iter().fold(0.0f64, |a, s| a.max(s.scale));
        if apart > APART {
            // The shape's own points between the ways too: the ways are too far apart to tell what it does there. Those
            // no further north, south, east or west of the ways' middle than the ways are
            let middle = unit(ways.iter().fold([0.0, 0.0, 1e-9], |a, w| add(a, *w)));
            let edge = ways.iter().fold(1.0f64, |a, w| a.min(dot(*w, middle)));
            if ways.is_empty() || edge < WIDEST {
                let radius = self.radius + 40.0 * high.abs().max(low.abs());
                let most = self.logs.iter().fold(0.0f32, |a, b| a.max(*b)) as f64;
                let cube = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
                return (self.center, radius, cube, [radius; 3], most.exp());
            }
            let (east, north) = across(middle);
            let side =
                |axis: V3| ways.iter().map(move |w| dot(*w, axis)).fold([0.0f64; 2], |a, x| [a[0].min(x), a[1].max(x)]);
            let ([west_most, east_most], [south_most, north_most]) = (side(east), side(north));
            let between = |w: &V3| {
                dot(*w, middle) >= edge
                    && (west_most..=east_most).contains(&dot(*w, east))
                    && (south_most..=north_most).contains(&dot(*w, north))
            };
            spots.extend((0..self.ways.len()).filter(|k| between(&self.ways[*k])).map(|k| Spot {
                place: self.places[k],
                up: self.ups[k].map(|x| x as f64),
                scale: (self.logs[k] as f64).exp(),
            }));
            if apart > FEW {
                scale = spots.iter().fold(scale, |a, s| a.max(s.scale));
            }
        }
        let ground = times(spots.iter().fold([0.0; 3], |a, s| add(a, s.place)), 1.0 / spots.len() as f64);
        let up = unit(spots.iter().fold([0.0; 3], |a, s| add(a, unit(s.up))));
        let (side, other) = across(up);
        let axes = [side, other, up];
        let (mut least, mut most) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for s in &spots {
            for h in [low, high] {
                let d = sub(add(s.place, times(s.up, h * s.scale)), ground);
                for k in 0..3 {
                    least[k] = least[k].min(dot(d, axes[k]));
                    most[k] = most[k].max(dot(d, axes[k]));
                }
            }
        }
        // Room for what the shape does between them (its triangles' corners just past the ways' edges)
        let wide = 0.5 * length(sub(most, least));
        let room = wide * (0.02 + (2.5 * apart).min(0.05));
        let halves = [0, 1, 2].map(|k| 0.5 * (most[k] - least[k]) + room);
        let center = (0..3).fold(ground, |a, k| add(a, times(axes[k], 0.5 * (least[k] + most[k]))));
        (center, length(halves), axes, halves, scale)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::geo::RADIUS;

    /// A sphere's own mesh as a shape: an octahedron's faces cut n ways, `size` times as big as the Earth
    pub(crate) fn sphere(n: usize, size: f64) -> Shape {
        let mut ways: Vec<V3> = Vec::new();
        let mut triangles = Vec::new();
        for corner in 0..8 {
            let sign = [0, 1, 2].map(|k| if corner >> k & 1 == 1 { -1.0 } else { 1.0 });
            let turned = sign[0] * sign[1] * sign[2] < 0.0;
            let first = ways.len() as u32;
            let at = |i: usize, j: usize| first + (i * (2 * n + 3 - i) / 2 + j) as u32;
            for i in 0..=n {
                for j in 0..=n - i {
                    let v = [i as f64, j as f64, (n - i - j) as f64];
                    ways.push(unit([sign[0] * v[0], sign[1] * v[1], sign[2] * v[2]]));
                }
            }
            for i in 0..n {
                for j in 0..n - i {
                    let mut add_one =
                        |a: u32, b: u32, c: u32| triangles.push(if turned { [a, c, b] } else { [a, b, c] });
                    add_one(at(i, j), at(i + 1, j), at(i, j + 1));
                    if i + j + 2 <= n {
                        add_one(at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                    }
                }
            }
        }
        let places = ways.iter().map(|w| times(*w, RADIUS * size)).collect();
        let ups = ways.iter().map(|w| w.map(|x| x as f32)).collect();
        let logs = vec![size.ln() as f32; ways.len()];
        let creased = vec![false; ways.len()];
        let field = Field { sizes: [0; 3], from: [0.0; 3], step: 1.0, halves: Vec::new() };
        Shape::new(ways, places, ups, logs, creased, triangles, false, field)
    }

    /// sphere() inside out: the ground on its inside, mirrored so that it isn't from there
    pub(crate) fn hollow(n: usize, size: f64) -> Shape {
        let Shape { ways, places, logs, creased, triangles, field, .. } = sphere(n, size);
        let places: Vec<V3> = places.iter().map(|[x, y, z]| [*y, *x, *z]).collect();
        let ups = places.iter().map(|p| unit(*p).map(|x| -x as f32)).collect();
        Shape::new(ways, places, ups, logs, creased, triangles, false, field)
    }

    /// On a sphere three times the Earth's size, every place is where it is on Earth, three times as far out, and its
    /// height three times as high; and the nearest ground to a point over it is the ground it's over
    #[test]
    fn a_bigger_earth() {
        let shape = sphere(40, 3.0);
        for k in 0..500 {
            let (a, z) = (k as f64 * 2.399963, 1.0 - (2 * k + 1) as f64 / 500.0);
            let way = [(1.0 - z * z).sqrt() * a.cos(), (1.0 - z * z).sqrt() * a.sin(), z];
            let p = shape.at(way, 5000.0);
            let sag = 3.0 * RADIUS * 0.0007;
            assert!((length(p) - 3.0 * (RADIUS + 5000.0)).abs() < sag, "{k}: {}", length(p) / RADIUS);
            assert!(length(sub(unit(p), way)) < 1e-3, "{k}");
            let near = shape.near(p);
            // (straight up from a flat triangle isn't quite straight up from the sphere: a cosine of up to 0.02)
            assert!((near.height - 15000.0).abs() < 10.0 && (near.scale - 3.0).abs() < 1e-5, "{k}: {near:?}");
            assert!(dot(near.up, way) > 0.9999, "{k}");
            // A long way up, straight down leads to that very ground
            let p = shape.at(way, 3.0 * RADIUS);
            let near = shape.near(p);
            assert!(length(sub(sub(p, times(near.up, near.height)), near.place)) < 1.0, "{k}: {near:?}");
        }
    }

    /// In a hollow Earth up is to the middle, the ground's found again from any height, past the middle it's the other
    /// side's, and east is on the same side of north as on Earth: not mirrored
    #[test]
    fn a_hollow_earth() {
        let shape: &'static Shape = Box::leak(Box::new(hollow(40, 1.0)));
        assert!(shape.inside_out && !sphere(4, 1.0).inside_out && !waisted(12).inside_out);
        assert!(shape.hollow_ball && !sphere(4, 1.0).hollow_ball);
        assert!(shape.inner_balls().is_empty());
        let globe = crate::geo::Globe::Shape(shape);
        for k in 0..500 {
            let (lon, z) = (k as f64 * 2.399963 % 3.0, 1.0 - (2 * k + 1) as f64 / 500.0);
            let (lat, way) = (z.asin(), crate::geo::outward(z.asin(), lon));
            let p = shape.at(way, 5000.0);
            let (sag, middle) = (RADIUS * 0.0007, [-way[1], -way[0], -way[2]]);
            assert!((length(p) - RADIUS + 5000.0).abs() < sag, "{k}: {}", length(p) / RADIUS);
            let near = shape.near(p);
            assert!((near.height - 5000.0).abs() < 0.01 && length(sub(near.way, way)) < 1e-9, "{k}: {near:?}");
            assert!(dot(near.up, middle) > 0.9999, "{k}");
            // (under the ground: out of the ball)
            assert!(shape.near(shape.at(way, -3000.0)).height < 0.0, "{k}");
            let far = shape.near(add(p, times(near.up, 1.5 * RADIUS)));
            assert!(far.height > 0.0 && dot(far.way, way) < -0.99, "{k}: {far:?}");
            let (up, north) = globe.up_and_north(lat, lon);
            let east = sub(globe.at(lat, lon + 1e-4, 0.0), globe.at(lat, lon, 0.0));
            assert!(dot(unit(east), cross(north, up)) > 0.99, "{k}: east is west");
        }
        // High up and by the middle, up turns as the way there does, in no steps from triangle to triangle
        for from_middle in [0.75 * RADIUS, 1.0e4] {
            let up = |k: usize| shape.near(times(crate::geo::outward(0.3, k as f64 * 1e-4), from_middle)).up;
            for k in 0..2000 {
                let turned = length(sub(up(k + 1), up(k)));
                assert!((turned - 1e-4 * 0.3f64.cos()).abs() < 1e-9, "{k}: {turned}");
            }
        }
        let middle = shape.near([0.0; 3]);
        assert!((middle.height - RADIUS).abs() < RADIUS * 0.0007 && middle.up[2] == -1.0, "{middle:?}");
    }

    /// A place found again and again from ways a hair apart moves by that hair: no jump where triangles meet
    #[test]
    fn no_jumps() {
        let shape = sphere(12, 1.0);
        let at = |t: f64| shape.at(unit([t.cos(), t.sin(), 0.3 * (3.0 * t).sin()]), 100.0);
        for k in 0..20000 {
            let t = k as f64 * 3.1e-4;
            let step = length(sub(at(t + 1e-9), at(t)));
            assert!(step < 2.5e-9 * RADIUS, "{t}: {step}");
        }
    }

    /// The ground's the same looked for from another triangle: the last point's, the one across the Earth
    #[test]
    fn from_the_last_triangle() {
        let shape = waisted(12);
        let mut last = 0;
        for k in 0..20000 {
            let t = k as f64 * 3.1e-4;
            let way = times(unit([t.cos(), t.sin(), 0.8 * (3.0 * t).sin()]), if k % 7 == 0 { -1.0 } else { 1.0 });
            let (spot, triangle) = shape.ground_near(way, last);
            let whole = shape.ground(way);
            assert!(length(sub(spot.place, whole.place)) < 1e-6 && length(sub(spot.up, whole.up)) < 1e-6, "{t}");
            last = triangle;
        }
    }

    /// A sphere's mesh with a waist, half as wide as its two ends, bent toward x: its far side shows past the near one,
    /// and one end past the other. (Its ups are its triangles' own; its scale isn't what a wrapped shape's would be.)
    fn waisted(n: usize) -> Shape {
        let ball = sphere(n, 1.0);
        let places: Vec<V3> = ball
            .ways
            .iter()
            .map(|w| {
                let wide = 0.5 + 0.7 * w[2] * w[2];
                times([wide * w[0] + 0.5 * w[2] * w[2], wide * w[1], 1.5 * w[2]], RADIUS)
            })
            .collect();
        let mut ups = vec![[0.0; 3]; places.len()];
        for t in &ball.triangles {
            let [a, b, c] = t.map(|i| places[i as usize]);
            let up = unit(cross(sub(b, a), sub(c, a)));
            for i in t {
                ups[*i as usize] = add(ups[*i as usize], up);
            }
        }
        let ups = ups.iter().map(|u| unit(*u).map(|x| x as f32)).collect();
        Shape::new(ball.ways, places, ups, ball.logs, ball.creased, ball.triangles, false, ball.field)
    }

    /// What's hidden behind a shape's inside can't be seen: every way to it from the camera, or from about there, goes
    /// through the shape. And of what can't be seen, most is known to be hidden.
    #[test]
    fn hidden_behind_it() {
        let shape = waisted(24);
        assert!(shape.shadows([3.0 * RADIUS, 0.0, 0.0], 0.0).is_none(), "balls nobody looked for");
        assert!(shape.inner_balls().len() > 50, "{} balls", shape.inner_balls().len());
        for (center, r) in shape.inner_balls() {
            assert!(-shape.near(*center).height > *r + 500.0, "a ball that sticks out");
        }
        let mut seed = 1u64;
        let mut random = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / (1u64 << 31) as f64
        };
        let way = |random: &mut dyn FnMut() -> f64| {
            let (z, a) = (2.0 * random() - 1.0, std::f64::consts::TAU * random());
            [(1.0f64 - z * z).sqrt() * a.cos(), (1.0 - z * z).sqrt() * a.sin(), z]
        };
        // Whether the shape is between two points
        let between = |from: V3, to: V3| {
            let d = sub(to, from);
            shape.triangles.iter().any(|t| {
                let [a, b, c] = t.map(|i| sub(shape.places[i as usize], from));
                let w = [dot(d, cross(b, c)), dot(d, cross(c, a)), dot(d, cross(a, b))];
                let whole = w[0] + w[1] + w[2];
                let same = w.iter().all(|x| *x >= 0.0) || w.iter().all(|x| *x <= 0.0);
                same && whole != 0.0 && (0.0..1.0).contains(&(dot(a, cross(b, c)) / whole))
            })
        };
        let (mut hidden, mut unseen) = (0, 0);
        for _ in 0..12 {
            let high = 20_000.0 * 500.0f64.powf(random());
            let camera = shape.at(way(&mut random), high);
            let margin = 0.05 * shape.near(camera).height;
            let shadows = shape.shadows(camera, margin).unwrap();
            for _ in 0..60 {
                let (at, size) = (way(&mut random), 0.03 + 0.1 * random());
                let (side, other) = across(at);
                let ways: Vec<V3> = (0..25)
                    .map(|k| [size * (k % 5) as f64 / 2.0 - size, size * (k / 5) as f64 / 2.0 - size])
                    .map(|[i, j]| unit(add(at, add(times(side, i), times(other, j)))))
                    .collect();
                let (center, _, axes, halves, _) = shape.bounds(&ways, -100.0, 5000.0, size / 2.0);
                let blocked = (0..12).all(|k| {
                    let to = (0..3).fold(center, |p, a| {
                        add(p, times(axes[a], if k < 8 { 1.0 - 2.0 * (k >> a & 1) as f64 } else { 0.0 } * halves[a]))
                    });
                    between(add(camera, times(way(&mut random), margin * random())), to)
                });
                let hides = shadows.hide(sub(center, camera), &axes, &halves);
                assert!(blocked || !hides, "seen from {camera:?}: {center:?}");
                hidden += hides as usize;
                unseen += blocked as usize;
            }
        }
        assert!(10 * hidden > 7 * unseen, "{hidden} known to be hidden of {unseen}");
    }

    /// The box around a part of the Earth holds the part's points, however big the part
    #[test]
    fn bounds_hold() {
        for (from, size) in [(-0.9, 1.6), (-1.2, 0.8), (0.3, 0.8), (0.1, 0.4), (0.7, 0.1)] {
            let shape = waisted(30);
            let way = |i: f64, j: f64| {
                let (lat, lon): (f64, f64) = (from + size * i, 2.0 * from + size * j);
                [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()]
            };
            let ways: Vec<V3> = (0..49).map(|k| way((k % 7) as f64 / 6.0, (k / 7) as f64 / 6.0)).collect();
            let (center, radius, axes, halves, _) = shape.bounds(&ways, -100.0, 3000.0, size / 6.0);
            assert!(size > 1.0 || radius < 0.9 * shape.radius, "{size}: as big as the shape");
            for k in 0..900 {
                let d = sub(shape.at(way((k % 30) as f64 / 29.0, (k / 30) as f64 / 29.0), 1500.0), center);
                assert!(length(d) <= radius, "{size}: out of its sphere");
                assert!((0..3).all(|a| dot(d, axes[a]).abs() <= halves[a]), "{size}: out of its box");
            }
        }
        let cases = [(0.1, 0.4), (0.7, 0.1), (-0.5, 0.003), (1.0, 1e-5)];
        let shapes = [sphere(30, 2.0), hollow(30, 2.0)];
        for (shape, (from, size)) in shapes.iter().flat_map(|shape| cases.map(|case| (shape, case))) {
            let way = |i: f64, j: f64| {
                let (lat, lon): (f64, f64) = (from + size * i, 2.0 * from + size * j);
                [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()]
            };
            let ways: Vec<V3> = (0..25).map(|k| way((k % 5) as f64 / 4.0, (k / 5) as f64 / 4.0)).collect();
            let (center, radius, axes, halves, scale) = shape.bounds(&ways, -100.0, 3000.0, size / 4.0);
            assert!((scale - 2.0).abs() < 1e-5);
            for k in 0..400 {
                let p = shape.at(way((k % 20) as f64 / 19.0, (k / 20) as f64 / 19.0), 1500.0);
                let d = sub(p, center);
                assert!(length(d) <= radius, "{size}: out of its sphere");
                for a in 0..3 {
                    assert!(dot(d, axes[a]).abs() <= halves[a], "{size}: out of its box");
                }
            }
        }
    }
}
