//! The map's own surface without seams: its polygons ([`crate::below::SurfaceCells`], of all its faces) meet side to
//! side. Beside finer cells a coarser one's side is one straight line where theirs goes from point to point of the
//! surface, and faces beside each other tell their shared points a float's rounding apart: between the two the sky
//! showed through, a pixel here and there on a bent floor.

use crate::chart::V3;
use crate::hash::Map;

/// Two corners no further apart than this share of their distance from the base are one point: under half a pixel, and
/// over what two faces' float points of a smooth map are apart (their last digits, 2^34 cells down a face)
const ONE_POINT: f64 = 1.0 / 4096.0;
/// How far off a coarser cell's side the points of the finer ones along it may be, as a share of how far they are from the
/// base: many times what the walk lets a side curve, for the tightest folds
const OFF: f64 = 0.04;
/// How many of the cubes points are kept in to the power of 2 of their distance
const CUBES: f64 = 256.0;
/// The most points put in a side, and the most looked at for one
const MOST: usize = 64;
const LOOKS: usize = 512;

/// Points told apart to ONE_POINT of their distance: kept in cubes a 256th to a 512th as wide as the points are far
#[derive(Default)]
struct Points {
    places: Vec<V3>,
    /// The point each place asked for is, by its very digits: where a mesh is cut finer than ONE_POINT more than one may
    /// be near enough, and cells that share a corner are to have the same one
    told: Map<[u64; 3], usize>,
    /// The point kept before each in its cube, and each cube's last
    before: Vec<Option<usize>>,
    cubes: Map<[i64; 4], usize>,
}

/// The power of 2 a distance is told by, a float's own exponent. (It changes nowhere a map's points are likely to be: a
/// power of 2, say)
fn power(far: f64) -> f64 {
    f64::from_bits((far * 1.234_567_8).max(1e-290).to_bits() & !((1 << 52) - 1))
}

/// Which cube so wide a coordinate is in
fn cube(x: f64, wide: f64) -> i64 {
    (x / wide + 0.371_239).floor() as i64
}

impl Points {
    /// The point at p: the one it was before, or the nearest known no further than ONE_POINT off, or else a new one
    fn at(&mut self, p: V3) -> usize {
        let digits = p.map(|x| (x + 0.0).to_bits());
        if let Some(&at) = self.told.get(&digits) {
            return at;
        }
        let at = self.looked_for(p);
        self.told.insert(digits, at);
        at
    }

    fn looked_for(&mut self, p: V3) -> usize {
        // (one past a float's range is like no other)
        if !p.iter().all(|x| x.is_finite()) {
            self.places.push(p);
            self.before.push(None);
            return self.places.len() - 1;
        }
        let far = p.iter().fold(0.0f64, |most, x| most.max(x.abs()));
        let (room, own) = (ONE_POINT * far, power(far));
        let mut powers = vec![own];
        powers.extend([power(far - room), power(far + room)].into_iter().filter(|&other| other != own));
        let mut nearest: Option<(f64, usize)> = None;
        for power in powers {
            let [x, y, z] = p.map(|x| cube(x - room, power / CUBES)..=cube(x + room, power / CUBES));
            for (i, j) in x.flat_map(|i| y.clone().map(move |j| (i, j))) {
                for k in z.clone() {
                    let mut next = self.cubes.get(&[i, j, k, power.to_bits() as i64]).copied();
                    while let Some(at) = next {
                        let off = (0..3).map(|a| (self.places[at][a] - p[a]).abs()).fold(0.0, f64::max);
                        if off <= room && nearest.is_none_or(|(least, _)| off < least) {
                            nearest = Some((off, at));
                        }
                        next = self.before[at];
                    }
                }
            }
        }
        if let Some((_, at)) = nearest {
            return at;
        }
        let at = self.places.len();
        let [i, j, k] = p.map(|x| cube(x, own / CUBES));
        self.places.push(p);
        self.before.push(self.cubes.insert([i, j, k, own.to_bits() as i64], at));
        at
    }
}

/// How far along the line from a to b p is (0 to 1), and how far off it
fn along(a: &V3, b: &V3, p: &V3) -> (f64, f64) {
    let (way, to) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| p[k] - a[k]));
    let of = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let t = of(way, to) / of(way, way);
    let off = [0, 1, 2].map(|k| to[k] - t * way[k]);
    (t, of(off, off).sqrt())
}

/// A coarser cell's side, from a to b, and the way along it by sides that only one polygon has
struct Side<'a> {
    places: &'a [V3],
    lone: &'a Map<usize, Vec<usize>>,
    /// The cell's own corners, which no way goes over
    own: &'a [usize],
    a: usize,
    b: usize,
}

impl Side<'_> {
    /// On from the last point of the way (from a if there's none yet), which is so far along: whether it comes to b, the
    /// points between then in `way`. (Another of the cell's sides may begin at the same corner and have finer cells
    /// along it too: a way that ends short of b is gone back on)
    fn goes_on(&self, way: &mut Vec<usize>, so_far: f64, looks: &mut usize) -> bool {
        let next = self.lone.get(way.last().unwrap_or(&self.a));
        if !way.is_empty() && next.is_some_and(|next| next.contains(&self.b)) {
            return true;
        }
        if way.len() == MOST || *looks == 0 {
            return false;
        }
        *looks -= 1;
        let mut on: Vec<(f64, f64, usize)> = Vec::new();
        for &to in next.into_iter().flatten().filter(|to| **to != self.b && !self.own.contains(to)) {
            let (t, off) = along(&self.places[self.a], &self.places[self.b], &self.places[to]);
            let far = self.places[to].iter().map(|x| x * x).sum::<f64>().sqrt();
            if t > so_far && t < 1.0 && off <= OFF * far {
                on.push((off, t, to));
            }
        }
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        on.into_iter().any(|(_, t, to)| {
            way.push(to);
            let there = self.goes_on(way, t, looks);
            if !there {
                way.pop();
            }
            there
        })
    }
}

/// Polygons (their corners from the base, and a normal each) made to meet side to side: corners that are one point put at
/// one place, and in a side that finer polygons lie along their corners there (with the side's own normals: beside a
/// crease theirs aren't this face's). Not so the sides that lie along an open edge of the mesh (`open`, each from its
/// corner on to the next): those round a small hole in it look the same, and it was drawn closed.
pub fn closed(polygons: &mut [Vec<V3>], normals: &mut [Vec<V3>], open: &[Vec<bool>]) {
    let mut points = Points::default();
    let mut one = |p: &mut V3| {
        let at = points.at(*p);
        *p = points.places[at];
        at
    };
    let corners: Vec<Vec<usize>> =
        polygons.iter_mut().map(|polygon| polygon.iter_mut().map(&mut one).collect()).collect();
    let places = &points.places;
    // Each polygon's sides that lie along no open edge: which it is, and its ends
    let sides_of = |of: usize| {
        let (corners, open) = (&corners[of], &open[of]);
        let ends = (0..corners.len()).map(|k| (k, corners[k], corners[(k + 1) % corners.len()]));
        ends.filter(|&(k, a, b)| a != b && !open[k])
    };
    // Those only one polygon has, from each of their ends
    let side = |a: usize, b: usize| (a.min(b), a.max(b));
    let mut sides: Map<(usize, usize), u32> = Map::default();
    for (_, a, b) in (0..corners.len()).flat_map(sides_of) {
        *sides.entry(side(a, b)).or_default() += 1;
    }
    let mut lone: Map<usize, Vec<usize>> = Map::default();
    for (&(a, b), _) in sides.iter().filter(|(_, count)| **count == 1) {
        lone.entry(a).or_default().push(b);
        lone.entry(b).or_default().push(a);
    }
    for (of, (polygon, normals)) in polygons.iter_mut().zip(normals.iter_mut()).enumerate() {
        // (the last first: those before keep their numbers)
        for (k, a, b) in sides_of(of).collect::<Vec<_>>().into_iter().rev() {
            let (mut way, mut looks) = (Vec::new(), LOOKS);
            let coarse = Side { places, lone: &lone, own: &corners[of], a, b };
            if sides[&side(a, b)] != 1 || !coarse.goes_on(&mut way, 0.0, &mut looks) {
                continue;
            }
            let ends = [normals[k], normals[(k + 1) % normals.len()]];
            let normal = |&at: &usize| {
                let (t, _) = along(&places[a], &places[b], &places[at]);
                [0, 1, 2].map(|x| ends[0][x] + t * (ends[1][x] - ends[0][x]))
            };
            normals.splice(k + 1..k + 1, way.iter().map(normal));
            polygon.splice(k + 1..k + 1, way.iter().map(|&at| places[at]));
        }
    }
}
