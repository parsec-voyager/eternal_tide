//! Faces of five and more sides. The lattices the engine splits are squares' and triangles', so a mesh with a larger
//! face is flown as a mesh of its own, made here from it:
//!
//! - A mesh with no labels gets a four-sided tile at each corner of every face (the corner, its two sides' middles, the
//!   face's middle: [`CornerTiles`]), three- and four-sided faces too, so that two faces' tiles meet at a side's middle.
//!   It's Catmull-Clark's first split: on a smooth map the tiles take its points, and their smooth surface is the
//!   mesh's own (Blender's Subdivision Surface's). A face that isn't convex, or has a corner in the middle of a straight
//!   side, is first cut into parts that are and haven't (a tile at such a corner would fold over or be flat).
//! - A face labeled as a piece of a substitution rule's tile (a whole girih tile, say) is cut into triangles only, each
//!   drawing its part of the tile ([`tile_pieces`]).
//!
//! A mesh of triangles and quads isn't touched. The mesh's vertices keep their numbers (a map's anchor is one), the new
//! ones after them.

use eternal_return_engine::chart::V3;
use eternal_return_engine::numbers::Element;
use eternal_return_engine::rule::Rule;
use std::collections::HashMap;
use std::f64::consts::TAU;

/// The widest corner a tile may have (radians, 175 degrees): past it a face is cut at the corner, but for a round face's
/// of many sides ([`widest`])
const WIDEST: f64 = 175.0 / 360.0 * TAU;

/// The widest corner a face of so many has tiles at: [`WIDEST`], or one that turns by half as much as each of a regular
/// face's does. (A round face of over 72 sides has only corners wider than WIDEST: cut at every one till 25 December
/// 2026, a cylinder's end of 128 was some hundred triangles and quads of all sizes, strewn over it. A corner in a
/// straight side turns by next to nothing, however many there are. Blender's Penrose floor cuts by a limit of its own:
/// tile_object.py's.)
fn widest(count: usize) -> f64 {
    WIDEST.max((0.5 - 0.5 / count as f64) * TAU)
}

/// Whether a mesh has a face the lattice has no cells for
pub fn needed(corners: &[Vec<usize>]) -> bool {
    corners.iter().any(|face| face.len() > 4)
}

fn sum(points: impl Iterator<Item = V3>) -> V3 {
    points.fold([0.0; 3], |sum, p| [0, 1, 2].map(|a| sum[a] + p[a]))
}

/// Weights times points, added up
fn blend<const N: usize>(terms: [(f64, V3); N]) -> V3 {
    sum(terms.into_iter().map(|(weight, p)| p.map(|x| weight * x)))
}

fn mean(points: impl ExactSizeIterator<Item = V3>) -> V3 {
    let count = points.len() as f64;
    sum(points).map(|x| x / count)
}

/// A mesh's faces each cut into a four-sided tile at each corner: how its vertices, sides and faces meet, whatever its
/// points ([`CornerTiles::points`])
pub struct CornerTiles {
    /// Each tile's corners: the face's corner, the middle of the side after it, the face's middle, the middle of the
    /// side before it. The mesh's vertices are numbered as they were, then its sides (as the faces first meet them),
    /// then its faces.
    pub tiles: Vec<Vec<usize>>,
    /// Which face of the mesh each tile is of
    pub from: Vec<usize>,
    faces: Vec<Vec<usize>>,
    /// Each side's ends and its faces
    sides: Vec<([usize; 2], Vec<usize>)>,
    vertices: usize,
}

impl CornerTiles {
    /// The tiles of a mesh: its faces' corners and its vertices' places (which say how a face is cut into convex parts)
    pub fn of(corners: &[Vec<usize>], positions: &[V3]) -> Result<CornerTiles, String> {
        let vertices = positions.len();
        if let Some(f) = corners.iter().position(|face| face.len() < 3 || face.iter().any(|&x| x >= vertices)) {
            return Err(format!("face {f} hasn't three corners of the mesh's {vertices} vertices"));
        }
        let (mut faces, mut of) = (Vec::new(), Vec::new());
        for (f, face) in corners.iter().enumerate() {
            let parts = convex(face, positions);
            of.resize(of.len() + parts.len(), f);
            faces.extend(parts);
        }
        let mut sides: Vec<([usize; 2], Vec<usize>)> = Vec::new();
        let mut numbers: HashMap<[usize; 2], usize> = HashMap::new();
        let mut around: Vec<Vec<usize>> = Vec::with_capacity(faces.len());
        for (t, face) in faces.iter().enumerate() {
            let side = |s: usize| {
                let (a, b) = (face[s], face[(s + 1) % face.len()]);
                let ends = [a.min(b), a.max(b)];
                let number = *numbers.entry(ends).or_insert_with(|| {
                    sides.push((ends, Vec::new()));
                    sides.len() - 1
                });
                sides[number].1.push(t);
                number
            };
            around.push((0..face.len()).map(side).collect());
        }
        let (mut tiles, mut from) = (Vec::new(), Vec::new());
        for (t, face) in faces.iter().enumerate() {
            let count = face.len();
            for (s, &corner) in face.iter().enumerate() {
                let side = |s: usize| vertices + around[t][s % count];
                tiles.push(vec![corner, side(s), vertices + sides.len() + t, side(s + count - 1)]);
                from.push(of[t]);
            }
        }
        Ok(CornerTiles { tiles, from, faces, sides, vertices })
    }

    /// The tiles' points from the mesh's: its vertices where they are and the sides' and faces' middles, or for a smooth
    /// map Catmull-Clark's first split's (an open side's by its rim's B-spline)
    pub fn points(&self, positions: &[V3], smooth: bool) -> Vec<V3> {
        let middles: Vec<V3> = self.faces.iter().map(|face| mean(face.iter().map(|&x| positions[x]))).collect();
        let halfway = |[a, b]: [usize; 2]| blend([(0.5, positions[a]), (0.5, positions[b])]);
        let mut out = positions.to_vec();
        if !smooth {
            out.extend(self.sides.iter().map(|(ends, _)| halfway(*ends)));
            out.extend(middles);
            return out;
        }
        // Each vertex's faces' middles, its sides' middles, and its neighbors along open sides, added up and counted
        let mut round = vec![([0.0; 3], 0.0); self.vertices];
        let (mut beside, mut open) = (round.clone(), round.clone());
        let add = |(total, count): &mut (V3, f64), p: V3| {
            *total = blend([(1.0, *total), (1.0, p)]);
            *count += 1.0;
        };
        for (face, &middle) in self.faces.iter().zip(&middles) {
            face.iter().for_each(|&x| add(&mut round[x], middle));
        }
        for (ends, faces) in &self.sides {
            for (x, other) in [(ends[0], ends[1]), (ends[1], ends[0])] {
                add(&mut beside[x], halfway(*ends));
                if faces.len() == 1 {
                    add(&mut open[x], positions[other]);
                }
            }
        }
        for (x, point) in out.iter_mut().enumerate() {
            let ((faces, n), (sides, m), (rim, ends)) = (round[x], beside[x], open[x]);
            if ends == 2.0 {
                *point = blend([(0.125, rim), (0.75, *point)]);
            } else if ends == 0.0 && n > 0.0 {
                // (Q + 2 R + (n - 3) P) / n, Q the faces' middles' mean, R the sides'
                *point = blend([(1.0 / (n * n), faces), (2.0 / (n * m), sides), ((n - 3.0) / n, *point)]);
            }
        }
        out.extend(self.sides.iter().map(|(ends, faces)| match faces[..] {
            [a, b] => blend([(0.5, halfway(*ends)), (0.25, middles[a]), (0.25, middles[b])]),
            _ => halfway(*ends),
        }));
        out.extend(middles);
        out
    }
}

/// A face cut from corner to corner until it's convex with no corner wider than [`widest`]: at its widest corner first,
/// to the corner that leaves the widest angles beside the cut. As it is where no cut stays inside it (it crosses
/// itself, or is flat to a line).
fn convex(face: &[usize], positions: &[V3]) -> Vec<Vec<usize>> {
    let count = face.len();
    let whole = || vec![face.to_vec()];
    let Some(flat) = (if count > 3 { laid_flat(face, positions) } else { None }) else { return whole() };
    // The turn from one way to another, counterclockwise, 0 to a whole one
    let turn = |a: [f64; 2], b: [f64; 2]| {
        let angle = (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]);
        if angle < 0.0 { angle + TAU } else { angle }
    };
    let way = |i: usize, j: usize| [flat[j][0] - flat[i][0], flat[j][1] - flat[i][1]];
    let next = |i: usize| (i + 1) % count;
    let wide: Vec<f64> = (0..count).map(|i| turn(way(i, next(i)), way(i, (i + count - 1) % count))).collect();
    let first = (0..count).fold(0, |most, i| if wide[i] > wide[most] { i } else { most });
    if wide[first] <= widest(count) {
        return whole();
    }
    // Which side of the line from i to j corner k is on
    let over = |i: usize, j: usize, k: usize| {
        let (a, b) = (way(i, j), way(i, k));
        a[0] * b[1] - a[1] * b[0]
    };
    let crossed = |i: usize, j: usize| {
        (0..count).any(|k| {
            let l = next(k);
            ![i, j].iter().any(|x| [k, l].contains(x))
                && over(i, j, k) * over(i, j, l) <= 0.0
                && over(k, l, i) * over(k, l, j) <= 0.0
        })
    };
    let mut best: Option<(f64, usize)> = None;
    for j in (0..count).filter(|&j| j != first && j != next(first) && next(j) != first) {
        // The angles the cut leaves on either side of it, at both its ends
        let (a, b) = (turn(way(first, next(first)), way(first, j)), turn(way(j, next(j)), way(j, first)));
        let least = a.min(wide[first] - a).min(b).min(wide[j] - b);
        if least > 1e-6 && best.is_none_or(|(most, _)| least > most) && !crossed(first, j) {
            best = Some((least, j));
        }
    }
    let Some((_, j)) = best else { return whole() };
    let part = |from: usize, to: usize| -> Vec<usize> {
        (0..=(to + count - from) % count).map(|k| face[(from + k) % count]).collect()
    };
    [part(first, j), part(j, first)].iter().flat_map(|part| convex(part, positions)).collect()
}

/// A face's corners in the plane it lies in, or lies nearest to, counterclockwise. None for one of no area.
fn laid_flat(face: &[usize], positions: &[V3]) -> Option<Vec<[f64; 2]>> {
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let unit = |a: V3| {
        let length = dot(a, a).sqrt();
        (length > 0.0 && length.is_finite()).then(|| a.map(|x| x / length))
    };
    let from: Vec<V3> = face.iter().map(|&x| blend([(1.0, positions[x]), (-1.0, positions[face[0]])])).collect();
    let up = unit(sum(from.windows(2).map(|pair| cross(pair[0], pair[1]))))?;
    // (the axis least along the normal, for one of the plane's own)
    let axis = (0..3).fold(0, |least, a| if up[a].abs() < up[least].abs() { a } else { least });
    let along = unit(cross(up, [0, 1, 2].map(|a| f64::from(u8::from(a == axis)))))?;
    let across = cross(up, along);
    Some(from.into_iter().map(|p| [dot(p, along), dot(p, across)]).collect())
}

/// A labeled mesh ([`tile_pieces`]) cut
pub struct TilePieces {
    pub corners: Vec<Vec<usize>>,
    pub positions: Vec<V3>,
    /// Each face's corners' places in the tiling's plane, four whole numbers a corner
    pub ideal: Vec<Vec<i64>>,
    /// Which face of the mesh each is of
    pub from: Vec<usize>,
}

/// A mesh whose faces are pieces of a rule's tiles (`ideal`: their corners' places in the tiling's plane, four whole
/// numbers a corner), the ones of more than `most` sides cut into triangles: a side and the face's middle each if the
/// middle is a point of the ring (a decagon's), else a side and the corner that leaves the least of them largest (a
/// bowtie's waist sees all of it). Each triangle's first side is one of the face's, as labels want it.
pub fn tile_pieces(
    rule: &Rule,
    corners: &[Vec<usize>],
    positions: &[V3],
    ideal: &[Vec<i64>],
    most: usize,
) -> Result<TilePieces, String> {
    let mut out = TilePieces { corners: vec![], positions: positions.to_vec(), ideal: vec![], from: vec![] };
    for (f, (face, places)) in corners.iter().zip(ideal).enumerate() {
        let count = face.len();
        if count <= most || places.len() != 4 * count {
            out.corners.push(face.clone());
            out.ideal.push(places.clone());
            out.from.push(f);
            continue;
        }
        let place = |i: usize| -> [i64; 4] { std::array::from_fn(|a| places[4 * i + a]) };
        let flat = |z: [i64; 4]| {
            let z: Element = z.map(|x| x.into());
            let (x, y) = rule.ring.xy_float(&z);
            [x, y]
        };
        // The least area of the triangles from an apex to the sides that aren't its own
        let least = |apex: [i64; 4], own: Option<usize>| {
            let at = flat(apex);
            let area = |i: usize| {
                let (a, b) = (flat(place(i)), flat(place((i + 1) % count)));
                (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0])
            };
            let sides = (0..count).filter(|&i| own.is_none_or(|own| i != own && (i + 1) % count != own));
            sides.map(area).fold(f64::INFINITY, f64::min)
        };
        let total: [i64; 4] = std::array::from_fn(|a| (0..count).map(|i| place(i)[a]).sum());
        let middle = total.iter().all(|x| x % count as i64 == 0).then(|| total.map(|x| x / count as i64));
        let (apex, own) = match middle.filter(|&middle| least(middle, None) > 1e-9) {
            Some(middle) => (middle, None),
            None => {
                let area = |i: usize| least(place(i), Some(i));
                let best = (0..count).fold(0, |best, i| if area(i) > area(best) + 1e-9 { i } else { best });
                if area(best) <= 1e-9 {
                    return Err(format!("face {f}: no corner of it sees all the others in the tiling's plane"));
                }
                (place(best), Some(best))
            }
        };
        let vertex = own.map_or(out.positions.len(), |own| face[own]);
        if own.is_none() {
            out.positions.push(mean(face.iter().map(|&x| positions[x])));
        }
        for i in (0..count).filter(|&i| own.is_none_or(|own| i != own && (i + 1) % count != own)) {
            let j = (i + 1) % count;
            out.corners.push(vec![face[i], face[j], vertex]);
            out.ideal.push([place(i), place(j), apex].concat());
            out.from.push(f);
        }
    }
    Ok(out)
}
