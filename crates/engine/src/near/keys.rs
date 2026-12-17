//! A level's corners' and edges' keys told apart and numbered (out of near.rs: the code review's split of 16 December
//! 2026, moved as they were, their tests with them): distinct() and first_seen() over any keys, the corners' keys
//! packed in a u128 where they fit, and finish()'s buckets by corner number.

use super::*;

/// The distinct keys among `keys` (whole-number keys), in order: each key's distinct one's number, and each distinct
/// one's first row.
pub(super) fn distinct<K: Ord + Clone + std::hash::Hash>(keys: &[K]) -> (Vec<usize>, Vec<usize>) {
    // Each key's first row by a hash, then only the distinct keys sorted (a corner's three or four copies sorted
    // with it were a third of a smooth map's corner finding)
    // (the keys copied into the map, not referred to: a probe compared keys through their references, a jump to the
    // key's own place each, most of a smooth map's level lay-out, 16 December 2026)
    let mut seen: Map<K, usize> = map_with(keys.len());
    let mut firsts: Vec<usize> = Vec::new();
    let provisional: Vec<usize> = keys
        .iter()
        .enumerate()
        .map(|(row, key)| {
            *seen.entry(key.clone()).or_insert_with(|| {
                firsts.push(row);
                firsts.len() - 1
            })
        })
        .collect();
    // (sorted as copies beside their numbers, together in memory: each comparison through firsts and keys was a
    // jump to two far places, a third of a smooth map's level lay-out, 15 December 2026; the keys are distinct, so
    // the order is the same)
    let mut sorted: Vec<(K, usize)> = firsts.iter().enumerate().map(|(p, &row)| (keys[row].clone(), p)).collect();
    sorted.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    let order: Vec<usize> = sorted.into_iter().map(|(_, p)| p).collect();
    let mut rank = vec![0usize; firsts.len()];
    for (r, &p) in order.iter().enumerate() {
        rank[p] = r;
    }
    let number = provisional.iter().map(|&p| rank[p]).collect();
    let first = order.iter().map(|&p| firsts[p]).collect();
    (number, first)
}

/// Each key's first row's number among the first rows (in the order they come), and the first rows
pub(super) fn first_seen<K: Eq + Clone + std::hash::Hash>(keys: &[K]) -> (Vec<usize>, Vec<usize>) {
    let mut first: Map<K, usize> = map_with(keys.len());
    let mut own = Vec::new();
    let copy_of = keys
        .iter()
        .enumerate()
        .map(|(c, key)| {
            *first.entry(key.clone()).or_insert_with(|| {
                own.push(c);
                own.len() - 1
            })
        })
        .collect();
    (copy_of, own)
}

/// The corners' keys (a face group, or a face: Copies::new(), and a ring element) each packed in a u128 in the same
/// order (the group's or face's 16 bits, then
/// each coordinate's 28, offset), where they all fit: distinct() of them gives what it gives of the keys, its map a
/// third the size (a 300,000-copy level's corners 12 to 6.6 ms on the Mac: a smooth Darb torus level's lay-out was a
/// third its map of the 40-byte keys, 16 December 2026). None where any doesn't fit.
pub(super) fn packed_corners(keys: &[(i64, [i64; 4])]) -> Option<Vec<u128>> {
    const HALF: i64 = 1 << 27;
    keys.iter()
        .map(|&(group, z)| {
            if !(0..1 << 16).contains(&group) || z.iter().any(|&v| !(-HALF..HALF).contains(&v)) {
                return None;
            }
            Some(z.iter().fold(group as u128, |packed, &v| (packed << 28) | (v + HALF) as u128))
        })
        .collect()
}

/// Each (corner, face) of the `held` copies once, its first copy (an index into held), in (corner, face) order:
/// distinct()'s firsts for those keys, made by the corners' numbers (0..count) in buckets, each corner's few faces
/// sorted. distinct()'s map and sort of all of them were most of a smooth map's level lay-out (finish() 21 to 30 ms a
/// level of 45,000 to 95,000 corners on the Mac, 16 December 2026).
pub(super) fn first_of_each_face(held: &[usize], vertex_of: &[i64], face: &[i64], count: usize) -> Vec<usize> {
    if held.iter().any(|&c| vertex_of[c] < 0 || vertex_of[c] as usize >= count) {
        let keys: Vec<(i64, i64)> = held.iter().map(|&c| (vertex_of[c], face[c])).collect();
        return distinct(&keys).1;
    }
    let mut start = vec![0usize; count + 1];
    for &c in held {
        start[vertex_of[c] as usize + 1] += 1;
    }
    for v in 0..count {
        start[v + 1] += start[v];
    }
    let mut fill = start.clone();
    let mut rows = vec![0usize; held.len()];
    for (i, &c) in held.iter().enumerate() {
        let v = vertex_of[c] as usize;
        rows[fill[v]] = i;
        fill[v] += 1;
    }
    let mut out = Vec::with_capacity(held.len());
    let mut faces: Vec<(i64, usize)> = Vec::new();
    for v in 0..count {
        faces.clear();
        // (a corner's copies in held's order: the first of each face is the one kept)
        for &i in &rows[start[v]..start[v + 1]] {
            let f = face[held[i]];
            if !faces.iter().any(|&(g, _)| g == f) {
                faces.push((f, i));
            }
        }
        faces.sort_unstable_by_key(|&(f, _)| f);
        out.extend(faces.iter().map(|&(_, i)| i));
    }
    out
}

/// The legs' edges once each, as [least, most], sorted: distinct()'s, made by their least ends (0..count) in buckets,
/// each corner's few other ends sorted (first_of_each_face()'s way)
pub(super) fn edges_once(legs: &[[i64; 2]], count: usize) -> Vec<[i64; 2]> {
    if legs.iter().flatten().any(|&c| c < 0 || c as usize >= count) {
        let sorted: Vec<[i64; 2]> = legs.iter().map(|l| [l[0].min(l[1]), l[0].max(l[1])]).collect();
        let (_number, first) = distinct(&sorted);
        return first.iter().map(|&i| sorted[i]).collect();
    }
    let mut start = vec![0usize; count + 1];
    for l in legs {
        start[l[0].min(l[1]) as usize + 1] += 1;
    }
    for a in 0..count {
        start[a + 1] += start[a];
    }
    let mut fill = start.clone();
    let mut ends = vec![0i64; legs.len()];
    for l in legs {
        let a = l[0].min(l[1]) as usize;
        ends[fill[a]] = l[0].max(l[1]);
        fill[a] += 1;
    }
    let mut out = Vec::with_capacity(legs.len());
    for a in 0..count {
        let these = &mut ends[start[a]..start[a + 1]];
        these.sort_unstable();
        let mut last = None;
        for &b in these.iter() {
            if last != Some(b) {
                out.push([a as i64, b]);
                last = Some(b);
            }
        }
    }
    out
}

#[cfg(test)]
mod packed_tests {
    use super::*;

    /// distinct() of the corners' keys packed (packed_corners()) gives what it gives of the keys themselves: random
    /// keys, the packing's edge values among them, each seen a few times
    #[test]
    fn packed_corners_number_as_the_keys_do() {
        let mut seed = 5u64;
        let mut next = |m: i64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 20) as i64).rem_euclid(m)
        };
        let edge = [-(1i64 << 27), (1 << 27) - 1, -1, 0, 1];
        let corners: Vec<(i64, [i64; 4])> = (0..8_000)
            .map(|k| {
                let mut z = [0i64; 4].map(|_| next(1 << 28) - (1 << 27));
                if k % 7 == 0 {
                    z[k % 4] = edge[k % edge.len()];
                }
                (if k % 11 == 0 { 65_535 } else { next(40) }, z)
            })
            .collect();
        let keys: Vec<(i64, [i64; 4])> = (0..30_000).map(|_| corners[next(8_000) as usize]).collect();
        let packed = packed_corners(&keys).expect("in range");
        assert_eq!(distinct(&keys), distinct(&packed));
        assert_eq!(first_seen(&keys), first_seen(&packed));
    }

    /// finish()'s first_of_each_face() and edges_once() give what distinct() gives of the same keys: corners in
    /// buckets by number, each one's few faces or ends sorted; and their fallbacks (a corner out of 0..count) too
    #[test]
    fn finish_buckets_are_distinct() {
        let mut seed = 9u64;
        let mut next = |m: i64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 20) as i64).rem_euclid(m)
        };
        let count = 500usize;
        let copies = 3_000usize;
        let vertex_of: Vec<i64> = (0..copies).map(|c| if c % 13 == 0 { -1 } else { next(count as i64) }).collect();
        let face: Vec<i64> = (0..copies).map(|_| next(9)).collect();
        let held: Vec<usize> = (0..copies).filter(|&c| vertex_of[c] >= 0).collect();
        let keys: Vec<(i64, i64)> = held.iter().map(|&c| (vertex_of[c], face[c])).collect();
        assert_eq!(first_of_each_face(&held, &vertex_of, &face, count), distinct(&keys).1);
        let legs: Vec<[i64; 2]> = (0..4_000).map(|_| [next(count as i64), next(count as i64)]).collect();
        let sorted: Vec<[i64; 2]> = legs.iter().map(|l| [l[0].min(l[1]), l[0].max(l[1])]).collect();
        let (_, first) = distinct(&sorted);
        let want: Vec<[i64; 2]> = first.iter().map(|&i| sorted[i]).collect();
        assert_eq!(edges_once(&legs, count), want);
        // (a corner past count: the fallbacks, distinct() itself)
        assert_eq!(edges_once(&legs, count / 2), want);
        let mut past = vertex_of.clone();
        past[1] = count as i64 + 3;
        let held_past: Vec<usize> = (0..copies).filter(|&c| past[c] >= 0).collect();
        let keys_past: Vec<(i64, i64)> = held_past.iter().map(|&c| (past[c], face[c])).collect();
        assert_eq!(first_of_each_face(&held_past, &past, &face, count), distinct(&keys_past).1);
        // (out of range: none)
        assert!(packed_corners(&[(0, [1 << 27, 0, 0, 0])]).is_none());
        assert!(packed_corners(&[(65_536, [0, 0, 0, 0])]).is_none());
        assert!(packed_corners(&[(-1, [0, 0, 0, 0])]).is_none());
    }
}
