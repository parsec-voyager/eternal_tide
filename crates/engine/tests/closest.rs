//! The point of a set of triangles nearest a point ([`eternal_return_engine::closest`]), and what else is asked of them:
//! against every triangle tried one by one, and by hand on a square.

use eternal_return_engine::closest::{Block, Triangles, nearest_on_triangle, ray_triangle};

type V3 = [f64; 3];

/// Numbers from 0 to 1, the same every time
fn numbers(mut seed: u64) -> impl FnMut() -> f64 {
    move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Triangles of many sizes, scattered through a box 100 wide
fn scattered(count: usize, random: &mut impl FnMut() -> f64) -> Vec<[V3; 3]> {
    let one = |_| {
        let size = 10f64.powf(random() * 6.0 - 3.0);
        let c = [random() * 100.0, random() * 100.0, random() * 100.0];
        let mut corner = || c.map(|x| x + size * (random() - 0.5));
        [corner(), corner(), corner()]
    };
    (0..count).map(one).collect()
}

fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|k| a[k] - b[k])
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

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
    let mut random = numbers(7);
    let triangles = scattered(3000, &mut random);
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
        // And all it goes through, by the side it comes at them from
        let mut through = Vec::new();
        tree.through(p, d, |t, front| through.push((t, front)));
        through.sort_unstable();
        let all = triangles.iter().enumerate().filter(|(_, t)| ray_triangle(p, d, t[0], t[1], t[2]).is_some());
        let all = all.map(|(i, &[a, b, c])| (i, dot(d, cross(sub(b, a), sub(c, a))) < 0.0));
        assert_eq!(through, all.collect::<Vec<_>>(), "all along {d:?} from {p:?}");
    }
}

#[test]
fn a_ray_out_of_a_box_leaves_it_once_more_than_it_comes_in() {
    // A box of twelve triangles looking out: from inside, a ray's last is come at from its back; from outside, as many
    // from the front as from the back
    let at = |i: usize| [0, 1, 2].map(|k| f64::from(u8::from(i >> k & 1 == 1)));
    let sides = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let of = |[a, b, c, d]: [usize; 4]| [[at(a), at(b), at(c)], [at(a), at(c), at(d)]];
    let tree = Triangles::new(sides.into_iter().flat_map(of).collect());
    let depth = |p: V3, way: V3| {
        let mut depth = 0;
        tree.through(p, way, |_, front| depth += if front { -1 } else { 1 });
        depth
    };
    let mut random = numbers(3);
    for _ in 0..200 {
        let way = [random() - 0.5, random() - 0.5, random() - 0.5];
        assert_eq!(depth([0.1 + 0.8 * random(), 0.1 + 0.8 * random(), 0.1 + 0.8 * random()], way), 1);
        assert_eq!(depth([1.1 + random(), 3.0 * random() - 1.0, 3.0 * random() - 1.0], way), 0);
    }
    Triangles::new(vec![]).through([0.0; 3], [1.0; 3], |_, _| panic!("nothing there"));
}

/// Whether some of a triangle is in a block: what's left of it, cut off at each of the block's six sides
fn is_in(block: &Block, triangle: &[V3; 3]) -> bool {
    let mut left = triangle.map(|p| block.axes.map(|axis| dot(axis, sub(p, block.middle)))).to_vec();
    for (k, side) in (0..3).flat_map(|k| [(k, 1.0), (k, -1.0)]) {
        let over = |p: &V3| side * p[k] - block.half[k];
        let mut kept = Vec::new();
        for (i, a) in left.iter().enumerate() {
            let b = &left[(i + 1) % left.len()];
            let (at_a, at_b) = (over(a), over(b));
            if at_a <= 0.0 {
                kept.push(*a);
            }
            if (at_a <= 0.0) != (at_b <= 0.0) {
                let share = at_a / (at_a - at_b);
                kept.push(std::array::from_fn(|i| a[i] + share * (b[i] - a[i])));
            }
        }
        left = kept;
    }
    !left.is_empty()
}

#[test]
fn a_block_touches_whats_in_it() {
    let mut random = numbers(5);
    let triangles = scattered(3000, &mut random);
    let tree = Triangles::new(triangles.clone());
    // (the triangles of each owner near one another, as an object's are: by where they are along x)
    let of: Vec<usize> = triangles.iter().map(|t| (t[0][0] / 5.0).clamp(0.0, 19.0) as usize).collect();
    let owners = tree.owners(&of, 20);
    let mut told = 0;
    for _ in 0..500 {
        // Any way round: an axis at random, one square to it, and the one square to both
        let mut way = || {
            let way = [random() - 0.5, random() - 0.5, random() - 0.5];
            way.map(|x| x / dot(way, way).sqrt())
        };
        let (x, other) = (way(), way());
        let y = cross(x, other);
        let y = y.map(|c| c / dot(y, y).sqrt());
        let middle = [random() * 100.0, random() * 100.0, random() * 100.0];
        let half = [0, 1, 2].map(|_| 10f64.powf(random() * 3.0 - 2.0));
        let block = Block { middle, axes: [x, y, cross(x, y)], half };
        let mut found = Vec::new();
        tree.touching(&block, &owners, |owner| found.push(owner));
        found.sort_unstable();
        let mut all: Vec<usize> =
            triangles.iter().zip(&of).filter(|(t, _)| is_in(&block, t)).map(|(_, &owner)| owner).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(found, all, "{block:?}");
        told += found.len();
    }
    assert!(told > 300, "enough of them touched to tell: {told}");
}

#[test]
fn those_that_look_big_are_found_a_little_at_a_time() {
    let mut random = numbers(9);
    let triangles = scattered(3000, &mut random);
    let tree = Triangles::new(triangles.clone());
    let biggest = tree.biggest();
    let far = |p: V3, q: V3| dot(sub(p, q), sub(p, q)).sqrt();
    for (least, start) in [(0.5, 0.0), (0.01, 0.0), (0.01, 5.0), (1e-4, 20.0)] {
        for _ in 0..20 {
            let p = [random() * 100.0, random() * 100.0, random() * 100.0];
            let mut all = Vec::new();
            for (i, &[a, b, c]) in triangles.iter().enumerate() {
                let across = cross(sub(b, a), sub(c, a));
                let size = 0.5 * dot(across, across).sqrt() / far(nearest_on_triangle(p, a, b, c), p).powi(2);
                if size >= least && [a, b, c].iter().any(|&corner| far(corner, p) >= start) {
                    all.push(i);
                }
            }
            let (mut search, mut found, mut looks) = (tree.search(p, start), Vec::new(), 1);
            while !tree.big_from(&mut search, &biggest, least, 40, |t, _| found.push(t)) {
                looks += 1;
            }
            found.sort_unstable();
            assert_eq!(found, all, "{least} from {p:?}, from {start} on");
            assert!(least > 1e-3 || looks > 1, "it took more than one");
        }
    }
    let none = Triangles::new(vec![]);
    assert!(none.big_from(&mut none.search([0.0; 3], 0.0), &none.biggest(), 0.0, 1, |_, _| panic!("nothing there")));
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
