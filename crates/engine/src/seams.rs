//! The map's own surface without seams: its polygons ([`crate::below::World::face_about`]'s, of all its faces) meet
//! side to side. Beside finer cells a coarser one's side is one straight line where theirs goes from point to point of
//! the surface, and faces beside each other tell their shared points a float's rounding apart: between the two the sky
//! showed through, a pixel here and there on a bent floor.

use crate::chart::V3;
use crate::hash::Map;

/// Two corners no further apart than about this share of their distance from the base are one point (under a pixel of
/// any screen by hundreds of times, and over a float's rounding of either)
const ONE_POINT: f64 = 1.0 / (1 << 20) as f64;
/// How far off a coarser cell's side the points of the finer ones along it may be, as a share of how far they are from the
/// base: some times what the walk lets a side curve
const OFF: f64 = 0.01;
/// The most points put in a side
const MOST: usize = 64;

/// A point as a whole number of steps of ONE_POINT of its distance: the same for two that are one. (The steps' edges are
/// nowhere a lattice's points may lie: halves, whole numbers.)
fn key(p: &V3) -> [i64; 4] {
    let far = p.iter().fold(0.0f64, |most, x| most.max(x.abs()));
    // (the power of 2 it's from: a float's own exponent)
    let power = f64::from_bits((far * 1.234_567_8).max(1e-290).to_bits() & !((1 << 52) - 1));
    let step = power * ONE_POINT;
    let [x, y, z] = p.map(|x| (x / step + 0.371_239).floor() as i64);
    [x, y, z, power.to_bits() as i64]
}

/// How far along the line from a to b p is (0 to 1), and how far off it
fn along(a: &V3, b: &V3, p: &V3) -> (f64, f64) {
    let (way, to) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| p[k] - a[k]));
    let of = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let t = of(way, to) / of(way, way);
    let off = [0, 1, 2].map(|k| to[k] - t * way[k]);
    (t, of(off, off).sqrt())
}

/// Polygons (their corners from the base, and a normal each) made to meet side to side: corners that are one point put at
/// one place, and in a side that finer polygons lie along their corners there (with the side's own normals: beside a
/// crease theirs aren't this face's)
pub fn closed(polygons: &mut [Vec<V3>], normals: &mut [Vec<V3>]) {
    // Every point once, where the first polygon has it
    let mut points: Vec<V3> = Vec::new();
    let mut known: Map<[i64; 4], usize> = Map::default();
    let mut corners: Vec<Vec<usize>> = Vec::with_capacity(polygons.len());
    for polygon in polygons.iter_mut() {
        let one = |p: &mut V3| {
            let at = *known.entry(key(p)).or_insert_with(|| {
                points.push(*p);
                points.len() - 1
            });
            *p = points[at];
            at
        };
        corners.push(polygon.iter_mut().map(one).collect());
    }
    // The sides only one polygon has, from each of their ends
    let mut sides: Map<(usize, usize), u32> = Map::default();
    let side = |a: usize, b: usize| (a.min(b), a.max(b));
    let each =
        |of: &[usize]| -> Vec<(usize, usize)> { (0..of.len()).map(|k| (of[k], of[(k + 1) % of.len()])).collect() };
    for of in &corners {
        for (a, b) in each(of) {
            *sides.entry(side(a, b)).or_default() += 1;
        }
    }
    let mut lone: Map<usize, Vec<usize>> = Map::default();
    for of in &corners {
        for (a, b) in each(of) {
            if a != b && sides[&side(a, b)] == 1 {
                lone.entry(a).or_default().push(b);
                lone.entry(b).or_default().push(a);
            }
        }
    }
    // The points from a to b by such sides, each on from the last: none but where that's all the way
    let between = |a: usize, b: usize, own: &[usize]| -> Vec<usize> {
        let (mut at, mut so_far, mut way) = (a, 0.0, Vec::new());
        while way.len() < MOST {
            let mut next: Option<(f64, f64, usize)> = None;
            for &to in lone.get(&at).into_iter().flatten() {
                if to == b {
                    if at != a {
                        return way;
                    }
                    continue;
                }
                let (t, off) = along(&points[a], &points[b], &points[to]);
                let far = points[to].iter().map(|x| x * x).sum::<f64>().sqrt();
                let on = t > so_far && t < 1.0 && off <= OFF * far && !own.contains(&to);
                if on && next.is_none_or(|(_, least, _)| off < least) {
                    next = Some((t, off, to));
                }
            }
            let Some((t, _, to)) = next else { break };
            (at, so_far) = (to, t);
            way.push(to);
        }
        Vec::new()
    };
    for ((polygon, normals), of) in polygons.iter_mut().zip(normals.iter_mut()).zip(&corners) {
        for (k, (a, b)) in each(of).into_iter().enumerate().rev() {
            if a == b || sides[&side(a, b)] != 1 {
                continue;
            }
            let way = between(a, b, of);
            let ends = [normals[k], normals[(k + 1) % normals.len()]];
            let normal = |&at: &usize| {
                let (t, _) = along(&points[a], &points[b], &points[at]);
                [0, 1, 2].map(|x| ends[0][x] + t * (ends[1][x] - ends[0][x]))
            };
            normals.splice(k + 1..k + 1, way.iter().map(normal));
            polygon.splice(k + 1..k + 1, way.iter().map(|&at| points[at]));
        }
    }
}
