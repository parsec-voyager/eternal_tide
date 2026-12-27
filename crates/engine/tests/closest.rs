//! The point of a set of triangles nearest a point ([`eternal_return_engine::closest`]): against every triangle tried
//! one by one, and by hand on a square.

use eternal_return_engine::closest::{Triangles, nearest_on_triangle, ray_triangle};

#[test]
fn a_square_by_hand() {
    // The unit square in z = 0 as two triangles
    let square = Triangles::new(vec![
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
        [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
    ]);
    assert_eq!(square.nearest([0.25, 0.5, 2.0]), Some(([0.25, 0.5, 0.0], 2.0)), "over it: straight down");
    assert_eq!(square.nearest([2.0, 0.5, 0.0]), Some(([1.0, 0.5, 0.0], 1.0)), "beside it: its side");
    assert_eq!(square.nearest([-3.0, -4.0, 0.0]), Some(([0.0, 0.0, 0.0], 5.0)), "off a corner: the corner");
    assert_eq!(square.nearest_triangle([0.75, 0.25, 1.0]).map(|(_, _, t)| t), Some(0), "the triangle under it");
    assert_eq!(square.nearest_triangle([0.25, 0.75, 1.0]).map(|(_, _, t)| t), Some(1));
    assert_eq!(Triangles::new(vec![]).nearest([0.0; 3]), None);
    // A ray down at it hits it 2 away; one pointing away, or past it, hits nothing
    assert_eq!(square.ray([0.25, 0.75, 2.0], [0.0, 0.0, -1.0]), Some((2.0, 1)));
    assert_eq!(square.ray([0.25, 0.75, 2.0], [0.0, 0.0, 1.0]), None);
    assert_eq!(square.ray([1.5, 0.5, 2.0], [0.0, 0.0, -1.0]), None);
    // The box about both, and about the first alone: its middle and how far its corners are from there
    assert_eq!(square.about(0, 2), ([0.5, 0.5, 0.0], 0.5f64.sqrt()));
    let tall = Triangles::new(vec![[[0.0; 3]; 3], [[1.0, 0.0, 0.0], [4.0, 0.0, 0.0], [1.0, 4.0, 0.0]]]);
    assert_eq!(tall.about(1, 1), ([2.5, 2.0, 0.0], 2.5), "the second's own");
    assert_eq!(tall.about(1, 0).1, 0.0, "about none of them: no reach");
}

#[test]
fn the_tree_finds_what_trying_every_triangle_finds() {
    // A few thousand triangles of many sizes, scattered (a fixed pseudo-random walk), and points among them
    let mut seed = 7u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut triangles = Vec::new();
    for _ in 0..3000 {
        let size = 10f64.powf(random() * 6.0 - 3.0);
        let c = [random() * 100.0, random() * 100.0, random() * 100.0];
        let mut corner =
            || [c[0] + size * (random() - 0.5), c[1] + size * (random() - 0.5), c[2] + size * (random() - 0.5)];
        triangles.push([corner(), corner(), corner()]);
    }
    let tree = Triangles::new(triangles.clone());
    for _ in 0..200 {
        let p = [random() * 120.0 - 10.0, random() * 120.0 - 10.0, random() * 120.0 - 10.0];
        let (_, found) = tree.nearest(p).unwrap();
        let every = triangles
            .iter()
            .map(|t| {
                let q = nearest_on_triangle(p, t[0], t[1], t[2]);
                ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) + (q[2] - p[2]).powi(2)).sqrt()
            })
            .fold(f64::INFINITY, f64::min);
        assert_eq!(found, every, "at {p:?}");
        // A ray from there: the first hit, as trying every triangle finds it
        let d = [random() - 0.5, random() - 0.5, random() - 0.5];
        let first = triangles.iter().filter_map(|t| ray_triangle(p, d, t[0], t[1], t[2])).fold(f64::INFINITY, f64::min);
        assert_eq!(tree.ray(p, d).map_or(f64::INFINITY, |(t, _)| t), first, "a ray from {p:?} along {d:?}");
    }
}

#[test]
fn a_tree_grown_on_many_threads_finds_every_triangle() {
    // A plate of 512 x 512 squares, rough so that no two of its corners are as high: over each of some corners (more
    // than the threads each have a share of), the nearest is that corner, and a ray down meets it there
    let n = 512;
    let high = |i: usize, j: usize| ((i * 7919 + j * 104_729) % 4096) as f64 / 65536.0;
    let at = |i: usize, j: usize| [i as f64, j as f64, high(i, j)];
    let squares = (0..n).flat_map(|i| (0..n).map(move |j| (i, j)));
    let plate = Triangles::new(
        squares
            .flat_map(|(i, j)| {
                let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                [[a, b, c], [a, c, d]]
            })
            .collect(),
    );
    for (i, j) in (1..n).step_by(9).flat_map(|i| (1..n).step_by(9).map(move |j| (i, j))) {
        let [x, y, z] = at(i, j);
        let (found, far) = plate.nearest([x, y, z]).unwrap();
        assert!(far == 0.0 && found == [x, y, z], "at corner {i}, {j}: {found:?}, {far} off");
        let (far, _) = plate.ray([x + 0.25, y + 0.5, 3.0], [0.0, 0.0, -1.0]).unwrap();
        assert!((2.9..=3.0).contains(&far), "down beside corner {i}, {j}: {far}");
    }
}

#[test]
fn a_ray_along_a_boxes_face_meets_whats_in_it() {
    // A plate of small squares, and a ray square to it from over each square's corners and sides, their coordinates its
    // own to the bit: it runs along the faces of the tree's boxes that end there (a view straight ahead or straight down,
    // over a model made of round numbers), whichever way it goes, by zeros of either sign
    let n = 12;
    let at = |i: i32| f64::from(i) * 0.25 - 1.5;
    for axis in 0..3 {
        // (the plate's own two axes and the one it's square to)
        let place = |u: f64, v: f64, w: f64| {
            let mut p = [0.0; 3];
            (p[(axis + 1) % 3], p[(axis + 2) % 3], p[axis]) = (u, v, w);
            p
        };
        let square = |i: i32, j: i32| {
            let [a, b, c, d] = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| place(at(i), at(j), 0.0));
            [[a, b, c], [a, c, d]]
        };
        let plate = Triangles::new((0..n).flat_map(|i| (0..n).flat_map(move |j| square(i, j))).collect());
        for (i, j) in (1..2 * n).flat_map(|i| (1..2 * n).map(move |j| (i, j))) {
            let (u, v) = (0.5 * (at(i / 2) + at((i + 1) / 2)), 0.5 * (at(j / 2) + at((j + 1) / 2)));
            for (from, zero) in [(2.0, 0.0), (2.0, -0.0), (-2.0, 0.0), (-2.0, -0.0)] {
                let mut way = [zero; 3];
                way[axis] = -f64::signum(from);
                let met = plate.ray(place(u, v, from), way).map(|(far, _)| far);
                assert_eq!(met, Some(2.0), "from {from} over ({u}, {v}) along {way:?}");
            }
        }
    }
}
