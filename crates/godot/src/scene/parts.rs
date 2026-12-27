//! A scene's big mesh cut into parts near each other in space, each drawn as a mesh of its own (shapes.rs). The renderer
//! chooses a mesh's level of detail by how near its box is, and leaves it out only if its box is out of the view: one
//! that goes all round the camera (a tunnel, a shell, a Blender Array of thousands of copies) was drawn whole and at its
//! finest, the far side and what's behind the camera too.
//!
//! What hangs together stays together where it can: a mesh of many loose pieces is cut between them, and only a piece
//! too big for a part is cut through. No crack shows there: a level of detail keeps a mesh's open edges as they are.

use eternal_return_engine::hash::{Map, map_with};
use godot::builtin::{Vector3, Vector3Axis};

/// What stays in one part: its triangles, one after another in Pieces::triangles, and its middle
#[derive(Clone, Copy)]
struct Piece {
    first: u32,
    count: u32,
    middle: Vector3,
}

/// A mesh's pieces, and its triangles in their order
struct Pieces {
    all: Vec<Piece>,
    triangles: Vec<u32>,
}

/// The triangles (three corners each, of these places) in parts of `most` at the most, but for pieces all about one
/// middle, which no cut would tell apart: each part's own corners in turn, of the same list
pub(super) fn parts(places: &[Vector3], indices: &[i32], most: usize) -> Vec<Vec<i32>> {
    let triangles = indices.as_chunks::<3>().0;
    if triangles.len() <= most {
        return vec![indices.to_vec()];
    }
    let Pieces { mut all, triangles: order } = pieces(places, triangles, most);
    let (mut spans, mut made) = (vec![(0, all.len())], Vec::new());
    while let Some((start, end)) = spans.pop() {
        match halves(&mut all[start..end], most) {
            Some(at) => spans.extend([(start + at, end), (start, start + at)]),
            None => {
                let own = all[start..end].iter().flat_map(|p| &order[p.first as usize..][..p.count as usize]);
                // (in the order the mesh had them: the renderer's cache of corners likes it)
                let mut own: Vec<u32> = own.copied().collect();
                own.sort_unstable();
                made.push(own.into_iter().flat_map(|t| triangles[t as usize]).collect());
            }
        }
    }
    made
}

/// Pieces parted along the longest way their middles reach, and where, so each half has about as many triangles: None
/// if they're few enough for one part, or have all one middle
fn halves(pieces: &mut [Piece], most: usize) -> Option<usize> {
    let count = |pieces: &[Piece]| pieces.iter().map(|p| p.count as usize).sum::<usize>();
    let all = count(pieces);
    if all <= most || pieces.len() < 2 {
        return None;
    }
    let first = pieces[0].middle;
    let (low, high) = pieces.iter().fold((first, first), |(l, h), p| (l.coord_min(p.middle), h.coord_max(p.middle)));
    let reach = high - low;
    // (max_axis() has none for a cube, two of its ways being as long)
    let axis =
        [Vector3Axis::X, Vector3Axis::Y, Vector3Axis::Z].into_iter().max_by(|&a, &b| reach[a].total_cmp(&reach[b]))?;
    if reach[axis] <= 0.0 {
        return None;
    }
    // The span that the half is in, halved itself until it's one piece: a few looks at each piece, where sorting them
    // all, again for every cut, took a mesh of two million triangles three seconds
    let (mut from, mut to, mut before) = (0, pieces.len(), 0);
    while to - from > 1 {
        let middle = (to - from) / 2;
        let along = |a: &Piece, b: &Piece| a.middle[axis].total_cmp(&b.middle[axis]);
        pieces[from..to].select_nth_unstable_by(middle, along);
        let nearer = count(&pieces[from..from + middle]);
        if 2 * (before + nearer) >= all {
            to = from + middle;
        } else {
            from += middle;
            before += nearer;
        }
    }
    Some(to.min(pieces.len() - 1))
}

/// Which loose piece each of these triangles is of, given by the places of their corners, so many in all: the number of
/// one of its places. Those that share a place are of one
pub(super) fn loose(places: usize, triangles: impl Iterator<Item = [u32; 3]> + Clone) -> Vec<u32> {
    // Which place each hangs together with (the root of a tree of them)
    let mut over: Vec<u32> = (0..places as u32).collect();
    fn root(over: &mut [u32], mut p: u32) -> u32 {
        while over[p as usize] != p {
            over[p as usize] = over[over[p as usize] as usize];
            p = over[p as usize];
        }
        p
    }
    for t in triangles.clone() {
        let [a, b, c] = t.map(|p| root(&mut over, p));
        over[b as usize] = a;
        let c = root(&mut over, c);
        over[c as usize] = a;
    }
    triangles.map(|t| root(&mut over, t[0])).collect()
}

/// What of a mesh stays together: each loose piece of it (its triangles share corners' places), or, of one that's more
/// than a part, each triangle
fn pieces(places: &[Vector3], triangles: &[[i32; 3]], most: usize) -> Pieces {
    // Each corner's place
    let mut at: Map<[u32; 3], u32> = map_with(places.len());
    // (+ 0.0: -0 and 0 the same)
    let welded: Vec<u32> = (places.iter())
        .map(|p| {
            let next = at.len() as u32;
            *at.entry([p.x, p.y, p.z].map(|x| (x + 0.0).to_bits())).or_insert(next)
        })
        .collect();
    // How many triangles each root has, then where its own start among all in the pieces' order
    let roots = loose(at.len(), triangles.iter().map(|t| t.map(|i| welded[i as usize])));
    let mut counts = vec![0u32; at.len()];
    roots.iter().for_each(|&r| counts[r as usize] += 1);
    let mut next = 0;
    let firsts: Vec<u32> = (counts.iter())
        .map(|count| {
            next += count;
            next - count
        })
        .collect();
    let mut order = vec![0; triangles.len()];
    let mut ends = firsts.clone();
    for (t, &r) in roots.iter().enumerate() {
        order[ends[r as usize] as usize] = t as u32;
        ends[r as usize] += 1;
    }
    let middle = |t: u32| {
        let [a, b, c] = triangles[t as usize].map(|i| places[i as usize]);
        (a + b + c) / 3.0
    };
    let mut all = Vec::new();
    for (first, count) in firsts.into_iter().zip(counts).filter(|(_, count)| *count > 0) {
        let own = &order[first as usize..][..count as usize];
        if count as usize > most {
            all.extend(own.iter().zip(first..).map(|(&t, first)| Piece { first, count: 1, middle: middle(t) }));
        } else {
            let middle = own.iter().fold(Vector3::ZERO, |sum, &t| sum + middle(t)) / count as f32;
            all.push(Piece { first, count, middle });
        }
    }
    Pieces { all, triangles: order }
}

/// The corners that these triangles use, once each, and the triangles over them
pub(super) fn own_corners(indices: &[i32]) -> (Vec<usize>, Vec<i32>) {
    let mut own: Map<i32, i32> = map_with(indices.len() / 4);
    let mut corners = Vec::new();
    let over = (indices.iter())
        .map(|&i| {
            *own.entry(i).or_insert_with(|| {
                corners.push(i as usize);
                corners.len() as i32 - 1
            })
        })
        .collect();
    (corners, over)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square of n by n cells in the plane z = 0 at x, two triangles each
    fn sheet(places: &mut Vec<Vector3>, indices: &mut Vec<i32>, n: i32, x: f32) {
        let first = places.len() as i32;
        for i in 0..=n {
            for j in 0..=n {
                places.push(Vector3::new(x + i as f32 / n as f32, j as f32 / n as f32, 0.0));
            }
        }
        for i in 0..n {
            for j in 0..n {
                let at = first + i * (n + 1) + j;
                indices.extend([at, at + 1, at + n + 1, at + 1, at + n + 2, at + n + 1]);
            }
        }
    }

    fn sorted(parts: &[Vec<i32>]) -> Vec<[i32; 3]> {
        let mut all: Vec<[i32; 3]> = parts.iter().flat_map(|p| p.as_chunks::<3>().0.iter().copied()).collect();
        all.sort_unstable();
        all
    }

    #[test]
    fn every_triangle_is_in_one_part_and_no_part_is_too_big() {
        let (mut places, mut indices) = (Vec::new(), Vec::new());
        sheet(&mut places, &mut indices, 40, 0.0);
        let parts = parts(&places, &indices, 500);
        assert!(parts.len() >= 7 && parts.iter().all(|p| p.len() <= 3 * 500 && p.len() >= 3 * 150));
        assert_eq!(sorted(&parts), sorted(&[indices]));
    }

    #[test]
    fn a_mesh_is_cut_between_its_loose_pieces() {
        let (mut places, mut indices) = (Vec::new(), Vec::new());
        for k in 0..20 {
            sheet(&mut places, &mut indices, 5, 3.0 * k as f32);
        }
        let parts = parts(&places, &indices, 200);
        assert_eq!(parts.len(), 8);
        // (each piece's 50 triangles in one part)
        assert!(parts.iter().all(|p| p.len() % 150 == 0));
        assert_eq!(sorted(&parts), sorted(&[indices]));
    }

    #[test]
    fn shells_about_one_middle_and_a_small_mesh_stay_whole() {
        let (mut places, mut indices) = (Vec::new(), Vec::new());
        sheet(&mut places, &mut indices, 5, 0.0);
        assert_eq!(parts(&places, &indices, 50), vec![indices.clone()]);
        let one = places.clone();
        for k in 1..4 {
            let first = places.len() as i32;
            let size = (k + 1) as f32;
            places.extend(one.iter().map(|&p| (p - Vector3::new(0.5, 0.5, 0.0)) * size + Vector3::new(0.5, 0.5, 0.0)));
            let own: Vec<i32> = indices[..150].iter().map(|i| i + first).collect();
            indices.extend(own);
        }
        let parts = parts(&places, &indices, 60);
        assert_eq!(sorted(&parts), sorted(&[indices]));
    }

    #[test]
    fn a_part_has_only_the_corners_it_uses() {
        let (corners, over) = own_corners(&[7, 3, 9, 9, 3, 4]);
        assert_eq!((corners, over), (vec![7, 3, 9, 4], vec![0, 1, 2, 2, 1, 3]));
    }
}
