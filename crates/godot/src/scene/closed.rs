//! Whether a mesh has an outside only: faces all round, each looking out. From outside such a one nobody sees the far
//! side of a face, so those turned away from the eye needn't be drawn: a third of a scene's triangles, its outlines
//! counted. One that a hole or two are left in, small beside it, counts too, but for its parts at the holes, and those
//! that show through them (seen.rs): Boolean modifiers and hands leave a triangle out here and there, or one turned over.

use godot::builtin::Vector3;

/// How long the sides of a mesh's holes may be together, in what it reaches across, for it to count as closed
const HOLES: f32 = 0.2;

/// Where a mesh that's closed all but for a few holes is open
pub(super) struct Open {
    /// Which corners are at a hole's sides, or at those of a face that's turned over
    pub corners: Vec<bool>,
    /// The middle of its holes, and how far they reach from there; None: it has none
    pub hole: Option<(Vector3, f32)>,
}

/// Where these triangles, over corners at so many places, are open: None if they make no closed mesh at all. (`at`:
/// each corner's place, those at one place alike.)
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
    if most == 0.0 {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A ball of so many squares about and between its poles, two triangles each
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
                    indices.extend([a, b, c]);
                }
                if row + 1 < between {
                    indices.extend([a, c, d]);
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
    fn corners_at_one_place_are_one() {
        // Each triangle's own three corners, as a mesh with faces of several colors or seams has them
        let (places, indices) = ball(12, 12);
        let split: Vec<Vector3> = indices.iter().map(|&i| places[i as usize]).collect();
        let own: Vec<i32> = (0..indices.len() as i32).collect();
        assert!(open(&split, &own, &own).is_none());
        assert!(open(&places, &indices, &own).is_some_and(|open| open.corners.iter().all(|&c| !c)));
    }
}
