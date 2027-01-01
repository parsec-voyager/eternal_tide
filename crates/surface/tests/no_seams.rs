//! The map's own surface as drawn has no seams: beside a finer cell a coarser one's side was one straight line where
//! the finer ones' goes from point to point of the surface, and the sky showed through between the two, a pixel here and
//! there on a bent floor (31 December 2026).

mod common;

use common::odd::folded;
use common::{Dice, Mesh, V3, cells, cube, icosahedron, length, less, made, sheet};
use dashu::integer::IBig;
use eternal_return_engine::below::World;
use eternal_return_engine::seams::closed;
use eternal_return_surface::Surface;
use std::collections::HashMap;

/// How far out the surface is built, a drone 1 up
const REACH: f64 = 64.0;

/// The sides only one of the polygons has, but for those by the walls of the cube they are cut to (past what's drawn: a
/// coarse side and the finer ones along it are cut there at places of their own)
fn lone(polygons: &[Vec<V3>]) -> Vec<[V3; 2]> {
    let mut sides: HashMap<[[u64; 3]; 2], (usize, [V3; 2])> = HashMap::new();
    for polygon in polygons {
        for (k, a) in polygon.iter().enumerate() {
            let b = &polygon[(k + 1) % polygon.len()];
            let mut ends = [a, b].map(|p| p.map(|x| (x + 0.0).to_bits()));
            ends.sort();
            sides.entry(ends).or_insert((0, [*a, *b])).0 += 1;
        }
    }
    let walls = |side: &[V3; 2]| side.iter().flatten().any(|x| x.abs() > 0.8 * REACH);
    sides.into_values().filter(|(count, side)| *count == 1 && side[0] != side[1] && !walls(side)).map(|x| x.1).collect()
}

/// A world so many levels down (k a level), its anchor at these shares of face 0 (and so many cells on)
fn down(map: &Surface, levels: usize, [u, v]: [(i64, i64); 2]) -> World {
    let n = IBig::from(map.k).pow(levels);
    let at = |(share, on): (i64, i64)| &n * IBig::from(share) / IBig::from(1000) + IBig::from(on);
    World::new(n.clone(), map.rho, 0, at(u), at(v))
}

/// What's drawn of a map's own surface about a drone 1 up from its anchor's point, before and after its seams are closed
fn drawn(map: &Surface, world: &World, what: &str) -> [Vec<Vec<V3>>; 2] {
    let (chart, k) = (map.chart(), map.k as u32);
    let about = |f: usize, base: V3, reach: f64| {
        map.asked(|| world.face_about_from(&chart, f, map.mesh.sides(f), base, reach, k, None)).unwrap()
    };
    let up = about(0, [0.0; 3], 1.0).normals[0][0];
    let (mut polygons, mut normals, mut open) = (Vec::new(), Vec::new(), Vec::<Vec<bool>>::new());
    for f in 0..map.mesh.len() {
        let found = about(f, up, REACH);
        let on_open = |side: &Option<usize>| side.is_some_and(|side| map.mesh.across(f, side).is_none());
        open.extend(found.sides.iter().map(|sides| sides.iter().map(on_open).collect()));
        polygons.extend(found.cells);
        normals.extend(found.normals);
    }
    let were = polygons.clone();
    closed(&mut polygons, &mut normals, &open);
    for ((was, now), lit) in were.iter().zip(&polygons).zip(&normals) {
        assert_eq!(now.len(), lit.len(), "{what}: a normal a corner");
        // (its own corners stay, to under half a pixel, in their order)
        let mut rest = now.iter();
        for corner in was {
            let near = |p: &&V3| length(less(**p, *corner)) <= 5e-4 * length(*corner);
            assert!(rest.any(|p| near(&p)), "{what}: a corner of {was:?} not in {now:?}");
        }
    }
    [were, polygons]
}

fn stretched((points, faces): Mesh, by: V3) -> Mesh {
    (points.into_iter().map(|p| [0, 1, 2].map(|k| by[k] * p[k])).collect(), faces)
}

#[test]
fn the_maps_own_surface_is_drawn_with_no_seams() {
    let maps = [
        ("a smooth cube", cube(), "catmull_clark"),
        ("a smooth plank", stretched(cube(), [2.0, 0.3, 1.0]), "catmull_clark"),
        ("a smooth ball", icosahedron(), "loop"),
        ("a flat-faced ball", icosahedron(), "bilinear"),
    ];
    for (name, mesh, chart) in maps {
        let mut closed_up = 0;
        for k in [2, 3] {
            let map = made(cells(&mesh, chart, "0 0 0 0 0", k));
            for levels in [3usize, 6, 12, 40] {
                let place = format!("{name}, {k} a level, {levels} down");
                let [were, now] = drawn(&map, &down(&map, levels, [(300, 0), (200, 0)]), &place);
                let left = lone(&now);
                closed_up += lone(&were).len();
                assert!(left.is_empty(), "{place}: {} open sides, {:?}", left.len(), left[0]);
            }
        }
        assert!(closed_up > 100, "{name}: {closed_up} open sides to close");
    }
}

/// Where a smooth map's surface is still its float points two faces tell a point of the side they share apart by up to
/// 2e-5 of its distance (a review's find)
#[test]
fn nor_with_any_where_two_faces_tell_a_point_apart() {
    let map = made(cells(&stretched(cube(), [7.3, 5.1, 11.7]), "catmull_clark", "0 0 0 0 0", 2));
    for levels in 25..=36 {
        for (along, side) in [123, 341, 777].into_iter().flat_map(|along| (0..4).map(move |side| (along, side))) {
            let place = format!("{levels} down, {along} thousandths along side {side}");
            let by = [[(along, 0), (0, 3)], [(1000, -3), (along, 0)], [(along, 0), (1000, -3)], [(0, 3), (along, 0)]];
            let [_, now] = drawn(&map, &down(&map, levels, by[side]), &place);
            let left = lone(&now);
            assert!(left.is_empty(), "{place}: {} open sides, {:?}", left.len(), left[0]);
        }
    }
}

/// On tightly folded shapes too (a review's find: 35 of 400 of them had some)
#[test]
fn nor_with_any_on_folded_shapes() {
    let mut left = Vec::new();
    for seed in 0..40 {
        let mut dice = Dice::new(seed);
        let triangles = dice.below(2) == 0;
        let mesh = folded(&mut dice, triangles);
        let map = made(cells(&mesh, if triangles { "loop" } else { "catmull_clark" }, "0 0 0 0 0", 2));
        let (levels, place) = (dice.below(12), [0, 1].map(|_| (50 + dice.below(400) as i64, 0)));
        let [_, now] = drawn(&map, &down(&map, levels, place), &format!("seed {seed}"));
        let open = lone(&now).len();
        if open > 0 {
            left.push((seed, open));
        }
    }
    assert!(left.is_empty(), "open sides: {left:?}");
}

/// The holes of a mesh stay open however far off the drone is: a small one's sides look just like those of a seam
/// (a review's find: they were drawn closed)
#[test]
fn a_meshs_own_holes_stay_open() {
    const WIDE: usize = 24;
    let at = |i: usize, j: usize| i * (WIDE + 1) + j;
    let points = (0..=WIDE).flat_map(|i| (0..=WIDE).map(move |j| [i as f64, j as f64, 0.0])).collect();
    let mut faces = Vec::new();
    for (i, j) in (0..WIDE).flat_map(|i| (0..WIDE).map(move |j| (i, j))) {
        faces.push(vec![at(i, j), at(i + 1, j), at(i, j + 1)]);
        if i % 2 == 0 || j % 2 == 0 {
            faces.push(vec![at(i + 1, j + 1), at(i, j + 1), at(i + 1, j)]);
        }
    }
    let area = |polygons: &[Vec<V3>]| -> f64 {
        let half = |a: V3, b: V3, c: V3| {
            let (p, q) = (less(b, a), less(c, a));
            let cross = [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
            length(cross) / 2.0
        };
        polygons.iter().flat_map(|p| (2..p.len()).map(move |k| half(p[0], p[k - 1], p[k]))).sum()
    };
    let mesh = (points, faces);
    for chart in ["bilinear", "loop"] {
        // (a unit is the drone's height: the holes 1 / 100 of it wide)
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        let [were, now] = drawn(&map, &World::new(IBig::ONE, 0.01, 0, IBig::ZERO, IBig::ZERO), chart);
        let (was, is) = (area(&were), area(&now));
        assert!(were.len() > 100 && (is / was - 1.0).abs() < 1e-3, "{chart}: an area of {was} drawn as {is}");
    }
}

/// Whatever the polygons are, points past a float's range, all in one place or a hair's breadth apart: it ends, with a
/// normal a corner and no fewer corners than there were
#[test]
fn any_polygons_at_all_are_gone_through() {
    let mut dice = Dice::new(31);
    for _ in 0..20_000 {
        let scale = [1e-300, 1e-12, 1.0, 1e9, 1e300, 1e308][dice.below(6)];
        let odd = [f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 0.0, -0.0, f64::MAX, f64::MIN_POSITIVE];
        let one = |dice: &mut Dice| match dice.below(12) {
            0 => odd[dice.below(7)],
            1 | 2 => scale * (1.0 + dice.below(3) as f64 / 4096.0),
            _ => scale * (dice.below(5) as f64 - 2.0),
        };
        let count = 1 + dice.below(8);
        let mut polygons: Vec<Vec<V3>> =
            (0..count).map(|_| (0..dice.below(6)).map(|_| [0; 3].map(|_| one(&mut dice))).collect()).collect();
        let were: Vec<usize> = polygons.iter().map(Vec::len).collect();
        let mut normals: Vec<Vec<V3>> = were.iter().map(|n| vec![[0.0, 0.0, 1.0]; *n]).collect();
        let open: Vec<Vec<bool>> = were.iter().map(|n| vec![false; *n]).collect();
        closed(&mut polygons, &mut normals, &open);
        assert!(polygons.iter().zip(&normals).zip(&were).all(|((p, n), was)| p.len() == n.len() && p.len() >= *was));
    }
}

/// A finely cut sheet seen from so far that its faces are under half a pixel stays whole: points that near each other are
/// one, and the same point was told now as one of them, now as another (a review's find)
#[test]
fn a_finely_cut_thing_far_off_stays_whole() {
    const ACROSS: usize = 120;
    let map = made(cells(&sheet(ACROSS), "bilinear", "0 0 0 0 0", 2));
    for wide in [0.1, 0.03, 0.01] {
        let world = World::new(IBig::ONE, wide / 2.0, 0, IBig::ZERO, IBig::ZERO);
        let [were, now] = drawn(&map, &world, "a sheet");
        let (rim, left) = (lone(&were).len(), lone(&now).len());
        assert!(rim == 4 * ACROSS && left <= rim, "{wide} wide from 1 off: {left} open sides, {rim} on its rim");
    }
}
