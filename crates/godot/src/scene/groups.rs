//! A big mesh's triangles sent to be drawn in small groups, near each other and looking nearly one way, so those nobody
//! can see aren't: out of the view, or turned away in what's drawn from one side. A mesh is one draw, all of it sent if
//! any of it's in the view, and the headset's GPU takes some 2 to 3 ms a frame for a million triangles that it then
//! finds to be off the picture or turned away: of six scenes' it was 60 to 80% (1 January 2027). An object and its
//! outlines draw the same triangles, those that look at the eye in the one and those that look away in the other, so
//! half were sent for nothing even in full view.
//!
//! A group is a run of its surface's indices, and one that's not to be seen is written over with one corner's, as the
//! floor's pieces are (floor_view.rs says why, and what it costs). Only of a mesh's finest level: a coarser one's
//! indices can't be written to, and what's drawn by it is few triangles.

use crate::mesh_data::Piece;
use godot::builtin::{PackedByteArray, PackedFloat32Array, PackedInt32Array, VarArray, Vector3};
use godot::classes::ArrayMesh;
use godot::meta::ToGodot;
use godot::obj::Gd;
use std::ops::Range;

/// The most triangles of a cell: what's near each other, in the view or out of it together
const CELL: usize = 512;
/// Triangles of a cell that look this near one way (the cosine of what's between each and the first of them: 20 degrees)
/// are a group; but for groups of fewer triangles than this, which are one that looks no way
const ALIKE: f32 = 0.94;
const LEAST: usize = 16;
/// How many corners a GPU keeps worked out, for the order that a group's triangles are in
const KEPT: usize = 16;

/// The mark of a mesh that's sent in groups: what they are (keep())
const GROUPS: &str = "groups";

/// A group of a surface's triangles: its run of indices and the ball about it; the way its triangles look on average,
/// the tangent of the most that one's off that, and from where to where their middles are along it
#[derive(Clone, Copy)]
pub(super) struct Group {
    pub piece: Piece,
    pub way: [f32; 3],
    pub off: f32,
    pub low: f32,
    pub high: f32,
}

/// A surface's triangles in groups, those in cells
#[derive(Clone, Default)]
pub(super) struct Made {
    pub indices: Vec<i32>,
    groups: Vec<Group>,
    /// How many groups each cell has, and its box: the middle, and how far it reaches each way
    cells: Vec<(usize, [f32; 6])>,
}

pub(super) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(v: [f32; 3]) -> Option<[f32; 3]> {
    let long = dot(v, v).sqrt();
    (long > 0.0 && long.is_finite()).then(|| v.map(|x| x / long))
}

/// The box about some places: its middle, and how far it reaches each way (a little over, for the sums' rounding)
fn boxed(places: impl Iterator<Item = Vector3>) -> [f32; 6] {
    let none = (Vector3::splat(f32::INFINITY), Vector3::splat(f32::NEG_INFINITY));
    let (low, high) = places.fold(none, |(low, high), p| (low.coord_min(p), high.coord_max(p)));
    let (middle, reach) = (low + 0.5 * (high - low), 0.50001 * (high - low));
    let rounded = 1e-6 * (middle.x.abs() + middle.y.abs() + middle.z.abs());
    [middle.x, middle.y, middle.z, reach.x + rounded, reach.y + rounded, reach.z + rounded]
}

/// The ball about some places (a little over, for the sums' rounding)
fn ball(places: impl Iterator<Item = Vector3> + Clone) -> [f32; 4] {
    let (mut low, mut high) = (Vector3::splat(f32::INFINITY), Vector3::splat(f32::NEG_INFINITY));
    for p in places.clone() {
        (low, high) = (low.coord_min(p), high.coord_max(p));
    }
    let middle = low + 0.5 * (high - low);
    let reach = places.map(|p| p.distance_to(middle)).fold(0.0, f32::max);
    let rounded = 1e-6 * (middle.x.abs() + middle.y.abs() + middle.z.abs());
    [middle.x, middle.y, middle.z, 1.0001 * reach + rounded]
}

/// Triangles (their middles) halved across the widest way of them till each half is CELL or fewer: put in order in
/// place, the halves' ends in `ends`
fn halve(list: &mut [u32], middles: &[Vector3], first: usize, ends: &mut Vec<usize>) {
    if list.len() <= CELL {
        ends.push(first + list.len());
        return;
    }
    let of = |t: u32| middles[t as usize];
    let start = of(list[0]);
    let (low, high) = list.iter().fold((start, start), |(l, h), &t| (l.coord_min(of(t)), h.coord_max(of(t))));
    let reach = (high - low).to_array();
    let axis = (0..3).fold(0, |best, a| if reach[a] > reach[best] { a } else { best });
    let half = list.len() / 2;
    list.select_nth_unstable_by(half, |&a, &b| {
        of(a).to_array()[axis].total_cmp(&of(b).to_array()[axis]).then(a.cmp(&b))
    });
    let (near, far) = list.split_at_mut(half);
    halve(near, middles, first, ends);
    halve(far, middles, first + half, ends);
}

/// Triangles in an order that has the GPU work out few corners twice: round each corner in turn, the next one of those
/// just used that's likely to be kept still (Sander, Nehab and Barczak's Tipsify, 2007)
fn by_corners(triangles: &mut [[i32; 3]]) {
    // (the corners' numbers among these)
    let mut corners: Vec<i32> = triangles.as_flattened().to_vec();
    corners.sort_unstable();
    corners.dedup();
    let own: Vec<[usize; 3]> =
        triangles.iter().map(|t| t.map(|i| corners.binary_search(&i).expect("one of them"))).collect();
    let mut starts = vec![0; corners.len() + 1];
    own.as_flattened().iter().for_each(|&i| starts[i + 1] += 1);
    for i in 0..corners.len() {
        starts[i + 1] += starts[i];
    }
    let mut left: Vec<usize> = starts.windows(2).map(|two| two[1] - two[0]).collect();
    let (mut next, mut round) = (starts.clone(), vec![0; own.len() * 3]);
    for (t, corners) in own.iter().enumerate() {
        for &i in corners {
            round[next[i]] = t;
            next[i] += 1;
        }
    }
    let (mut out, mut done) = (Vec::with_capacity(own.len()), vec![false; own.len()]);
    let (mut used, mut now, mut before) = (vec![0; corners.len()], KEPT + 1, Vec::new());
    let (mut at, mut fresh) = (Some(0), 0);
    while let Some(about) = at {
        let from = before.len();
        for &t in &round[starts[about]..starts[about + 1]] {
            if std::mem::replace(&mut done[t], true) {
                continue;
            }
            out.push(triangles[t]);
            for i in own[t] {
                before.push(i);
                left[i] -= 1;
                if now - used[i] > KEPT {
                    used[i] = now;
                    now += 1;
                }
            }
        }
        // (the one longest kept that still will be when its triangles are done)
        let kept = |&i: &usize| if now - used[i] + 2 * left[i] <= KEPT { now - used[i] } else { 0 };
        at = before[from..].iter().copied().filter(|&i| left[i] > 0).max_by_key(kept);
        while at.is_none()
            && let Some(i) = before.pop()
        {
            at = Some(i).filter(|&i| left[i] > 0);
        }
        while at.is_none() && fresh < corners.len() {
            at = Some(fresh).filter(|&i| left[i] > 0);
            fresh += 1;
        }
    }
    triangles.copy_from_slice(&out);
}

impl Made {
    #[cfg(test)]
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    #[cfg(test)]
    pub fn cells(&self) -> &[(usize, [f32; 6])] {
        &self.cells
    }

    /// The surface `surface` of a mesh: triangles over these places
    pub fn new(places: &[Vector3], indices: &[i32], surface: u32) -> Made {
        let triangles = indices.as_chunks::<3>().0;
        let corners = |t: &[i32; 3]| t.map(|i| places[i as usize]);
        let middles: Vec<Vector3> = triangles.iter().map(|t| corners(t).into_iter().sum::<Vector3>() / 3.0).collect();
        // (Godot's are wound clockwise as they're seen; none, of one that is nothing)
        let ways: Vec<Option<[f32; 3]>> =
            (triangles.iter().map(corners)).map(|[a, b, c]| unit(super::flat::way([a, b, c]).to_array())).collect();
        let mut order: Vec<u32> = (0..triangles.len() as u32).collect();
        let mut ends = Vec::new();
        halve(&mut order, &middles, 0, &mut ends);
        let mut made = Made::default();
        let mut start = 0;
        for end in ends {
            let cell = &mut order[start..end];
            // (in the order the mesh had them)
            cell.sort_unstable();
            start = end;
            let mut alike: Vec<([f32; 3], Vec<u32>)> = Vec::new();
            let mut rest: Vec<u32> = Vec::new();
            for &t in &*cell {
                let Some(way) = ways[t as usize] else {
                    rest.push(t);
                    continue;
                };
                let nearest = alike.iter_mut().map(|(first, list)| (dot(*first, way), list));
                match nearest.filter(|(near, _)| *near >= ALIKE).max_by(|a, b| a.0.total_cmp(&b.0)) {
                    Some((_, list)) => list.push(t),
                    None => alike.push((way, vec![t])),
                }
            }
            let few = |list: &[u32]| list.len() < LEAST.min(cell.len());
            rest.extend(alike.extract_if(.., |(_, list)| few(list)).flat_map(|(_, list)| list));
            let count = made.groups.len();
            for (_, list) in &alike {
                made.group(list, true, (triangles, &middles, &ways), places, surface);
            }
            if !rest.is_empty() {
                made.group(&rest, false, (triangles, &middles, &ways), places, surface);
            }
            let own = cell.iter().flat_map(|&t| corners(&triangles[t as usize]));
            made.cells.push((made.groups.len() - count, boxed(own)));
        }
        made
    }

    /// These triangles a group; `alike`: they look nearly one way
    fn group(
        &mut self,
        list: &[u32],
        alike: bool,
        (triangles, middles, ways): (&[[i32; 3]], &[Vector3], &[Option<[f32; 3]>]),
        places: &[Vector3],
        surface: u32,
    ) {
        let mut own: Vec<[i32; 3]> = list.iter().map(|&t| triangles[t as usize]).collect();
        by_corners(&mut own);
        let of = own.as_flattened();
        let piece = Piece {
            surface,
            first: self.indices.len() as u32,
            count: of.len() as u32,
            ball: ball(of.iter().map(|&i| places[i as usize])),
        };
        self.indices.extend_from_slice(of);
        let mut group = Group { piece, way: [0.0; 3], off: f32::INFINITY, low: 0.0, high: 0.0 };
        let looks = || list.iter().filter_map(|&t| ways[t as usize]);
        let sum = looks().fold([0.0; 3], |sum, way| std::array::from_fn(|k| sum[k] + way[k]));
        if alike && let Some(way) = unit(sum) {
            let least = looks().map(|own| dot(own, way)).fold(1.0, f32::min);
            if least > 0.5 {
                let along = || list.iter().map(|&t| dot(middles[t as usize].to_array(), way));
                group.way = way;
                group.off = (1.0 - least * least).max(0.0).sqrt() / least;
                group.low = along().fold(f32::INFINITY, f32::min);
                group.high = along().fold(f32::NEG_INFINITY, f32::max);
            }
        }
        self.groups.push(group);
    }
}

/// A mesh's surfaces' groups kept with it, as its file's made: `corners`: how many each surface has
pub(super) fn keep(mesh: &mut Gd<ArrayMesh>, surfaces: &[(&Made, usize)]) {
    let (mut kept, mut runs, mut numbers) = (VarArray::new(), Vec::new(), Vec::new());
    let (mut cells, mut boxes) = (Vec::new(), Vec::new());
    for (made, corners) in surfaces {
        // (as the renderer has them: as few bytes as so many corners need)
        let bytes: Vec<u8> = if *corners <= 1 << 16 {
            made.indices.iter().flat_map(|&i| (i as u16).to_le_bytes()).collect()
        } else {
            made.indices.iter().flat_map(|i| i.to_le_bytes()).collect()
        };
        kept.push(&PackedByteArray::from(&bytes[..]).to_variant());
        for g in &made.groups {
            runs.extend([g.piece.surface, g.piece.first, g.piece.count].map(|n| n as i32));
            numbers.extend(g.piece.ball.into_iter().chain(g.way).chain([g.off, g.low, g.high]));
        }
        cells.extend(made.cells.iter().map(|&(n, _)| n as i32));
        boxes.extend(made.cells.iter().flat_map(|(_, about)| about));
    }
    kept.push(&PackedInt32Array::from(&runs[..]).to_variant());
    kept.push(&PackedFloat32Array::from(&numbers[..]).to_variant());
    kept.push(&PackedInt32Array::from(&cells[..]).to_variant());
    kept.push(&PackedFloat32Array::from(&boxes[..]).to_variant());
    mesh.set_meta(GROUPS, &kept.to_variant());
}

/// What keep() kept
pub(super) struct Kept {
    /// Each surface's indices with every group sent, and how many bytes one is
    pub indices: Vec<(Vec<u8>, usize)>,
    pub groups: Vec<Group>,
    /// Each cell's box and groups
    pub cells: Vec<([f32; 6], Range<usize>)>,
}

/// What was kept with a mesh: None if it isn't to be sent in groups
pub(super) fn kept(mesh: &Gd<ArrayMesh>) -> Option<Kept> {
    let kept: VarArray = mesh.has_meta(GROUPS).then(|| mesh.get_meta(GROUPS))?.try_to().ok()?;
    let surfaces = kept.len().checked_sub(4)?;
    let mut indices = Vec::new();
    for s in 0..surfaces {
        let bytes: PackedByteArray = kept.at(s).try_to().ok()?;
        indices.push((bytes.to_vec(), if mesh.surface_get_array_len(s as i32) <= 1 << 16 { 2 } else { 4 }));
    }
    let runs: PackedInt32Array = kept.at(surfaces).try_to().ok()?;
    let numbers: PackedFloat32Array = kept.at(surfaces + 1).try_to().ok()?;
    let counts: PackedInt32Array = kept.at(surfaces + 2).try_to().ok()?;
    let boxes: PackedFloat32Array = kept.at(surfaces + 3).try_to().ok()?;
    let groups: Vec<Group> = (runs.as_slice().as_chunks::<3>().0.iter())
        .zip(numbers.as_slice().as_chunks::<10>().0)
        .map(|(&run, &[x, y, z, reach, a, b, c, off, low, high])| {
            let [surface, first, count] = run.map(|n| n as u32);
            Group { piece: Piece { surface, first, count, ball: [x, y, z, reach] }, way: [a, b, c], off, low, high }
        })
        .collect();
    let mut from = 0;
    let cells = (boxes.as_slice().as_chunks::<6>().0.iter().zip(counts.as_slice()))
        .map(|(about, &count)| {
            let own = from..from + count as usize;
            from = own.end;
            (*about, own)
        })
        .collect();
    let sound = groups.iter().all(|Group { piece, .. }| {
        let own = indices.get(piece.surface as usize);
        piece.count > 0 && own.is_some_and(|(own, wide)| (piece.first + piece.count) as usize * wide <= own.len())
    });
    (sound && from == groups.len()).then_some(Kept { indices, groups, cells })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A ball of so many squares round and half as many up, its triangles wound as Godot's
    pub fn round(squares: usize) -> (Vec<Vector3>, Vec<i32>) {
        let (round, up) = (squares, squares / 2);
        let angle = |k: usize, of: usize| std::f32::consts::PI * k as f32 / of as f32;
        let place = |i: usize, j: usize| {
            let ((across, height), (x, y)) = (angle(j, up).sin_cos(), (2.0 * angle(i, round)).sin_cos());
            Vector3::new(across * x, height, across * y)
        };
        let places = (0..=up).flat_map(|j| (0..round).map(move |i| place(i, j))).collect();
        let at = |i: usize, j: usize| (j * round + i % round) as i32;
        let square = |i, j| [at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
        let indices: Vec<i32> = (0..up).flat_map(|j| (0..round).flat_map(move |i| square(i, j))).collect();
        (places, indices)
    }

    fn sorted(indices: &[i32]) -> Vec<[i32; 3]> {
        // (each from its lowest corner on, so wound the same way)
        let turned = |t: &[i32; 3]| {
            let least = (0..3).min_by_key(|&k| t[k]).unwrap();
            [t[least], t[(least + 1) % 3], t[(least + 2) % 3]]
        };
        let mut all: Vec<[i32; 3]> = indices.as_chunks::<3>().0.iter().map(turned).collect();
        all.sort_unstable();
        all
    }

    #[test]
    fn every_triangle_is_in_one_group_and_every_group_holds_its_own() {
        let (places, indices) = round(128);
        let made = Made::new(&places, &indices, 1);
        assert_eq!(sorted(&made.indices), sorted(&indices));
        let mut first = 0;
        for g in &made.groups {
            assert_eq!((g.piece.surface, g.piece.first), (1, first));
            first += g.piece.count;
            let own = &made.indices[g.piece.first as usize..first as usize];
            let [x, y, z, reach] = g.piece.ball;
            for t in own.as_chunks::<3>().0 {
                let corners = t.map(|i| places[i as usize]);
                assert!(corners.iter().all(|p| p.distance_to(Vector3::new(x, y, z)) <= reach));
                if g.off == f32::INFINITY {
                    continue;
                }
                let middle = corners.into_iter().sum::<Vector3>() / 3.0;
                let along = dot(middle.to_array(), g.way);
                assert!((g.low..=g.high).contains(&along), "{} to {}: {along}", g.low, g.high);
                // (the tangent of how far it's turned from the group's way)
                let way = crate::scene::flat::way(corners).to_array();
                if let Some(way) = unit(way) {
                    let near = dot(way, g.way);
                    assert!((1.0 - near * near).max(0.0).sqrt() / near <= g.off + 1e-3);
                }
            }
        }
        assert_eq!(first as usize, indices.len());
        let mut from = 0;
        for (count, [x, y, z, wide, high, long]) in &made.cells {
            let mut triangles = 0;
            for g in &made.groups[from..from + count] {
                triangles += g.piece.count / 3;
                for &i in &made.indices[g.piece.first as usize..(g.piece.first + g.piece.count) as usize] {
                    let p = places[i as usize] - Vector3::new(*x, *y, *z);
                    assert!(p.x.abs() <= *wide && p.y.abs() <= *high && p.z.abs() <= *long);
                }
            }
            assert!(triangles as usize <= CELL);
            from += count;
        }
        assert_eq!(from, made.groups.len());
    }

    #[test]
    fn a_groups_triangles_share_their_corners_while_they_are_kept() {
        let (_, indices) = round(64);
        let mut triangles = indices.as_chunks::<3>().0.to_vec();
        // (in no order at all)
        triangles.sort_by_key(|t| (t[0] as i64 * 7919 + t[2] as i64 * 104_729) % 65_537);
        let worked_out = |triangles: &[[i32; 3]]| {
            let (mut kept, mut count) = (std::collections::VecDeque::new(), 0);
            for &i in triangles.as_flattened() {
                if !kept.contains(&i) {
                    kept.push_back(i);
                    count += 1;
                    if kept.len() > KEPT {
                        kept.pop_front();
                    }
                }
            }
            count as f64 / triangles.len() as f64
        };
        let before = worked_out(&triangles);
        by_corners(&mut triangles);
        let after = worked_out(&triangles);
        assert!(before > 2.0 && after < 0.8, "{before:.2} corners a triangle, then {after:.2}");
        assert_eq!(sorted(triangles.as_flattened()), sorted(&indices));
    }
}
