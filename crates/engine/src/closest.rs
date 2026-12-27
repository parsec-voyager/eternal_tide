//! The point of a set of triangles nearest a point, and the first a ray hits: a scene's meshes, for how far the drone
//! is from the nearest geometry (auto scale's size, gravity's way down) where no surface map gives a point below, and
//! what the drone's view points at (the add-on's click at the middle of the view). The triangles in a bounding volume
//! hierarchy (their middles split in half along the longest side, a few to a leaf), searched nearest box first and
//! pruned by the best found so far. And what's asked of them to leave out what nobody sees: all that a ray goes through
//! (is a point in something?), all that a box touches, and those that look big from a point.

use crate::chart::V3;

/// Triangles at most this many to a leaf
const LEAF: usize = 8;

struct Node {
    lo: V3,
    hi: V3,
    /// A leaf's triangles (start, count: in `order`), or an inner node's children (the next node, and the one `right`
    /// after it) with count 0
    start: usize,
    count: usize,
    right: usize,
}

/// From how many triangles a half of the tree is grown on a thread of its own, and how many times over (8 threads)
const ALONE: usize = 1 << 15;
const THREADED: usize = 3;

/// A set of triangles searched for the point nearest a point (nearest())
pub struct Triangles {
    triangles: Vec<[V3; 3]>,
    order: Vec<usize>,
    nodes: Vec<Node>,
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn along(a: V3, d: V3, t: f64) -> V3 {
    [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t]
}

/// The point of triangle abc nearest p (by its regions: a corner's, an edge's, or inside)
pub fn nearest_on_triangle(p: V3, a: V3, b: V3, c: V3) -> V3 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return along(a, ab, d1 / (d1 - d3));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return along(a, ac, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return along(b, sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denominator = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denominator, vc * denominator);
    [a[0] + ab[0] * v + ac[0] * w, a[1] + ab[1] * v + ac[1] * w, a[2] + ab[2] * v + ac[2] * w]
}

/// How far along a ray (origin, direction) it enters the box lo..hi, if it does before `most` (0 starting inside)
fn box_entry(origin: V3, inverse: V3, lo: V3, hi: V3, most: f64) -> Option<f64> {
    let (mut near, mut far) = (0.0f64, most);
    for k in 0..3 {
        let (a, b) = ((lo[k] - origin[k]) * inverse[k], (hi[k] - origin[k]) * inverse[k]);
        // (by the ray's way, not by which is less: a ray along a face of the box, square to this axis, has one of them
        // not a number, no less than the other and no more, and the other, endlessly far off, was taken for where the ray
        // enters)
        let (a, b) = if inverse[k] >= 0.0 { (a, b) } else { (b, a) };
        // (A NaN keeps the bounds it had)
        if a > near {
            near = a;
        }
        if b < far {
            far = b;
        }
        if near > far {
            return None;
        }
    }
    Some(near)
}

/// How far along a ray (origin, direction) it hits triangle abc, if it does ahead of it (Moller and Trumbore's test)
pub fn ray_triangle(origin: V3, direction: V3, a: V3, b: V3, c: V3) -> Option<f64> {
    let (ab, ac) = (sub(b, a), sub(c, a));
    let p = [
        direction[1] * ac[2] - direction[2] * ac[1],
        direction[2] * ac[0] - direction[0] * ac[2],
        direction[0] * ac[1] - direction[1] * ac[0],
    ];
    let det = dot(ab, p);
    if det == 0.0 || det.is_nan() {
        return None;
    }
    let inverse = 1.0 / det;
    let t0 = sub(origin, a);
    let u = dot(t0, p) * inverse;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = [t0[1] * ab[2] - t0[2] * ab[1], t0[2] * ab[0] - t0[0] * ab[2], t0[0] * ab[1] - t0[1] * ab[0]];
    let v = dot(direction, q) * inverse;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = dot(ac, q) * inverse;
    (t > 0.0).then_some(t)
}

/// The square of the distance from p to the box lo..hi (0 inside)
fn box_distance2(p: V3, lo: V3, hi: V3) -> f64 {
    (0..3)
        .map(|k| {
            let d = (lo[k] - p[k]).max(0.0).max(p[k] - hi[k]);
            d * d
        })
        .sum()
}

/// The box about both
fn about((a, b): (V3, V3), (c, d): (V3, V3)) -> (V3, V3) {
    (std::array::from_fn(|k| a[k].min(c[k])), std::array::from_fn(|k| b[k].max(d[k])))
}

/// The box about nothing
const NOTHING: (V3, V3) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);

/// The node of these triangles (by their middles, start of them before) and its subtree, put at the end of `nodes`: its
/// left child is the node after it. The box about it is given back. Each half is cut across the longest way its middles
/// reach, with as many triangles in each. `threaded`: how many times over a half may have a thread of its own.
fn grow(
    triangles: &[[V3; 3]],
    middles: &mut [(V3, usize)],
    start: usize,
    nodes: &mut Vec<Node>,
    threaded: usize,
) -> (V3, V3) {
    let (at, count) = (nodes.len(), middles.len());
    let (lo, hi) = NOTHING;
    nodes.push(Node { lo, hi, start, count, right: 0 });
    let (lo, hi) = if count <= LEAF {
        middles.iter().flat_map(|&(_, i)| &triangles[i]).fold(NOTHING, |all, &p| about(all, (p, p)))
    } else {
        let (low, high) = middles.iter().fold(NOTHING, |all, &(m, _)| about(all, (m, m)));
        let k = (0..3).max_by(|&a, &b| (high[a] - low[a]).total_cmp(&(high[b] - low[b]))).unwrap_or(0);
        let half = count / 2;
        middles.select_nth_unstable_by(half, |a, b| a.0[k].total_cmp(&b.0[k]));
        let (before, after) = middles.split_at_mut(half);
        let (left, right) = if threaded > 0 && count >= 2 * ALONE {
            std::thread::scope(|scope| {
                let after = scope.spawn(|| {
                    let mut own = Vec::with_capacity(after.len() / (LEAF / 2) + 1);
                    let bounds = grow(triangles, after, start + half, &mut own, threaded - 1);
                    (bounds, own)
                });
                let left = grow(triangles, before, start, nodes, threaded - 1);
                let (right, mut own) = after.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
                nodes[at].right = nodes.len() - at;
                nodes.append(&mut own);
                (left, right)
            })
        } else {
            let left = grow(triangles, before, start, nodes, 0);
            nodes[at].right = nodes.len() - at;
            (left, grow(triangles, after, start + half, nodes, 0))
        };
        nodes[at].count = 0;
        about(left, right)
    };
    (nodes[at].lo, nodes[at].hi) = (lo, hi);
    (lo, hi)
}

impl Triangles {
    pub fn new(triangles: Vec<[V3; 3]>) -> Triangles {
        // (each triangle's middle beside its number: millions are sorted out by them, over and over)
        let third = |t: &[V3; 3], k: usize| (t[0][k] + t[1][k] + t[2][k]) / 3.0;
        let mut middles: Vec<(V3, usize)> =
            triangles.iter().enumerate().map(|(i, t)| ([third(t, 0), third(t, 1), third(t, 2)], i)).collect();
        let mut nodes = Vec::with_capacity(triangles.len() / (LEAF / 2) + 1);
        if !triangles.is_empty() {
            grow(&triangles, &mut middles, 0, &mut nodes, THREADED);
        }
        Triangles { order: middles.into_iter().map(|(_, i)| i).collect(), triangles, nodes }
    }

    pub fn len(&self) -> usize {
        self.triangles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    /// Triangle i's corners
    pub fn triangle(&self, i: usize) -> [V3; 3] {
        self.triangles[i]
    }

    /// The middle of the box about `count` triangles from `start`, and how far the box reaches from it
    pub fn about(&self, start: usize, count: usize) -> (V3, f64) {
        let own = self.triangles[start..start + count].iter().flatten();
        let (lo, hi) = own.fold(NOTHING, |all, &p| about(all, (p, p)));
        let middle = std::array::from_fn(|k| 0.5 * (lo[k] + hi[k]));
        let out = sub(hi, middle);
        (middle, if count > 0 { dot(out, out).sqrt() } else { 0.0 })
    }

    /// The point of the triangles nearest p and its distance; None for no triangles
    pub fn nearest(&self, p: V3) -> Option<(V3, f64)> {
        self.nearest_triangle(p).map(|(q, d, _)| (q, d))
    }

    /// The point of the triangles nearest p, its distance, and which triangle it's on (its place in the triangles
    /// given); None for no triangles
    pub fn nearest_triangle(&self, p: V3) -> Option<(V3, f64, usize)> {
        if self.nodes.is_empty() {
            return None;
        }
        let (mut best, mut best2, mut which) = ([0.0; 3], f64::INFINITY, 0);
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if box_distance2(p, node.lo, node.hi) >= best2 {
                continue;
            }
            if node.count > 0 {
                for &t in &self.order[node.start..node.start + node.count] {
                    let [a, b, c] = self.triangles[t];
                    let q = nearest_on_triangle(p, a, b, c);
                    let d = sub(q, p);
                    let d2 = dot(d, d);
                    if d2 < best2 {
                        (best, best2, which) = (q, d2, t);
                    }
                }
            } else {
                // The nearer child searched first (pushed last)
                let (left, right) = (n + 1, n + node.right);
                let (dl, dr) = (
                    box_distance2(p, self.nodes[left].lo, self.nodes[left].hi),
                    box_distance2(p, self.nodes[right].lo, self.nodes[right].hi),
                );
                if dl < dr {
                    stack.extend([right, left]);
                } else {
                    stack.extend([left, right]);
                }
            }
        }
        Some((best, best2.sqrt(), which))
    }

    /// The first triangle a ray (origin, direction) hits: how far along it (in direction's lengths), and which
    /// triangle; None if it hits none
    pub fn ray(&self, origin: V3, direction: V3) -> Option<(f64, usize)> {
        if self.nodes.is_empty() {
            return None;
        }
        let inverse = [1.0 / direction[0], 1.0 / direction[1], 1.0 / direction[2]];
        let (mut best, mut which) = (f64::INFINITY, None);
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if box_entry(origin, inverse, node.lo, node.hi, best).is_none() {
                continue;
            }
            if node.count > 0 {
                for &t in &self.order[node.start..node.start + node.count] {
                    let [a, b, c] = self.triangles[t];
                    if let Some(at) = ray_triangle(origin, direction, a, b, c)
                        && at < best
                    {
                        (best, which) = (at, Some(t));
                    }
                }
            } else {
                let (left, right) = (n + 1, n + node.right);
                let entry = |i: usize| {
                    box_entry(origin, inverse, self.nodes[i].lo, self.nodes[i].hi, best).unwrap_or(f64::INFINITY)
                };
                if entry(left) < entry(right) {
                    stack.extend([right, left]);
                } else {
                    stack.extend([left, right]);
                }
            }
        }
        which.map(|t| (best, t))
    }

    /// Every triangle a ray (origin, direction) goes through ahead of its start: which one, and whether it's come at
    /// from its front (the side it's counterclockwise from)
    pub fn through(&self, origin: V3, direction: V3, mut each: impl FnMut(usize, bool)) {
        let inverse = [1.0 / direction[0], 1.0 / direction[1], 1.0 / direction[2]];
        let mut stack = Vec::from_iter((!self.nodes.is_empty()).then_some(0));
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if box_entry(origin, inverse, node.lo, node.hi, f64::INFINITY).is_none() {
                continue;
            }
            if node.count == 0 {
                stack.extend([n + node.right, n + 1]);
                continue;
            }
            for &t in &self.order[node.start..node.start + node.count] {
                let [a, b, c] = self.triangles[t];
                if ray_triangle(origin, direction, a, b, c).is_some() {
                    each(t, dot(direction, cross(sub(b, a), sub(c, a))) < 0.0);
                }
            }
        }
    }

    /// Whose triangles a block touches or holds: `each` is told of each owner once
    pub fn touching(&self, block: &Block, owners: &Owners, mut each: impl FnMut(usize)) {
        // (a box about it, along the axes the nodes' are along: a node apart from that, or from it along its own axes)
        let about: V3 = std::array::from_fn(|k| (0..3).map(|i| block.half[i] * block.axes[i][k].abs()).sum());
        let mut told = vec![false; owners.count];
        let mut stack = Vec::from_iter((!self.nodes.is_empty()).then_some(0));
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            let half: V3 = std::array::from_fn(|k| 0.5 * (node.hi[k] - node.lo[k]));
            let off: V3 = std::array::from_fn(|k| 0.5 * (node.hi[k] + node.lo[k]) - block.middle[k]);
            let apart = (0..3).any(|k| off[k].abs() > half[k] + about[k])
                || (0..3).any(|i| {
                    let reach: f64 = (0..3).map(|k| half[k] * block.axes[i][k].abs()).sum();
                    dot(off, block.axes[i]).abs() > reach + block.half[i]
                });
            // (nothing more to learn of one that's been told of)
            if apart || owners.nodes[n].is_some_and(|owner| told[owner as usize]) {
                continue;
            }
            if node.count == 0 {
                stack.extend([n + node.right, n + 1]);
                continue;
            }
            for &t in &self.order[node.start..node.start + node.count] {
                let owner = owners.triangles[t] as usize;
                if !told[owner] && block.touches(&self.triangles[t]) {
                    told[owner] = true;
                    each(owner);
                }
            }
        }
    }

    /// Whose each triangle is, by a number under `count`, and each node's that holds triangles of one owner only
    pub fn owners(&self, of: &[usize], count: usize) -> Owners {
        let mut nodes = vec![None; self.nodes.len()];
        // (a node's children come after it)
        for (n, node) in self.nodes.iter().enumerate().rev() {
            nodes[n] = if node.count > 0 {
                let mut all = self.order[node.start..node.start + node.count].iter().map(|&t| of[t] as u32);
                all.next().filter(|&first| all.all(|other| other == first))
            } else {
                nodes[n + 1].filter(|_| nodes[n + 1] == nodes[n + node.right])
            };
        }
        Owners { triangles: of.iter().map(|&owner| owner as u32).collect(), nodes, count }
    }

    /// How big the biggest triangle under each node is: twice its area
    pub fn biggest(&self) -> Biggest {
        let twice = |&t: &usize| {
            let [a, b, c] = self.triangles[t];
            let across = cross(sub(b, a), sub(c, a));
            dot(across, across).sqrt()
        };
        let mut all = vec![0.0f64; self.nodes.len()];
        // (a node's children come after it)
        for (n, node) in self.nodes.iter().enumerate().rev() {
            all[n] = if node.count > 0 {
                self.order[node.start..node.start + node.count].iter().map(twice).fold(0.0, f64::max)
            } else {
                all[n + 1].max(all[n + node.right])
            };
        }
        Biggest(all)
    }

    /// A search from p for the triangles that look biggest from there (big_from()); not those wholly nearer than `start`,
    /// before where a view begins
    pub fn search(&self, p: V3, start: f64) -> Search {
        Search { from: p, start, left: Vec::from_iter((!self.nodes.is_empty()).then_some(0)) }
    }

    /// Those that could look as big as `least` from where the search is from, each with how big at the most: its area
    /// over its distance from there squared (a small one's solid angle, faced squarely). A part of them, going through
    /// so many boxes at the most; whether that was the last of it. `big` is these triangles' own.
    pub fn big_from(
        &self,
        search: &mut Search,
        big: &Biggest,
        least: f64,
        boxes: usize,
        mut each: impl FnMut(usize, f64),
    ) -> bool {
        let looks = |twice: f64, away2: f64| 0.5 * twice / away2.max(f64::MIN_POSITIVE);
        let (p, start2) = (search.from, search.start * search.start);
        for _ in 0..boxes {
            let Some(n) = search.left.pop() else { return true };
            let node = &self.nodes[n];
            let farthest: V3 = std::array::from_fn(|k| (p[k] - node.lo[k]).max(node.hi[k] - p[k]));
            if looks(big.0[n], box_distance2(p, node.lo, node.hi)) < least || dot(farthest, farthest) < start2 {
                continue;
            }
            if node.count == 0 {
                search.left.extend([n + node.right, n + 1]);
                continue;
            }
            for &t in &self.order[node.start..node.start + node.count] {
                let [a, b, c] = self.triangles[t];
                let (across, off) = (cross(sub(b, a), sub(c, a)), sub(nearest_on_triangle(p, a, b, c), p));
                let size = looks(dot(across, across).sqrt(), dot(off, off));
                let begun = || [a, b, c].iter().any(|&corner| dot(sub(corner, p), sub(corner, p)) >= start2);
                if size >= least && begun() {
                    each(t, size);
                }
            }
        }
        search.left.is_empty()
    }
}

/// How far a search for the triangles that look biggest from a place has come (Triangles::search())
pub struct Search {
    from: V3,
    start: f64,
    left: Vec<usize>,
}

/// Whose the triangles of a [`Triangles`] are (Triangles::owners())
pub struct Owners {
    triangles: Vec<u32>,
    nodes: Vec<Option<u32>>,
    count: usize,
}

/// A box that lies any way round: its middle, its axes (unit, square to each other) and how far it goes along each
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub middle: V3,
    pub axes: [V3; 3],
    pub half: V3,
}

impl Block {
    /// Whether it touches a triangle, or holds it: there's no way they lie apart, along its own axes, the triangle's
    /// straight up, nor what's square to a side of each
    fn touches(&self, triangle: &[V3; 3]) -> bool {
        let t = triangle.map(|p| self.axes.map(|axis| dot(axis, sub(p, self.middle))));
        let apart = |way: V3| {
            let at = t.map(|p| dot(way, p));
            let reach = (0..3).map(|k| self.half[k] * way[k].abs()).sum::<f64>();
            at.iter().all(|&x| x > reach) || at.iter().all(|&x| x < -reach)
        };
        let unit = |k: usize| std::array::from_fn(|i| f64::from(u8::from(i == k)));
        let sides: [V3; 3] = std::array::from_fn(|k| sub(t[(k + 1) % 3], t[k]));
        !((0..3).any(|k| apart(unit(k)))
            || apart(cross(sides[0], sides[1]))
            || sides.iter().any(|&side| (0..3).any(|k| apart(cross(unit(k), side)))))
    }
}

/// How big the triangles in each of a [`Triangles`]' boxes are at the most (Triangles::biggest())
pub struct Biggest(Vec<f64>);
