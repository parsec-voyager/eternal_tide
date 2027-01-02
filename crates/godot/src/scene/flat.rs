//! A flat-shaded mesh's corners. Its faces look each their own way, so where faces meet, a mesh has a corner for each (a
//! box eight places and twenty-four corners). None of those can be moved without the others, so Godot found such a mesh
//! no coarser level of detail but where it's nearly smooth, and drew all of it however far off: a million triangles for
//! a ball of wires a finger wide. So its levels are worked out over one corner a place (welded()). A coarser level's
//! triangles stand for many faces: each corner of one looks the way that a face of the full mesh there does (Facets),
//! and what's between is shaded from the one to the other, where the faces themselves are smaller than a pixel.

use crate::edges::even;
use eternal_tide_engine::hash::{Map, map_with};
use godot::builtin::Vector3;

/// Corners at one place whose faces look this near one way are one, looking the way they do on average (the cosine
/// of what's between them, 10 degrees). The full mesh is drawn by its triangles' own ways (scene.rs's flat_faces): only
/// its outlines go by a corner's, and this moves them a tenth of a pixel.
const ALIKE: f32 = 0.985;

/// Two ways this near look the same (1 degree)
const SEEN: f32 = 0.99985;

/// How much of the faces' area is of those no bigger than a mesh's faces are said to be (Facets::smoothed())
const BIG: f64 = 0.95;

/// Places this near are one, of the power of two that their greatest coordinate has: four of a float32's own steps
/// there, by which copies that meet can be apart. (Not of the mesh's size: a scene to dive into can have shapes a
/// millionth of that about its middle.)
const ONE_PLACE: f32 = 4.0 * f32::EPSILON;

/// The way a triangle looks, however long (Godot's are wound clockwise as they're seen); nothing, of one that is
pub(super) fn way([a, b, c]: [Vector3; 3]) -> Vector3 {
    even(c - a).cross(even(b - a))
}

/// Twice a triangle's area (a float64: a float32 has none for one a trillionth of a unit big)
pub(super) fn twice_area([a, b, c]: [Vector3; 3]) -> f64 {
    let [u, v] = [b - a, c - a].map(|side| side.to_array().map(f64::from));
    let cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    cross.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// A direction a unit long; or, of none, up
fn unit(v: Vector3) -> Vector3 {
    let long = v.length();
    if long > 0.0 && long.is_finite() { v / long } else { Vector3::UP }
}

/// The angle of a triangle at its k-th corner: how much its face counts in the way that corner looks
fn angle(corners: &[Vector3; 3], k: usize) -> f32 {
    even(corners[(k + 1) % 3] - corners[k]).angle_to(even(corners[(k + 2) % 3] - corners[k]))
}

/// Which place each corner is at, and the places: those as near as ONE_PLACE are one
pub(super) fn one_place(corners: &[Vector3]) -> (Vec<i32>, Vec<Vector3>) {
    let power = |x: f32| f32::from_bits(x.to_bits() & f32::INFINITY.to_bits());
    // Boxes of 16 times what's near there, each with the places in it, one after another: few places are so near a
    // box's side that the next box is looked in too
    let cell = |p: Vector3, power: f32| {
        let wide = 16.0 * ONE_PLACE * power;
        [p.x, p.y, p.z].map(|x| if wide > 0.0 { (x / wide).floor() as i32 } else { 0 })
    };
    let mut boxes: Map<(u32, [i32; 3]), i32> = map_with(corners.len() / 3);
    let (mut places, mut next): (Vec<Vector3>, Vec<i32>) = (Vec::new(), Vec::new());
    let at = corners
        .iter()
        .map(|&p| {
            let greatest = p.x.abs().max(p.y.abs()).max(p.z.abs());
            let own = power(greatest);
            let near = ONE_PLACE * own;
            let aside = Vector3::new(near, near, near);
            let (below, above) = (power(greatest - near), power(greatest + near));
            for power in [own, if below < own { below } else { above }] {
                let (from, to) = (cell(p - aside, power), cell(p + aside, power));
                for x in from[0]..=to[0] {
                    for y in from[1]..=to[1] {
                        for z in from[2]..=to[2] {
                            let mut i = boxes.get(&(power.to_bits(), [x, y, z])).copied().unwrap_or(-1);
                            while i >= 0 {
                                if places[i as usize].distance_squared_to(p) <= near * near {
                                    return i;
                                }
                                i = next[i as usize];
                            }
                        }
                    }
                }
            }
            places.push(p);
            next.push(boxes.insert((own.to_bits(), cell(p, own)), places.len() as i32 - 1).unwrap_or(-1));
            places.len() as i32 - 1
        })
        .collect();
    (at, places)
}

/// The triangles over one corner a place, each looking the way its faces do on average, by their angles there; those
/// that are nothing left out
pub(super) fn welded(corners: &[Vector3], indices: &[i32]) -> (Vec<Vector3>, Vec<Vector3>, Vec<i32>) {
    let (at, places) = one_place(corners);
    let mut ways = vec![Vector3::ZERO; places.len()];
    let mut over = Vec::with_capacity(indices.len());
    for t in indices.as_chunks::<3>().0 {
        let t = t.map(|i| at[i as usize]);
        let corners = t.map(|i| places[i as usize]);
        let own = way(corners);
        if own == Vector3::ZERO {
            continue;
        }
        for (k, &i) in t.iter().enumerate() {
            ways[i as usize] += unit(own) * angle(&corners, k);
        }
        over.extend(t);
    }
    (places, ways.into_iter().map(unit).collect(), over)
}

/// A corner of a flat-shaded mesh: its place, the way its faces look (one, or some that look nearly one way), and the
/// next one at its place (-1: none)
#[derive(Clone, Copy)]
struct Corner {
    place: i32,
    way: Vector3,
    next: i32,
}

/// The corners that a flat-shaded mesh's faces have, by their places
#[derive(Clone, Default)]
pub(super) struct Facets {
    corners: Vec<Corner>,
    /// The last one made at each place (-1: none)
    at: Vec<i32>,
}

impl Facets {
    /// Those of these triangles, and the triangles over them
    pub fn of(places: &[Vector3], indices: &[i32]) -> (Facets, Vec<i32>) {
        let mut all = Facets { corners: Vec::with_capacity(2 * places.len()), at: vec![-1; places.len()] };
        // (each one's faces' ways added up, beside the first face's, which others are held against)
        let mut sums: Vec<Vector3> = Vec::with_capacity(2 * places.len());
        let mut over = Vec::with_capacity(indices.len());
        for t in indices.as_chunks::<3>().0 {
            let corners = t.map(|i| places[i as usize]);
            let own = unit(way(corners));
            for (k, &place) in t.iter().enumerate() {
                let found = all.there(place).find(|&i| all.corners[i].way.dot(own) >= ALIKE);
                let i = found.unwrap_or_else(|| {
                    sums.push(Vector3::ZERO);
                    all.add(place, own)
                });
                sums[i] += own * angle(&corners, k);
                over.push(i as i32);
            }
        }
        for (corner, sum) in all.corners.iter_mut().zip(sums) {
            corner.way = unit(sum);
        }
        (all, over)
    }

    /// One more at a place (a new one, if it's past the last): its number
    fn add(&mut self, place: i32, way: Vector3) -> usize {
        if self.at.len() <= place as usize {
            self.at.resize(place as usize + 1, -1);
        }
        let last = &mut self.at[place as usize];
        self.corners.push(Corner { place, way, next: *last });
        *last = self.corners.len() as i32 - 1;
        self.corners.len() - 1
    }

    /// Where each corner is, over these places, and the way it looks
    pub fn corners(&self, places: &[Vector3]) -> (Vec<Vector3>, Vec<Vector3>) {
        self.corners.iter().map(|c| (places[c.place as usize], c.way)).unzip()
    }

    /// The corners at a place
    fn there(&self, place: i32) -> impl Iterator<Item = usize> {
        let mut i = self.at.get(place as usize).copied().unwrap_or(-1);
        std::iter::from_fn(move || {
            let own = usize::try_from(i).ok()?;
            i = self.corners[own].next;
            Some(own)
        })
    }

    /// The corners that another mesh's faces have at a place of its own, at this place here too: but those that look
    /// nearly the way one here does
    pub fn join(&mut self, place: i32, other: &Facets, its: i32) {
        for i in other.there(its) {
            let way = other.corners[i].way;
            if !self.there(place).any(|i| self.corners[i].way.dot(way) >= ALIKE) {
                self.add(place, way);
            }
        }
    }

    /// How big the faces are (a side of theirs) that look another way than their corners here, by more than can't be
    /// seen: shaded from corner to corner, they'd be smooth. As big as nearly all of them are, by their areas (BIG); 0:
    /// next to none. `over`: the faces over these, as of() gives them.
    pub fn smoothed(&self, places: &[Vector3], over: &[i32]) -> f32 {
        let (mut all, mut areas) = (0.0, Vec::new());
        for t in over.as_chunks::<3>().0 {
            let t = t.map(|i| self.corners[i as usize]);
            let corners = t.map(|c| places[c.place as usize]);
            let (own, area) = (unit(way(corners)), twice_area(corners));
            all += area;
            if t.iter().any(|c| c.way.dot(own) < SEEN) {
                areas.push(area);
            }
        }
        let sum: f64 = areas.iter().sum();
        if sum <= (1.0 - BIG) * all {
            return 0.0;
        }
        areas.sort_unstable_by(f64::total_cmp);
        let mut smaller = 0.0;
        let big = areas.into_iter().find(|&area| {
            smaller += area;
            smaller >= BIG * sum
        });
        big.unwrap_or(0.0).sqrt() as f32
    }

    /// A coarser level's triangles over these: at each corner's place the one that looks nearest the way the triangle
    /// does
    pub fn nearest(&self, places: &[Vector3], indices: &[i32]) -> Vec<i32> {
        let mut over = Vec::with_capacity(indices.len());
        for t in indices.as_chunks::<3>().0 {
            let own = way(t.map(|i| places[i as usize]));
            let near = |&i: &usize, &j: &usize| self.corners[i].way.dot(own).total_cmp(&self.corners[j].way.dot(own));
            // (a triangle whose corners all have faces: any other would leave a place without one)
            if let [Some(a), Some(b), Some(c)] = t.map(|place| self.there(place).max_by(near)) {
                over.extend([a, b, c].map(|i| i as i32));
            }
        }
        over
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box about the origin, its faces' corners their own, each moved by `off` times a small amount of its own
    fn cube(off: f32) -> (Vec<Vector3>, Vec<i32>) {
        let (mut corners, mut indices) = (Vec::new(), Vec::new());
        for axis in 0..3 {
            for side in [-0.5, 0.5] {
                let first = corners.len() as i32;
                for (u, v) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                    let mut p = [0.0; 3];
                    (p[axis], p[(axis + 1) % 3], p[(axis + 2) % 3]) = (side, u, v);
                    let slip = off * (corners.len() % 5) as f32;
                    corners.push(Vector3::new(p[0] + slip, p[1], p[2] - slip));
                }
                let turned = if side < 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                indices.extend(turned.map(|k| first + k));
            }
        }
        (corners, indices)
    }

    #[test]
    fn a_box_has_eight_places_and_its_faces_their_own_corners() {
        for off in [0.0, 3e-8] {
            let (corners, indices) = cube(off);
            let (places, ways, over) = welded(&corners, &indices);
            assert_eq!((places.len(), over.len()), (8, 36), "{off}");
            for (place, way) in places.iter().zip(&ways) {
                assert!(way.dot(place.normalized()) > 0.999, "the corner at {place} looks {way}, not out");
            }
            let (facets, own) = Facets::of(&places, &over);
            assert_eq!((facets.corners.len(), own.len()), (24, 36));
            // (each triangle's corners at its places, and looking its way; and so found for it as a coarser one's)
            assert_eq!(facets.nearest(&places, &over), own);
            for (t, places_of) in own.as_chunks::<3>().0.iter().zip(over.as_chunks::<3>().0) {
                let face = unit(way(places_of.map(|i| places[i as usize])));
                for (&i, &place) in t.iter().zip(places_of) {
                    let corner = facets.corners[i as usize];
                    assert!(corner.place == place && corner.way.dot(face) > 0.9999);
                }
            }
        }
    }

    #[test]
    fn faces_that_look_nearly_one_way_share_their_corners() {
        // A roof of two squares, its ridge along x: bent a little, two corners there; a lot, four
        for (deep, corners) in [(0.05, 6), (1.0, 8)] {
            let places = [(0.0, -1.0), (0.0, 0.0), (0.0, 1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0)]
                .map(|(x, y): (f32, f32)| Vector3::new(x, y, -deep * y.abs()));
            let (facets, over) = Facets::of(&places, &[0, 1, 3, 1, 4, 3, 1, 2, 4, 2, 5, 4]);
            assert_eq!((facets.corners.len(), over.len()), (corners, 12), "{deep} deep");
        }
    }

    #[test]
    fn only_faces_that_would_be_smoothed_over_count() {
        let (corners, indices) = cube(0.0);
        let (places, _, over) = welded(&corners, &indices);
        let (facets, over) = Facets::of(&places, &over);
        assert_eq!(facets.smoothed(&places, &over), 0.0, "a box's faces");
        // The roof bent by 6 degrees: each half is a square of 1, two triangles of half of that
        let places = [(0.0, -1.0), (0.0, 0.0), (0.0, 1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0)]
            .map(|(x, y): (f32, f32)| Vector3::new(x, y, -0.05 * y.abs()));
        let (facets, over) = Facets::of(&places, &[0, 1, 3, 1, 4, 3, 1, 2, 4, 2, 5, 4]);
        assert!((facets.smoothed(&places, &over) - 1.0).abs() < 0.01);
    }

    #[test]
    fn places_are_one_by_their_own_size_not_the_meshs() {
        // Two boxes' corners, one a millionth of the other and about the same middle: each has its own eight
        let (corners, _) = cube(3e-8);
        let tiny = corners.iter().map(|&p| 1e-6 * p);
        let all: Vec<Vector3> = corners.iter().copied().chain(tiny).collect();
        assert_eq!(one_place(&all).1.len(), 16);
        // On both sides of a power of two
        let sides = [1.0f32.next_down(), 1.0, 1.0f32.next_up()].map(|x| Vector3::new(x, 0.3, 0.0));
        assert_eq!(one_place(&sides).1.len(), 1);
    }

    #[test]
    fn a_tiny_meshs_corners_look_as_a_big_ones() {
        let (corners, indices) = cube(0.0);
        let ways_of = |size: f32| {
            let small: Vec<Vector3> = corners.iter().map(|&p| p * size).collect();
            let (places, ways, over) = welded(&small, &indices);
            let (facets, own) = Facets::of(&places, &over);
            // (shaded over its corners from one to the other, all its faces would be smoothed)
            let round = ways.iter().zip(0..).map(|(&way, place)| Corner { place, way, next: -1 }).collect();
            let smoothed = Facets { corners: round, at: vec![] }.smoothed(&places, &over) / size;
            assert!(smoothed > 0.0);
            (ways, facets.corners(&places).1, over, own, smoothed)
        };
        let big = ways_of(1.0);
        for halvings in [37, 60, 90] {
            assert_eq!(ways_of(2f32.powi(-halvings)), big, "2^-{halvings} of its size");
        }
    }

    #[test]
    fn triangles_that_are_nothing_are_left_out() {
        let places = [Vector3::ZERO, Vector3::RIGHT, Vector3::UP];
        assert_eq!(welded(&places, &[0, 1, 2, 0, 0, 1]).2.len(), 3);
        assert!(welded(&[], &[]).0.is_empty());
    }
}
