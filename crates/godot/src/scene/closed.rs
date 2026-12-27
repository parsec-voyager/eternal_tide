//! Whether a mesh has an outside only: faces all round, each looking out. From outside such a one nobody sees the far
//! side of a face, so those turned away from the eye needn't be drawn: a third of a scene's triangles, its outlines
//! counted. One that a hole or two are left in, small beside it, counts too, but for its parts at the holes, and those
//! that show through them (seen.rs): Boolean modifiers and hands leave a triangle out here and there, or one turned over.

use super::parts;
use eternal_return_engine::chart::V3;
use eternal_return_engine::closest::Triangles;
use godot::builtin::Vector3;

/// How long the sides of a mesh's holes may be together, in what it reaches across, for it to count as closed
const HOLES: f32 = 0.2;

/// Ways to look out of a thing by, along nothing in particular
pub(super) const WAYS: [V3; 2] = [[0.5257, -0.3114, 0.7917], [-0.6733, 0.6121, 0.4147]];

/// Where a mesh that's closed all but for a few holes is open
pub(super) struct Open {
    /// Which corners are at a hole's sides, or at those of a face that's turned over
    pub corners: Vec<bool>,
    /// The middle of its holes, and how far they reach from there; None: it has none
    pub hole: Option<(Vector3, f32)>,
}

/// Where these triangles, over corners at so many places, are open: None if they make no closed mesh at all, or one whose
/// faces don't all look out of it. (`at`: each corner's place, those at one place alike.)
pub(super) fn open(places: &[Vector3], at: &[i32], indices: &[i32]) -> Option<Open> {
    // The faces about a corner go all the way round it if each side that one of them leaves it by, the next comes back
    // to it by: with a number for each place, those left to, less those come from, are nothing then
    let number = |i: i32| {
        let x = (i as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x ^ (x >> 31)
    };
    let mut left = vec![0u64; places.len()];
    let triangles = || indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| at[i as usize]));
    for t in triangles() {
        for k in 0..3 {
            let (next, last) = (number(t[(k + 1) % 3]), number(t[(k + 2) % 3]));
            let own = &mut left[t[k] as usize];
            *own = own.wrapping_add(next).wrapping_sub(last);
        }
    }
    let first = *places.first()?;
    let (low, high) = places.iter().fold((first, first), |(l, h), &p| (l.coord_min(p), h.coord_max(p)));
    let most = HOLES * (high - low).length();
    // The sides between two such corners, each as often as it's a face's
    let (mut sides, mut long) = (Vec::new(), 0.0);
    for t in triangles() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if left[a as usize] != 0 && left[b as usize] != 0 {
                sides.push((a.min(b), a.max(b)));
                long += (places[b as usize] - places[a as usize]).length();
            }
        }
        if long > most {
            return None;
        }
    }
    if most == 0.0 || !looks_out(places, &triangles().collect::<Vec<_>>()) {
        return None;
    }
    // A hole's have a face on one side only; a turned-over one's, two that both leave by it one way
    sides.sort_unstable();
    let single = sides.chunk_by(|a, b| a == b).filter(|same| same.len() % 2 == 1).map(|same| same[0]);
    let single: Vec<[Vector3; 2]> = single.map(|(a, b)| [places[a as usize], places[b as usize]]).collect();
    let hole = (!single.is_empty()).then(|| {
        let middle = single.iter().flatten().copied().sum::<Vector3>() / (2 * single.len()) as f32;
        (middle, single.iter().flatten().map(|p| p.distance_to(middle)).fold(0.0, f32::max))
    });
    Some(Open { corners: at.iter().map(|&i| left[i as usize] != 0).collect(), hole })
}

/// Whether the faces of a mesh that's closed look out of it: right before one, a point isn't inside less than nothing, as
/// it is of a loose piece turned inside out, whose far side is all that would be left of it. (Triangles over places, wound
/// as Godot has them, clockwise as they're seen.)
fn looks_out(places: &[Vector3], triangles: &[[i32; 3]]) -> bool {
    /// How many triangles are tried of them all, and at least of each piece that has less than nothing in it: it may be
    /// one's inside, a hollow in another
    const TRIED: usize = 64;
    const OF_ONE: usize = 4;
    let place = |i: i32| [places[i as usize].x, places[i as usize].y, places[i as usize].z].map(f64::from);
    let all = Triangles::new(triangles.iter().map(|&[a, b, c]| [a, c, b].map(place)).collect());
    let pieces = parts::loose(places.len(), triangles.iter().map(|t| t.map(|i| i as u32)));
    // What's in each piece, 6 times over, and of how many triangles it is; then how many of them have been gone by
    let mut within = vec![(0.0, 0usize, 0usize); places.len()];
    for (t, &piece) in pieces.iter().enumerate() {
        let from = place(piece as i32);
        let [a, b, c] = all.triangle(t).map(|p| sub(p, from));
        let own = &mut within[piece as usize];
        *own = (own.0 + dot(a, cross(b, c)), own.1 + 1, 0);
    }
    let apart = triangles.len().div_ceil(TRIED);
    pieces.iter().enumerate().all(|(t, &piece)| {
        let (volume, count, gone) = &mut within[piece as usize];
        let own = *volume <= 0.0 && gone.is_multiple_of(count.div_ceil(OF_ONE));
        *gone += 1;
        !(own || t % apart == apart / 2) || !less_than_nothing(&all, t)
    })
}

/// Whether a point right before a triangle's middle is inside less than nothing of them all, by a ray each way from it (a
/// ray can leave through a hole, or miss two triangles along their side)
fn less_than_nothing(all: &Triangles, t: usize) -> bool {
    let [a, b, c] = all.triangle(t);
    let way = cross(sub(b, a), sub(c, a));
    let long = dot(way, way).sqrt();
    if long == 0.0 {
        return false;
    }
    // (a hair off the face, of its size; and not straight on, along other faces' sides)
    let from = std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.0 + 1e-3 / long.sqrt() * way[k]);
    [1.0, -1.0].into_iter().zip(WAYS).all(|(sign, aside)| {
        let mut depth = 0;
        let ray = std::array::from_fn(|k| sign * way[k] / long + 0.1 * aside[k]);
        all.through(from, ray, |_, front| depth += if front { -1 } else { 1 });
        depth < 0
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A ball of so many squares about and between its poles, two triangles each (clockwise from outside, as Godot has them)
    fn ball(about: usize, between: usize) -> (Vec<Vector3>, Vec<i32>) {
        let mut places = vec![Vector3::UP, Vector3::DOWN];
        for row in 1..between {
            let (sin, cos) = (std::f32::consts::PI * row as f32 / between as f32).sin_cos();
            for k in 0..about {
                let (z, x) = (std::f32::consts::TAU * k as f32 / about as f32).sin_cos();
                places.push(Vector3::new(sin * x, cos, sin * z));
            }
        }
        let at = |row: usize, k: usize| match row {
            0 => 0,
            _ if row == between => 1,
            _ => (2 + (row - 1) * about + k % about) as i32,
        };
        let mut indices = Vec::new();
        for row in 0..between {
            for k in 0..about {
                let [a, b, c, d] = [at(row, k), at(row, k + 1), at(row + 1, k + 1), at(row + 1, k)];
                if row > 0 {
                    indices.extend([a, c, b]);
                }
                if row + 1 < between {
                    indices.extend([a, d, c]);
                }
            }
        }
        (places, indices)
    }

    /// How many corners are where it's open, and how far its holes reach
    fn of(places: &[Vector3], indices: &[i32]) -> Option<(usize, Option<f32>)> {
        let at: Vec<i32> = (0..places.len() as i32).collect();
        open(places, &at, indices).map(|o| (o.corners.iter().filter(|&&c| c).count(), o.hole.map(|(_, reach)| reach)))
    }

    #[test]
    fn a_ball_is_closed_and_half_of_one_isnt() {
        let (places, indices) = ball(40, 40);
        assert_eq!(of(&places, &indices), Some((0, None)));
        assert_eq!(of(&places, &indices[..indices.len() / 2]), None);
        assert_eq!(of(&places[..3], &[0, 1, 2]), None, "one triangle");
        assert_eq!(of(&[], &[]), None);
    }

    #[test]
    fn a_small_hole_or_a_face_turned_over_is_told() {
        let (places, mut indices) = ball(40, 40);
        let whole = indices.clone();
        // (at the pole, where a triangle is small: two sides of a fortieth of half a turn, and one next to nothing)
        let lost = indices.split_off(indices.len() - 3);
        let Some((3, Some(reach))) = of(&places, &indices) else { panic!("a triangle left out") };
        let side = std::f32::consts::PI / 40.0;
        assert!(reach > 0.5 * side && reach < side, "{reach}");
        indices.extend([lost[0], lost[2], lost[1]]);
        assert_eq!(of(&places, &indices), Some((3, None)), "it's there, but turned over");
        assert_eq!(of(&places, &whole[1200..]), None, "a big one");
    }

    #[test]
    fn a_piece_turned_inside_out_is_told() {
        // A big ball with a small one beside it, or in it, turned or not
        let ((mut places, big), (small, own)) = (ball(40, 40), ball(8, 8));
        let first = places.len() as i32;
        places.extend(small.iter().map(|&p| 0.05 * p));
        let with =
            |places: &[Vector3], at: Vector3, turned: bool| {
                let mut places = places.to_vec();
                places[first as usize..].iter_mut().for_each(|p| *p += at);
                let mut indices = big.clone();
                indices.extend(own.as_chunks::<3>().0.iter().flat_map(|&[a, b, c]| {
                    [a, if turned { c } else { b }, if turned { b } else { c }].map(|i| first + i)
                }));
                of(&places, &indices)
            };
        let beside = Vector3::new(2.0, 0.0, 0.0);
        assert_eq!(with(&places, beside, false), Some((0, None)));
        assert_eq!(with(&places, beside, true), None, "all that's seen of it is its far side");
        assert_eq!(with(&places, Vector3::ZERO, true), Some((0, None)), "a hollow in the big one");
        // All of it turned, and a tube whose one half is: two rings of it crossed into an 8
        let turned: Vec<i32> = big.as_chunks::<3>().0.iter().flat_map(|&[a, b, c]| [a, c, b]).collect();
        assert_eq!(of(&places, &turned), None);
        let (rings, about) = (40, 24);
        let eight: Vec<Vector3> = (0..rings * about)
            .map(|i| {
                let (around, along) = [(i / about, rings), (i % about, about)]
                    .map(|(k, of)| std::f32::consts::TAU * k as f32 / of as f32)
                    .into();
                let out = 3.0 + (2.0 * along).sin();
                Vector3::new(out * around.cos(), along.sin(), out * around.sin())
            })
            .collect();
        let at = |ring: usize, k: usize| (ring % rings * about + k % about) as i32;
        let squares = (0..rings).flat_map(|r| (0..about).map(move |k| (r, k)));
        let sheet: Vec<i32> = squares
            .flat_map(|(r, k)| {
                let [a, b, c, d] = [at(r, k), at(r, k + 1), at(r + 1, k + 1), at(r + 1, k)];
                [a, b, c, a, c, d]
            })
            .collect();
        assert_eq!(of(&eight, &sheet), None);
    }

    #[test]
    fn corners_at_one_place_are_one() {
        // Each triangle's own three corners, as a mesh with faces of several colors or seams has them
        let (places, indices) = ball(12, 12);
        let split: Vec<Vector3> = indices.iter().map(|&i| places[i as usize]).collect();
        let own: Vec<i32> = (0..indices.len() as i32).collect();
        assert!(open(&split, &own, &own).is_none());
        assert!(open(&places, &indices, &own).is_some_and(|open| open.corners.iter().all(|&c| !c)));
    }
}
