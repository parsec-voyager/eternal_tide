//! Convex polygons given flat: the cut that keeps their depth right near the camera, and the faces and edges Blender
//! takes them as.
//!
//! A batch of polygons is their corners in a row, each polygon's after the last one's, of `d` coordinates each, and how
//! many corners each polygon has (`sizes`). A corner's first three coordinates are its place; any after them are carried
//! along and interpolated with it.

/// Why a batch can't be read: its arrays don't fit the shape it claims.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadShape(pub String);

/// The smaller of two numbers, NaN if either is: a polygon with a corner that isn't a number is left alone, not
/// cut on a guess.
fn least(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

fn most(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// One polygon being cut: its corners (`count * d` numbers), the polygon of the batch it's a piece of, and how far it
/// reaches along each of the three axes.
struct Piece {
    corners: Vec<f64>,
    count: usize,
    row: i64,
    low: [f64; 3],
    high: [f64; 3],
}

impl Piece {
    fn new(corners: Vec<f64>, count: usize, row: i64, d: usize) -> Piece {
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        for corner in corners.chunks_exact(d) {
            for axis in 0..3 {
                low[axis] = least(low[axis], corner[axis]);
                high[axis] = most(high[axis], corner[axis]);
            }
        }
        Piece { corners, count, row, low, high }
    }

    /// The part on one side of the plane `axis = at`: below it (coordinate <= at), or above. Corners keep their
    /// order, and where an edge crosses the plane a new corner is put on it, every coordinate interpolated.
    fn side(&self, d: usize, axis: usize, at: f64, below: bool) -> Piece {
        // How far past the plane a corner is, on the side being cut away
        let past = |corner: &[f64]| if below { corner[axis] - at } else { -corner[axis] - -at };
        let mut corners = Vec::with_capacity((self.count + 1) * d);
        let mut count = 0;
        for k in 0..self.count {
            let corner = &self.corners[k * d..(k + 1) * d];
            let j = (k + self.count - 1) % self.count;
            let previous = &self.corners[j * d..(j + 1) * d];
            let (f, g) = (past(corner), past(previous));
            let (inside, was_inside) = (f <= 0.0, g <= 0.0);
            if inside != was_inside {
                let t = g / (g - f);
                corners.extend(previous.iter().zip(corner).map(|(&p, &c)| p + t * (c - p)));
                count += 1;
            }
            if inside {
                corners.extend_from_slice(corner);
                count += 1;
            }
        }
        Piece::new(corners, count, self.row, d)
    }
}

/// How far a polygon (its corners, of `d` numbers each) reaches from `middle` along any axis, if it's more than `ratio`
/// times bigger than its distance from `middle` (or than `tile`, near it): too big for where it is.
fn too_big(corners: &[f64], d: usize, middle: [f64; 3], tile: f64, ratio: f64) -> Option<f64> {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for corner in corners.chunks_exact(d) {
        for axis in 0..3 {
            let place = corner[axis] - middle[axis];
            low[axis] = least(low[axis], place);
            high[axis] = most(high[axis], place);
        }
    }
    let mut extent = f64::NEG_INFINITY;
    let mut bound = f64::NEG_INFINITY;
    for axis in 0..3 {
        extent = most(extent, high[axis] - low[axis]);
        bound = most(bound, most(low[axis], -high[axis]));
    }
    bound = most(tile, bound);
    if !(extent.is_finite() && extent > ratio * bound) {
        return None;
    }
    let mut reach = f64::NEG_INFINITY;
    for axis in 0..3 {
        reach = most(reach, most(low[axis].abs(), high[axis].abs()));
    }
    Some(reach)
}

/// The too-big polygons' pieces (`work`), cut on the planes at `middle +- tile * 2^k` along each axis out to
/// `reach`.
fn cut_pieces(mut work: Vec<Piece>, d: usize, middle: [f64; 3], tile: f64, reach: f64) -> Vec<Piece> {
    // The planes: the middle's own, and tile * 2^k either side of it out to the furthest corner. (A tile of 0 or
    // less would never get there: one plane each side then.)
    let mut steps = vec![tile];
    while *steps.last().unwrap() < reach && tile > 0.0 && steps.len() < 4096 {
        steps.push(2.0 * steps.last().unwrap());
    }
    let cuts: Vec<f64> = steps.iter().rev().map(|s| -s).chain([0.0]).chain(steps.iter().copied()).collect();
    for axis in 0..3 {
        for &c in &cuts {
            let at = middle[axis] + c;
            let across = |piece: &Piece| piece.low[axis] < at && piece.high[axis] > at;
            if !work.iter().any(across) {
                continue;
            }
            let (cut, mut kept): (Vec<Piece>, Vec<Piece>) = work.into_iter().partition(across);
            kept.extend(cut.iter().map(|piece| piece.side(d, axis, at, true)));
            kept.extend(cut.iter().map(|piece| piece.side(d, axis, at, false)));
            kept.retain(|piece| piece.count >= 3);
            work = kept;
        }
    }
    work
}

/// Flat polygons' pieces ([`split_near_flat`]): their corners in a row, their sizes, and the polygon each is of.
pub type FlatPieces = (Vec<f64>, Vec<i64>, Vec<i64>);

/// Polygons that are more than `ratio` times bigger than their distance from `middle` (or than `tile`, near it),
/// cut on the planes at `middle +- tile * 2^k` along each axis, so that each piece is no more than about its
/// distance from the camera across.
///
/// A polygon's depth near the camera is interpolated from its corners, in single precision from its object's
/// middle. One reaching tens of thousands of units off (a coarse level's band holding the whole view, a floor cell
/// a quarter of the window across) has it wrong near the camera by about as much as the finer levels layered on top
/// are apart, and they flicker against each other as the camera moves.
///
/// Returns the pieces' corners in a row, their sizes, and the polygon each is a piece of. Polygons that needed no cut
/// come first, in their order; then the pieces, in the order the cuts made them (each cut: the untouched pieces, the
/// parts below the plane, the parts above). The polygons are given up, not lent: nothing too big, they're the answer.
pub fn split_near_flat(
    corners: Vec<f64>,
    sizes: Vec<i64>,
    d: usize,
    middle: [f64; 3],
    tile: f64,
    ratio: f64,
) -> Result<FlatPieces, BadShape> {
    if d < 3 {
        return Err(BadShape(format!("corners need at least 3 coordinates, got {d}")));
    }
    if let Some(bad) = sizes.iter().find(|&&c| c < 0) {
        return Err(BadShape(format!("a polygon claims {bad} corners")));
    }
    let total: usize = sizes.iter().map(|&c| c as usize).sum();
    if total.checked_mul(d) != Some(corners.len()) {
        return Err(BadShape(format!(
            "{} polygons of {total} corners of {d} coordinates, got {} numbers",
            sizes.len(),
            corners.len()
        )));
    }
    let n = sizes.len();
    let mut starts = Vec::with_capacity(n + 1);
    starts.push(0usize);
    for &c in &sizes {
        starts.push(starts.last().unwrap() + c as usize * d);
    }
    let own = |i: usize| &corners[starts[i]..starts[i + 1]];
    let reaches: Vec<Option<f64>> = (0..n).map(|i| too_big(own(i), d, middle, tile, ratio)).collect();
    if reaches.iter().all(Option::is_none) {
        return Ok((corners, sizes, (0..n as i64).collect()));
    }
    let reach = reaches.iter().flatten().fold(f64::NEG_INFINITY, |a, &b| most(a, b));
    let work: Vec<Piece> = (0..n)
        .filter(|&i| reaches[i].is_some())
        .map(|i| Piece::new(own(i).to_vec(), sizes[i] as usize, i as i64, d))
        .collect();
    let work = cut_pieces(work, d, middle, tile, reach);
    let mut out = Vec::with_capacity(corners.len() + work.iter().map(|p| p.count * d).sum::<usize>());
    let mut out_sizes = Vec::with_capacity(n + work.len());
    let mut rows = Vec::with_capacity(n + work.len());
    for i in (0..n).filter(|&i| reaches[i].is_none()) {
        out.extend_from_slice(own(i));
        out_sizes.push(sizes[i]);
        rows.push(i as i64);
    }
    for piece in &work {
        out.extend_from_slice(&piece.corners);
        out_sizes.push(piece.count as i64);
        rows.push(piece.row);
    }
    Ok((out, out_sizes, rows))
}

/// A mesh's faces as Blender takes them, each polygon given by its corner count (its corners in a row after the last
/// one's): which corner each written face corner is (`corner_vert`), where each written face starts, the edges (two
/// corners each) and each written face corner's edge (from it to the next of its face). With `fan`, a polygon of five
/// corners or more is written as quadrilaterals (and a triangle, for an odd count) fanned from its first corner, piece
/// j its corners 0, 2j + 1, 2j + 2 and, unless that's past its last, 2j + 3: the add-on's tiling.write_mesh(), whose
/// polygons are convex, for Blender's cutting of a polygon of five corners or more into triangles, ten times a
/// quadrilateral's. The edges are each polygon's outline (edge c from corner c to the next of its polygon), then a
/// fanned polygon's diagonals (from its first corner to its corner 2j + 3, between pieces j and j + 1), once each.
/// Given, Blender doesn't work them out itself (Mesh.update(): for a floor level of 330,000 corners, 4.6 ms of its
/// 8.3, every write).
pub struct FaceTopology {
    pub corner_vert: Vec<i32>,
    pub face_starts: Vec<i32>,
    pub edges: Vec<i32>,
    pub corner_edge: Vec<i32>,
}

pub fn face_topology(sizes: &[i64], fan: bool) -> Result<FaceTopology, BadShape> {
    if let Some(bad) = sizes.iter().find(|&&c| c < 3) {
        return Err(BadShape(format!("a face claims {bad} corners")));
    }
    let count: i64 = sizes.iter().sum();
    if count > i32::MAX as i64 {
        return Err(BadShape(format!("{count} corners are more than a mesh holds")));
    }
    let mut topology = FaceTopology {
        corner_vert: Vec::with_capacity(count as usize),
        face_starts: Vec::with_capacity(sizes.len()),
        edges: Vec::with_capacity(2 * count as usize),
        corner_edge: Vec::with_capacity(count as usize),
    };
    // The outline: edge c from corner c to the next of its polygon
    let mut start = 0i32;
    for &size in sizes {
        let size = size as i32;
        for k in 0..size {
            topology.edges.extend_from_slice(&[start + k, start + (k + 1) % size]);
        }
        start += size;
    }
    let mut diagonal = count as i32;
    let mut start = 0i32;
    for &size in sizes {
        let size = size as i32;
        if !fan || size <= 4 {
            topology.face_starts.push(topology.corner_vert.len() as i32);
            topology.corner_vert.extend(start..start + size);
            topology.corner_edge.extend(start..start + size);
            start += size;
            continue;
        }
        let pieces = (size - 1) / 2;
        let last = start + size - 1;
        for j in 0..pieces {
            let (one, two, three) = (start + 2 * j + 1, start + 2 * j + 2, start + 2 * j + 3);
            topology.face_starts.push(topology.corner_vert.len() as i32);
            // From the first corner: the outline's first edge for the first piece, else the diagonal before it
            topology.corner_vert.push(start);
            topology.corner_edge.push(if j == 0 { start } else { diagonal - 1 });
            topology.corner_vert.extend_from_slice(&[one, two]);
            topology.corner_edge.extend_from_slice(&[one, two]);
            if three <= last {
                topology.corner_vert.push(three);
                if three == last {
                    // The outline's closing edge, back to the first corner
                    topology.corner_edge.push(last);
                } else {
                    topology.edges.extend_from_slice(&[start, three]);
                    topology.corner_edge.push(diagonal);
                    diagonal += 1;
                }
            }
        }
        start += size;
    }
    Ok(topology)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pentagon_fans_into_a_quadrilateral_and_a_triangle_sharing_a_diagonal() {
        let found = face_topology(&[5, 4], true).unwrap();
        assert_eq!(found.corner_vert, vec![0, 1, 2, 3, 0, 3, 4, 5, 6, 7, 8]);
        assert_eq!(found.face_starts, vec![0, 4, 7]);
        // The outline's nine edges (each corner to the next of its polygon), then the pentagon's one diagonal
        let outline = [0, 1, 1, 2, 2, 3, 3, 4, 4, 0, 5, 6, 6, 7, 7, 8, 8, 5];
        assert_eq!(found.edges[..18], outline);
        assert_eq!(found.edges[18..], [0, 3]);
        assert_eq!(found.corner_edge, vec![0, 1, 2, 9, 9, 3, 4, 5, 6, 7, 8]);
        // Not fanned: each polygon as it is
        let plain = face_topology(&[5, 4], false).unwrap();
        assert_eq!(plain.corner_vert, (0..9).collect::<Vec<i32>>());
        assert_eq!(plain.face_starts, vec![0, 5]);
        assert_eq!(plain.corner_edge, (0..9).collect::<Vec<i32>>());
        assert_eq!(plain.edges, outline);
        assert!(face_topology(&[2], true).is_err());
    }

    #[test]
    fn every_corners_edge_joins_it_to_the_next_of_its_face_and_no_edge_twice() {
        // Polygons of 3 to 12 corners, both ways (a small generator of our own: the same every run)
        let mut state = 12345u64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) as i64
        };
        let sizes: Vec<i64> = (0..2000).map(|_| 3 + next() % 10).collect();
        for fan in [false, true] {
            let found = face_topology(&sizes, fan).unwrap();
            let faces = found.face_starts.len();
            let mut used = vec![false; found.edges.len() / 2];
            for f in 0..faces {
                let start = found.face_starts[f] as usize;
                let end = if f + 1 < faces { found.face_starts[f + 1] as usize } else { found.corner_vert.len() };
                assert!((3..=if fan { 4 } else { 12 }).contains(&(end - start)));
                for c in start..end {
                    let to = if c + 1 < end { c + 1 } else { start };
                    let e = found.corner_edge[c] as usize;
                    let mut pair = [found.edges[2 * e], found.edges[2 * e + 1]];
                    let mut want = [found.corner_vert[c], found.corner_vert[to]];
                    pair.sort();
                    want.sort();
                    assert_eq!(pair, want, "fan {fan}: face {f}'s corner {c}");
                    used[e] = true;
                }
            }
            assert!(used.iter().all(|&u| u), "fan {fan}: an edge no face uses");
            let mut pairs: Vec<[i32; 2]> =
                found.edges.chunks_exact(2).map(|e| [e[0].min(e[1]), e[0].max(e[1])]).collect();
            pairs.sort();
            pairs.dedup();
            assert_eq!(pairs.len(), found.edges.len() / 2, "fan {fan}: an edge twice");
            assert_eq!(found.corner_vert.len(), found.corner_edge.len());
        }
    }

    fn square(low: f64, high: f64) -> Vec<f64> {
        vec![low, low, 0.0, high, low, 0.0, high, high, 0.0, low, high, 0.0]
    }

    fn area(corners: &[f64], count: usize) -> f64 {
        (0..count)
            .map(|k| {
                let (a, b) = (&corners[3 * k..], &corners[3 * ((k + 1) % count)..]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            / 2.0
    }

    /// Every piece's corners, each of `d` numbers
    fn each<'a>(corners: &'a [f64], sizes: &[i64], d: usize) -> Vec<&'a [f64]> {
        let mut at = 0;
        let pieces = sizes.iter().map(|&count| {
            at += count as usize * d;
            &corners[at - count as usize * d..at]
        });
        pieces.collect()
    }

    #[test]
    fn small_polygons_are_left_alone() {
        let found = split_near_flat(square(10.0, 11.0), vec![4], 3, [0.0; 3], 1.0, 4.0).unwrap();
        assert_eq!(found, (square(10.0, 11.0), vec![4], vec![0]));
    }

    #[test]
    fn a_big_square_is_cut_small_near_the_middle_and_keeps_its_area() {
        let (corners, sizes, rows) = split_near_flat(square(-100.0, 100.0), vec![4], 3, [0.0; 3], 1.0, 4.0).unwrap();
        assert!(sizes.len() > 16);
        assert!(rows.len() == sizes.len() && rows.iter().all(|&r| r == 0));
        let mut total = 0.0;
        for (piece, &count) in each(&corners, &sizes, 3).into_iter().zip(&sizes) {
            assert!(count >= 3);
            total += area(piece, count as usize);
            // No piece is far bigger than its distance from the middle
            let xs = piece.chunks_exact(3).map(|c| c[0]);
            let (low, high) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| (l.min(x), h.max(x)));
            assert!(high - low <= 4.0 * low.abs().max(high.abs()).max(1.0));
        }
        assert!((total - 200.0 * 200.0).abs() < 1e-6);
    }

    #[test]
    fn carried_coordinates_are_interpolated() {
        // A fourth coordinate equal to x stays equal to x on every corner the cuts add
        let mut points = Vec::new();
        for corner in square(-50.0, 50.0).chunks_exact(3) {
            points.extend_from_slice(corner);
            points.push(corner[0]);
        }
        let (corners, sizes, _) = split_near_flat(points, vec![4], 4, [0.0; 3], 1.0, 4.0).unwrap();
        assert!(sizes.len() > 1, "nothing was cut");
        for corner in corners.chunks_exact(4) {
            assert!((corner[0] - corner[3]).abs() < 1e-9);
        }
    }

    #[test]
    fn bad_shapes_are_refused() {
        assert!(split_near_flat(vec![0.0; 11], vec![4], 3, [0.0; 3], 1.0, 4.0).is_err());
        assert!(split_near_flat(square(0.0, 1.0), vec![5], 3, [0.0; 3], 1.0, 4.0).is_err());
        assert!(split_near_flat(square(0.0, 1.0), vec![5, -1], 3, [0.0; 3], 1.0, 4.0).is_err());
        assert!(split_near_flat(square(0.0, 1.0), vec![4], 2, [0.0; 3], 1.0, 4.0).is_err());
    }

    #[test]
    fn polygons_of_mixed_sizes_are_each_cut_as_if_alone() {
        // Squares, triangles and a pentagon, small and far, big and near (cut), with a fourth number carried along
        let mut polygons = Vec::new();
        let shapes: [(f64, f64, usize); 6] =
            [(0.0, 1.0, 4), (-50.0, 80.0, 4), (30.0, 31.0, 3), (-200.0, 5.0, 5), (2.0, 2.5, 3), (-9.0, 9.0, 4)];
        for &(low, high, count) in &shapes {
            let corner = |k: usize| {
                let angle = std::f64::consts::TAU * k as f64 / count as f64;
                let (c, r) = ((low + high) / 2.0, (high - low) / 2.0);
                [c + r * angle.cos(), c + r * angle.sin(), 0.25 * c, k as f64]
            };
            polygons.push((0..count).flat_map(corner).collect::<Vec<f64>>());
        }
        let sizes: Vec<i64> = shapes.iter().map(|&(_, _, count)| count as i64).collect();
        let middle = [1.0, -2.0, 0.5];
        let (corners, piece_sizes, rows) =
            split_near_flat(polygons.concat(), sizes.clone(), 4, middle, 0.5, 4.0).unwrap();
        let pieces = each(&corners, &piece_sizes, 4);
        let mut cut = 0;
        for (row, polygon) in polygons.iter().enumerate() {
            let (alone, alone_sizes, _) =
                split_near_flat(polygon.clone(), vec![sizes[row]], 4, middle, 0.5, 4.0).unwrap();
            let own: Vec<&[f64]> =
                pieces.iter().zip(&rows).filter(|&(_, &r)| r == row as i64).map(|(&piece, _)| piece).collect();
            assert_eq!(own, each(&alone, &alone_sizes, 4), "polygon {row}");
            cut += (own.len() > 1) as usize;
        }
        assert!((2..shapes.len()).contains(&cut), "{cut} of {} polygons cut", shapes.len());
        // Those left whole first, in their order
        let whole: Vec<i64> = rows.iter().copied().take(shapes.len() - cut).collect();
        assert!(whole.is_sorted() && whole.iter().all(|&r| rows.iter().filter(|&&other| other == r).count() == 1));
    }
}
