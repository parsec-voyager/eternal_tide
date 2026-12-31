//! Smooth maps with borders (an open edge, a line between quads and triangles), past 2^32 cells across a face, where the
//! point below is searched for on exact pieces. Till 25 December 2026 there was none there, nor by some corners of seven
//! or eight triangles anywhere on such a map: a dive onto one froze.

mod common;

use common::odd::{kites, thirty};
use common::{Dice, Mesh, V3, cells, cube, fan, house, icosahedron, length, less, made, octahedron, sheet};
use dashu::base::BitTest;
use dashu::integer::IBig;
use eternal_return_engine::below::{Below, World, below, on_faces};
use eternal_return_engine::numbers::{integer_ratio, quotient};
use eternal_return_surface::floor::Look;
use eternal_return_surface::flown::{Ask, Flown};
use eternal_return_surface::laid::Laid;
use eternal_return_surface::{Surface, world_text};
use std::sync::Arc;

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// How high the cameras are (the point below is no further than that, however the surface bends)
const HEIGHT: f64 = 3.0;

/// A point of a map, in eighths of a face's side: which face, and where in it
type Spot = (usize, [i64; 2]);

/// The map of a mesh, a point of it on a border or by a corner of a map that has one, and how many halvings down to look
fn spots() -> Vec<(&'static str, Surface, Spot, usize)> {
    let made = |mesh: &Mesh, chart: &str| made(cells(mesh, chart, "0 0 0 0 0", 2));
    let between = {
        let map = made(&house(), "stam_loop");
        let other = |f: usize, s: usize| map.mesh.across(f, s).is_some_and(|g| map.mesh.sides(g) == 3);
        // (a quad's side: from its corner s to the next)
        let quad = (0..map.mesh.len()).filter(|&f| map.mesh.sides(f) == 4);
        let (f, s) = quad.flat_map(|f| (0..4).map(move |s| (f, s))).find(|&(f, s)| other(f, s)).unwrap();
        (f, [[3, 0], [8, 3], [3, 8], [0, 3]][s])
    };
    vec![
        ("a corner of seven triangles", made(&fan(7, false), "loop"), (0, [0, 0]), 200),
        ("a corner of eight triangles", made(&fan(8, false), "loop"), (0, [0, 0]), 200),
        ("an open edge's corner of five triangles", made(&fan(5, true), "loop"), (0, [0, 0]), 200),
        ("an open edge of quads", made(&sheet(4), "catmull_clark"), (0, [3, 0]), 200),
        // (a corner of one quad: 2^200 cells across, a point 3 steps off it along the edges is 2^100 of them into the
        // face, more than a float has digits for)
        ("a corner of the open edge of quads", made(&sheet(4), "catmull_clark"), (0, [0, 0]), 60),
        ("a side between a quad and a triangle", made(&house(), "stam_loop"), between, 200),
    ]
}

/// The world 2^bits cells across a face whose anchor is the spot
fn world(map: &Surface, (face, at): Spot, bits: usize) -> World {
    let [u, v] = at.map(|x| IBig::from(x) << (bits - 3));
    World::new(IBig::ONE << bits, map.rho, face, u, v)
}

/// Where a point below was said to be, from the anchor, against where the surface has it exactly
fn off(map: &Surface, world: &World, found: &Below) -> f64 {
    let finer = 24 + world.n.bit_len();
    let of = |base: &IBig, d: f64| {
        let (over, halvings) = integer_ratio(d).unwrap();
        (base << finer) + ((over << finer) >> halvings)
    };
    let n = &world.n << finer;
    let (i, j) = (of(&found.base.0, found.d[0]), of(&found.base.1, found.d[1]));
    length(less(map.asked(|| world.offset_at(&map.chart(), found.face, &i, &j, &n)).unwrap(), found.foot))
}

/// Cameras HEIGHT over points of the faces round the anchor, `far` from it: in each face toward its corners and its
/// middle
fn cameras(map: &Surface, world: &World, far: f64) -> Vec<V3> {
    let (chart, bits) = (map.chart(), world.n.bit_len() - 1);
    let n = &world.n << (bits + 20);
    let key = map.mesh.key(world.face, &world.u, &world.v, &world.n);
    let mut found = Vec::new();
    for face in 0..map.mesh.len() {
        let Some((i, j)) = map.mesh.param_in(&key, &world.n, face) else { continue };
        let from = [i, j].map(|x| x << (bits + 20));
        // (24ths of a side)
        let ends: &[[i64; 2]] = match map.mesh.sides(face) {
            3 => &[[0, 0], [24, 0], [0, 24], [8, 8]],
            _ => &[[0, 0], [24, 0], [24, 24], [0, 24], [12, 12]],
        };
        for end in ends {
            let way = [0, 1].map(|k| (&n * IBig::from(end[k])) / IBig::from(24) - &from[k]);
            if way.iter().all(|x| *x == IBig::ZERO) {
                continue;
            }
            // Halved till it's no further than `far`
            let (mut near, mut out) = (2 * bits + 20, 0);
            let at = |halvings: usize| [0, 1].map(|k| &from[k] + (&way[k] >> halvings));
            let place = |[i, j]: &[IBig; 2]| map.asked(|| world.offset_at(&chart, face, i, j, &n)).unwrap();
            while near - out > 1 {
                let middle = (near + out) / 2;
                if length(place(&at(middle))) > far { out = middle } else { near = middle }
            }
            let point = at(near);
            // (its normal a millionth of the side further in)
            let middle = if map.mesh.sides(face) == 3 { 1.0 / 3.0 } else { 0.5 };
            let [u, v] = point.each_ref().map(|x| quotient(x, &n)).map(|x| x + 1e-6 * (middle - x));
            let normal = map.asked(|| chart.normals(&[face as i64], &[u], &[v])).unwrap()[0];
            let point = place(&point);
            found.push([0, 1, 2].map(|k| point[k] + HEIGHT * normal[k]));
        }
    }
    found
}

/// A point below everywhere round it, a point of the surface, and no further than one that's known to be there
#[test]
fn theres_a_point_below_by_every_border() {
    for (name, map, spot, deepest) in spots() {
        for bits in [33, 60, deepest] {
            let world = world(&map, spot, bits);
            for far in [0.3, 3.0, 30.0] {
                for camera in cameras(&map, &world, far) {
                    let found = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, camera, None));
                    let found = found.unwrap_or_else(|why| panic!("{name}, 2^{bits} cells, {far} off: {why:?}"));
                    let (height, off) = (length(less(found.foot, camera)), off(&map, &world, &found));
                    assert!(
                        height < HEIGHT * (1.0 + 1e-4) && off < 1e-6,
                        "{name}, 2^{bits} cells, {far} off: {height} down, to {off} off the surface"
                    );
                }
            }
        }
    }
}

/// A dive onto a border goes on past 2^32 cells, and the floor is worked out there
#[test]
fn a_dive_onto_a_border_goes_on() {
    // (few levels: by borders their tiles take a millisecond each)
    let look = Look { focal: 20.0, half_width: 0.05, outline: 0.2, radius: 4.0, min_bar_px: 6.0, fade: vec![1.5, 3.0] };
    for (name, map, spot, deepest) in spots() {
        let map = Arc::new(map);
        let mut flown = Flown::new(map.clone());
        let mut flown_at = |bits: usize, floor: bool| -> Result<(), String> {
            let world = world(&map, spot, bits);
            let text = format!("{bits} 2 {} {:x} {:x}", world.face, world.u, world.v);
            let camera = cameras(&map, &world, 0.3)[0];
            let height = length(flown.way_down(&text, camera)?);
            assert!(height < HEIGHT * (1.0 + 1e-4), "{name}, 2^{bits} cells: {height} down");
            if floor {
                let ask = Ask {
                    text: &text,
                    camera,
                    view: 4.0 * HEIGHT,
                    window: 1.25,
                    cells: 4.0,
                    look: Some(&look),
                    now: 0.0,
                    first: true,
                    workers: false,
                    budget: 60.0,
                };
                let levels = flown.tick(&ask)?.levels.unwrap().written;
                assert!(levels.len() > 20, "{name}, 2^{bits} cells: {} levels", levels.len());
            }
            Ok(())
        };
        for bits in 28..=40 {
            // (by the corner of one quad a floor takes 2 s at 30 halvings and 8 at 40)
            let floor = bits == 40 && deepest > 60;
            flown_at(bits, floor).unwrap_or_else(|why| panic!("{name}, 2^{bits} cells: {why}"));
        }
    }
}

/// A corner no border comes to is as on any other map, though this one has an open edge: before 2^32 cells across a
/// face too, where floats look for the point below
#[test]
fn a_corner_off_the_border_is_told_exactly() {
    for n in [5, 7, 8] {
        let map = made(cells(&fan(n, false), "loop", "0 0 0 0 0", 2));
        for bits in [10, 20, 25, 28, 31] {
            let world = world(&map, (0, [0, 0]), bits);
            for far in [0.3, 3.0, 30.0] {
                for camera in cameras(&map, &world, far) {
                    let found =
                        map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, camera, None)).unwrap();
                    let (height, off) = (length(less(found.foot, camera)), off(&map, &world, &found));
                    assert!(
                        height < HEIGHT * (1.0 + 1e-3) && off < 1e-4 * HEIGHT,
                        "{n} triangles, 2^{bits} cells, {far} off: {height} down, to {off} off the surface"
                    );
                }
            }
        }
    }
}

/// Out past an open edge the point below is the nearest of the edge, not only the one straight in by the face's
/// parameters, which on a stretched face, or by a corner of the edge, is far along it
#[test]
fn off_an_open_edge_the_nearest_of_it_is_found() {
    let (points, faces) = sheet(2);
    let stretched: Mesh = (points.iter().map(|p| [4.0 * p[0] + p[1], 0.25 * p[1], 4.0 * p[2]]).collect(), faces);
    let mut dice = Dice::new(7);
    for (name, mesh, chart) in [
        ("a stretched sheet", stretched, "catmull_clark"),
        ("seven triangles", fan(7, false), "loop"),
        ("half of five", fan(5, true), "loop"),
    ] {
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        let open = |f: usize| (0..map.mesh.sides(f)).find(|&s| map.mesh.across(f, s).is_none());
        let (face, side) = (0..map.mesh.len()).find_map(|f| open(f).map(|s| (f, s))).unwrap();
        for bits in [6, 12, 25] {
            let n = IBig::ONE << bits;
            // (so far along the side, on a level so many halvings finer)
            let along = |t: IBig, finer: usize| {
                let (n, zero) = (&n << finer, IBig::ZERO);
                match (map.mesh.sides(face), side) {
                    (_, 0) => (t, zero),
                    (4, 1) => (n, t),
                    (4, 2) => (&n - t, n),
                    (_, 1) => (n - &t, t),
                    _ => (zero, n - t),
                }
            };
            let middle = along((&n * IBig::from(3)) >> 3, 0);
            let world = World::new(n.clone(), map.rho, face, middle.0, middle.1);
            // The edge, a 32nd of a cell a step, 12 cells either way
            let edge: Vec<V3> = (-384..=384)
                .map(|k| {
                    let (i, j) = along((((&n * IBig::from(3)) >> 3) << 5) + IBig::from(k), 5);
                    map.asked(|| world.offset_at(&map.chart(), face, &i, &j, &(&n << 5))).unwrap()
                })
                .collect();
            let near = |p: V3| edge.iter().map(|q| length(less(*q, p))).fold(f64::INFINITY, f64::min);
            let mut foot = None;
            for _ in 0..60 {
                let camera = [0; 3].map(|_| 3.0 * dice.roll() - 1.5);
                for from in [None, foot.clone()] {
                    let found = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, camera, from.clone()));
                    let found = found.unwrap();
                    let (height, nearest) = (length(less(found.foot, camera)), near(camera));
                    assert!(
                        height <= 1.003 * nearest + 1e-6,
                        "{name}, 2^{bits} cells, {camera:?}: {height} down, {nearest} to the edge"
                    );
                    foot = Some((found.face, found.base.0, found.base.1));
                }
            }
        }
    }
}

/// By an uneven corner of an open edge the surface's steps one way are hundreds of times those another, and more the
/// deeper: straight over any place there the point below is no further than the place, from afar as from nearby. (45
/// halvings down it was up to 25 times as far at 1 place in 100 by the corner of one quad, at half of them by one of
/// seven triangles.)
#[test]
fn over_any_place_by_an_open_edges_corner_the_point_below_is_no_further() {
    for (name, mesh, chart) in [
        ("four triangles", fan(4, true), "loop"),
        ("five triangles", fan(5, true), "loop"),
        ("seven triangles", fan(7, true), "loop"),
        ("one quad", sheet(4), "catmull_clark"),
    ] {
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        for bits in [20usize, 33, 45, 80] {
            let mut dice = Dice::new(5);
            let world = world(&map, (0, [0, 0]), bits);
            let (n, fine) = (&world.n, &world.n << 40);
            let key = map.mesh.key(0, &world.u, &world.v, n);
            let faces: Vec<_> = (0..map.mesh.len()).filter_map(|f| Some((f, map.mesh.param_in(&key, n, f)?))).collect();
            let (mut tried, mut last) = (0, None);
            for k in 0..800 {
                // A place so many cells off the corner in one of its faces, every other time a small share of one
                let (face, (i, j)) = &faces[dice.below(faces.len())];
                let least = if k % 2 == 0 { 1.0 } else { 1.0 + 0.08 * bits as f64 };
                let far = 10f64.powf((4.0 + least) * dice.roll() - least);
                let [a, b] = [i, j].map(|at| {
                    let in_from = IBig::try_from((far * dice.roll() * 2f64.powi(40)).round()).unwrap();
                    if at.is_zero() { in_from } else { (at << 40) - in_from }
                });
                let inside = |x: &IBig| *x >= IBig::ZERO && *x <= fine;
                if !inside(&a) || !inside(&b) || map.mesh.sides(*face) == 3 && &a + &b > fine {
                    continue;
                }
                let place = map.asked(|| world.offset_at(&map.chart(), *face, &a, &b, &fine)).unwrap();
                if length(place) > 100.0 {
                    continue;
                }
                let [u, v] = [&a, &b].map(|x| quotient(x, &fine)).map(|x| x + 1e-6 * (0.3 - x));
                let normal = map.asked(|| map.chart().normals(&[*face as i64], &[u], &[v])).unwrap()[0];
                let high = 10f64.powf(2.0 * dice.roll() - 0.5);
                let camera = [0, 1, 2].map(|k| place[k] + high * normal[k]);
                for from in [None, last.clone()] {
                    let found = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, camera, from.clone()));
                    let found = found.unwrap();
                    let height = length(less(found.foot, camera));
                    assert!(
                        height < high * (1.0 + 1e-3),
                        "{name}, 2^{bits} cells, {high} over {place:?} from {from:?}: {height} down"
                    );
                    last = Some((found.face, found.base.0, found.base.1));
                }
                tried += 1;
            }
            assert!(tried > 60, "{name}, 2^{bits} cells: {tried} places");
        }
    }
}

/// The world's own first point is on the surface: come to fresh, the point below is no further than that
#[test]
fn the_point_below_is_no_further_than_where_the_world_begins() {
    let mut dice = Dice::new(11);
    let (points, faces) = sheet(3);
    let stretched: Mesh = (points.iter().map(|p| [0.25 * p[0], 2.0 * p[1], 4.0 * p[2]]).collect(), faces);
    let map = made(cells(&stretched, "catmull_clark", "0 0 0 0 0", 2));
    for bits in [3, 5, 12, 30] {
        let n = IBig::ONE << bits;
        for _ in 0..200 {
            let face = dice.below(map.mesh.len());
            let [u, v] = [0; 2].map(|_| (&n * IBig::from(dice.below(9))) >> 3);
            let world = World::new(n.clone(), map.rho, face, u, v);
            let camera = [0; 3].map(|_| 3.0 * dice.roll() - 1.5);
            let found = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, camera, None)).unwrap();
            let height = length(less(found.foot, camera));
            assert!(
                height <= length(camera) * (1.0 + 1e-6),
                "2^{bits} cells, {camera:?} from {} {} of face {face}: {height} down, {} to that",
                world.u,
                world.v,
                length(camera)
            );
        }
    }
}

/// Straight over a corner of many faces the point below is on the surface where it's said to be, at every depth: on a
/// map without a border as on one with. (By 40 splits toward it, 2^31 cells across a face, the pieces there are still
/// units wide: the height came out up to half off from 2^27 to 2^32 cells.)
#[test]
fn straight_over_a_corner_of_many_faces_the_point_below_is_told_exactly() {
    for n in [8usize, 14] {
        let ring = |points: usize, r: f64, z: f64| {
            let turn = std::f64::consts::TAU / points as f64;
            (0..points).map(move |k| [r * (turn * k as f64).cos(), r * (turn * k as f64).sin(), z])
        };
        // Two pyramids foot to foot; and quads round a point, more round them
        let next = |k: usize, points: usize| (k + 1) % points;
        let pyramids: Mesh = (
            [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]].into_iter().chain(ring(n, 1.0, 0.0)).collect(),
            (0..n).flat_map(|k| [vec![0, 2 + k, 2 + next(k, n)], vec![1, 2 + next(k, n), 2 + k]]).collect(),
        );
        let m = 2 * n;
        let inner = (0..n).map(|k| vec![0, 1 + 2 * k, 2 + 2 * k, 1 + next(2 * k + 1, m)]);
        let outer = (0..m).map(|k| vec![1 + k, 1 + m + k, 1 + m + next(k, m), 1 + next(k, m)]);
        let quads: Mesh = (
            [[0.0, 0.0, 0.3]].into_iter().chain(ring(m, 1.0, 0.2)).chain(ring(m, 2.0, 0.1)).collect(),
            inner.chain(outer).collect(),
        );
        for (mesh, chart) in [(pyramids, "loop"), (fan(n, false), "loop"), (quads, "catmull_clark")] {
            let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
            for bits in [20, 27, 29, 31, 33] {
                let world = world(&map, (0, [0, 0]), bits);
                for [x, y] in [[0.0, 0.0], [0.3, 0.1], [-0.2, 0.5], [0.0, -1.0]] {
                    let camera = [x, y, 0.8];
                    let found = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, camera, None));
                    let off = off(&map, &world, &found.unwrap());
                    assert!(off < 1e-3, "{n} faces, {chart}, 2^{bits} cells, over {x} {y}: {off} off the surface");
                }
            }
        }
    }
}

/// The floor over an open edge of triangles is as whole 130 halvings down as at 60: as much of it in bars. (Past some
/// 105 the point a face's tiles are stepped from came out millions of cells off the edge half the time, and all its
/// tiles on one line.)
#[test]
fn the_floor_over_an_open_edge_of_triangles_is_whole() {
    let map = Arc::new(made(cells(&fan(6, false), "loop", "0 0 0 0 0", 2)));
    let look = Look { focal: 20.0, half_width: 0.05, outline: 0.2, radius: 2.0, min_bar_px: 6.0, fade: vec![1.5, 3.0] };
    // (u + v = 1 is the open side, and here a point on it whose u and v, each as a float and what it's past that as
    // another, come to more than 1)
    let face = (0..map.mesh.len()).find(|&f| map.mesh.across(f, 1).is_none()).unwrap();
    let u = IBig::from_str_radix("3cd613e30d8f16adf91b7584a2265b1f5", 16).unwrap();
    let mut flown = Flown::new(map.clone());
    let mut bars_at = |bits: usize| -> f64 {
        let n = IBig::ONE << bits;
        let u = &u >> (130 - bits);
        let v = &n - &u;
        let text = world_text(bits as i64, &map.mesh.key(face, &u, &v, &n));
        let [a, b] = [&u, &v].map(|x| quotient(x, &n));
        let normal = map.asked(|| map.chart().normals(&[face as i64], &[a], &[b])).unwrap()[0];
        let ask = Ask {
            text: &text,
            camera: normal.map(|x| 0.8 * x),
            view: 4.0,
            window: 1.25,
            cells: 4.0,
            look: Some(&look),
            now: 0.0,
            first: true,
            workers: false,
            budget: 60.0,
        };
        let written = flown.tick(&ask).unwrap().levels.unwrap().written;
        // (the three finest levels')
        let finest = bits as i64 - 3..bits as i64;
        written.iter().filter(|(d, ..)| finest.contains(d)).filter_map(|(.., laid)| laid.as_ref()).map(area).sum()
    };
    let (known, deep) = (bars_at(60), bars_at(130));
    assert!((deep / known - 1.0).abs() < 0.2, "bars of {deep} for {known} at 60");
}

/// How much a level's polygons cover
fn area(laid: &Laid) -> f64 {
    let point = |v: i32| [0, 1, 2].map(|k| laid.vertices[3 * v as usize + k] as f64);
    let triangle = |a: V3, b: V3, c: V3| {
        let (x, y) = (less(b, a), less(c, a));
        0.5 * length([x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]])
    };
    let mut sum = 0.0;
    for (n, &start) in laid.face_starts.iter().enumerate() {
        let end = laid.face_starts.get(n + 1).map_or(laid.corner_verts.len(), |&end| end as usize);
        let corners = &laid.corner_verts[start as usize..end];
        sum += (2..corners.len())
            .map(|k| triangle(point(corners[0]), point(corners[k - 1]), point(corners[k])))
            .sum::<f64>();
    }
    sum
}

/// By a side of long thin faces the point below may lie over the side, on the next face: a search that stopped just short
/// of the side never went over it, and told the height up to 20 times too far. Found by a random dive, 27 December 2026
/// (seed 330000353), then at 7 of 74,000 random places by sides, 30 to 69 halvings down. By corners too, where the drone
/// comes from another point below; and past 1,024 halvings, where a triangle's far side is past a float's range
#[test]
fn over_a_side_between_thin_faces_the_point_below_is_no_further() {
    let dice = &mut Dice::new(1);
    let thin =
        |(points, faces): Mesh, wide: f64| (points.into_iter().map(|[x, y, z]| [x, wide * y, z]).collect(), faces);
    let mut far = Vec::new();
    for (name, mesh, chart, bits) in [
        ("octahedron", thin(octahedron(), 0.05), "loop", 40),
        ("octahedron's corners", thin(octahedron(), 0.05), "loop", 40),
        ("icosahedron", thin(icosahedron(), 0.05), "loop", 40),
        ("icosahedron", thin(icosahedron(), 0.1), "loop", 1060),
        ("kites", thin(kites(5), 0.02), "catmull_clark", 40),
    ] {
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        let (chart, n) = (map.chart(), IBig::ONE << bits);
        let sides = (0..map.mesh.len()).flat_map(|face| (0..map.mesh.sides(face)).map(move |side| (face, side)));
        let mut over = 0;
        // (past 1,024 halvings two faces, where 8 of 800 places went wrong)
        let tries = |&(face, _): &(usize, usize)| match face {
            _ if bits < 1024 => 60,
            8 | 9 => 200,
            _ => 0,
        };
        for (face, side) in sides.flat_map(|side| vec![side; tries(&side)]) {
            // Some cells from a side, half the times by its first corner (a search there takes long past 1,024 halvings) or
            // always right by it, the drone HEIGHT over the surface's plane there and off to any way
            let corners = name.ends_with("corners");
            let share = if corners {
                10f64.powf(-6.5 - 2.5 * dice.roll())
            } else if bits < 1024 && dice.below(2) == 0 {
                10f64.powf(-2.0 - 3.0 * dice.roll())
            } else {
                0.1 + 0.8 * dice.roll()
            };
            let along = IBig::from((share * 40f64.exp2()) as i64) << (bits - 40);
            let into = IBig::from(dice.below(60));
            let [i, j] = match (map.mesh.sides(face), side) {
                (_, 0) => [along, into],
                (3, 1) => [&n - &along - &into, along],
                (4, 1) => [&n - &into, along],
                (4, 2) => [along, &n - &into],
                _ => [into, along],
            };
            let world = World::new(n.clone(), map.rho, face, i.clone(), j.clone());
            let place = |u: i64, v: i64| map.asked(|| world.offset_at(&chart, face, &(&i + u), &(&j + v), &n)).unwrap();
            let up = cross(place(64, 0), place(0, 64));
            let up = up.map(|x| x / length(up));
            let any: V3 = [0, 1, 2].map(|_| 2.0 * dice.roll() - 1.0);
            let off: f64 = (0..3).map(|k| any[k] * up[k]).sum();
            let aside = if corners { 5.0 } else { [5.0, 50.0][dice.below(2)] };
            let camera = [0, 1, 2].map(|k| HEIGHT * (up[k] + aside * (any[k] - off * up[k])));
            let from = (corners || dice.below(2) == 0).then(|| (face, i.clone(), j.clone()));
            let found = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, from)).unwrap();
            let told = length(less(found.foot, camera));
            over += usize::from(found.face != face);
            // (by a corner the surface bends off the plane a little)
            if told > 1.05 * HEIGHT {
                far.push(format!("{name}, {bits} halvings, face {face}, side {side}, {share:.1e} along it: {told:.2}"));
            }
        }
        assert!(over > 100, "{name}, {bits} halvings: only {over} points below were over a side");
    }
    assert!(far.is_empty(), "{HEIGHT} over the surface, told {} times to be further off: {far:#?}", far.len());
}

/// By a corner of very thin faces (333 to 1) a search whose step on along a side went too far, from just inside it: the
/// point below was told 111 off, its face's search ended in the wrong place (a review, 28 December 2026)
#[test]
fn by_a_corner_of_very_thin_faces_a_step_along_the_side_that_goes_too_far_is_none() {
    let (points, faces) = thirty();
    let mesh = (points.into_iter().map(|[x, y, z]| [0.003 * x, 0.003 * y, z]).collect(), faces);
    let map = made(cells(&mesh, "catmull_clark", "0 0 0 0 0", 2));
    let (n, i, j) = (IBig::ONE << 41, IBig::from(2199023255552i64), IBig::from(2199023246847i64));
    let world = World::new(n, map.rho, 6, i.clone(), j.clone());
    let camera = [-598.2715025479428, 370.600552153888, -3.4416249399599756];
    let start = Some((6, i, j));
    let found = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, camera, start.clone())).unwrap();
    let told = length(less(found.foot, camera));
    assert!((told - 0.722).abs() < 0.01, "{told} on face {}", found.face);
}

/// Out past an open edge the nearest is on the edge, 1,100 halvings down as 60: the surface is as good as flat there, so
/// the drone is as far from it at each. (Past 1,023 the face's other end is further than a float goes, and its sides
/// were left out of the search: the surface went on past the edge, where there's none, and 33 off came out as 28.)
#[test]
fn off_an_open_edge_the_height_is_the_same_past_a_floats_range() {
    let mut dice = Dice::new(3);
    for (name, mesh, chart) in [
        ("quads", sheet(4), "catmull_clark"),
        ("triangles", fan(6, false), "loop"),
        ("half of eight triangles", fan(8, true), "loop"),
    ] {
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        let sides = (0..map.mesh.len()).flat_map(|f| (0..map.mesh.sides(f)).map(move |s| (f, s)));
        for (face, side) in sides.filter(|&(f, s)| map.mesh.across(f, s).is_none()) {
            for _ in 0..12 {
                // Some cells in from the edge, eighths of its length along it, and the drone up to 30 off any way
                let (eighths, into) = (1 + dice.below(7), dice.below(4));
                let step = [0; 3].map(|_| 60.0 * dice.roll() - 30.0);
                let heights = [60usize, 1000, 1030, 1100, 2500].map(|bits| {
                    let n = IBig::ONE << bits;
                    let (along, into) = ((&n * IBig::from(eighths)) >> 3, IBig::from(into));
                    let [u, v] = match (map.mesh.sides(face), side) {
                        (_, 0) => [along, into],
                        (3, 1) => [&n - &along - &into, along],
                        (4, 1) => [&n - &into, along],
                        (4, 2) => [along, &n - &into],
                        _ => [into, along],
                    };
                    let world = World::new(n, map.rho, face, u, v);
                    let found = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, step, None)).unwrap();
                    length(less(found.foot, step))
                });
                let known = heights[0];
                assert!(
                    heights.iter().all(|h| (h / known - 1.0).abs() < 1e-3),
                    "{name}, face {face}, side {side}, {eighths} eighths along, {into} in, {step:?}: {heights:?}"
                );
            }
        }
    }
}

/// By the corners of a map of triangles with an open edge the height is the same 1,023 to 1,500 halvings down as 1,000:
/// six triangles meet at each, or three at the edge, so the surface about one is the same however near. (By some of the
/// edge's the surface goes 1e-90 times as far by a step the one way as the other: past 1,023 halvings the pieces of it
/// had no points, or past 1,074 the lesser way was nothing, and what was told was up to 30 times too far)
#[test]
fn by_an_open_edges_corners_the_height_is_the_same_past_a_floats_range() {
    let map = made(cells(&fan(6, false), "loop", "0 0 0 0 0", 2));
    let mut dice = Dice::new(5);
    // (face, corner, how many cells off it both ways, the drone from there; the first two were wrong)
    let mut places = vec![
        (39, 1, [0, 3], [25.752_663_876_216_97, 16.648_631_937_312, -13.992_554_481_494_745]),
        (44, 1, [17, 6], [19.509_776_210_818_472, 20.698_215_505_390_152, -19.293_763_174_234_67]),
    ];
    for _ in 0..40 {
        let (face, corner) = (dice.below(map.mesh.len()), dice.below(3));
        places.push((face, corner, [0; 2].map(|_| dice.below(20)), [0; 3].map(|_| 60.0 * dice.roll() - 30.0)));
    }
    for (face, corner, off, step) in places {
        let heights = [1000usize, 1023, 1024, 1100, 1500].map(|bits| {
            let n = IBig::ONE << bits;
            let [a, b] = off.map(IBig::from);
            let far = &n - &a - &b;
            let [u, v] = [[a.clone(), b.clone()], [far.clone(), b], [a, far]][corner].clone();
            let world = World::new(n, map.rho, face, u, v);
            let found = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, step, None)).unwrap();
            length(less(found.foot, step))
        });
        assert!(
            heights.iter().all(|h| (h / heights[0] - 1.0).abs() < 1e-3),
            "face {face}, corner {corner}, {off:?} cells off, {step:?}: {heights:?}"
        );
    }
}

/// Right by a corner a face's own point nearest the drone is found whenever it's within the reach it's looked for in,
/// however little: it's looked for in coarser worlds first, and by what they had of it, up to a tenth too far there, it
/// was out of reach. A level's cells and frames lacked that face till the drone was nearer (31 December 2026, found by
/// random dives: 1 of 21,000; here 16 of 1,165)
#[test]
fn a_faces_own_point_is_found_right_within_reach() {
    let open = |(points, mut faces): Mesh| -> Mesh {
        faces.pop();
        (points, faces)
    };
    let (mut dice, mut lost, mut looked) = (Dice::new(3), Vec::new(), 0);
    for (name, mesh, chart) in [
        ("five triangles, half round", fan(5, true), "loop"),
        ("five triangles", fan(5, false), "loop"),
        ("seven triangles", fan(7, false), "loop"),
        ("an open cube", open(cube()), "catmull_clark"),
        ("an open octahedron", open(octahedron()), "loop"),
    ] {
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        let chart = map.chart();
        for bits in [90, 133, 200].into_iter().flat_map(|bits| [bits; 40]) {
            // A place up to 32 cells from a corner of a face, and a drone up to 40 off
            let (face, n) = (dice.below(map.mesh.len()), IBig::ONE << bits);
            let far = 1 << dice.below(6);
            let corner = dice.below(map.mesh.sides(face));
            let [near, on] = [0; 2].map(|_| IBig::from(dice.below(far) as i64));
            // (in from the corner by both sides there)
            let (i, j) = match (map.mesh.sides(face), corner) {
                (_, 0) => (near, on),
                (3, 1) => (&n - near - &on, on),
                (3, _) => (near.clone(), &n - near - on),
                (_, 1) => (&n - near, on),
                (_, 2) => (&n - near, &n - on),
                _ => (near, &n - on),
            };
            let world = World::new(n.clone(), map.rho, face, i, j);
            let far = 40.0 * dice.roll() * dice.roll();
            let p = [0; 3].map(|_| far * (2.0 * dice.roll() - 1.0));
            let found = |faces: &[(usize, f64)]| {
                map.asked(|| on_faces(&map.mesh, &chart, &map.search, &world, p, faces))
                    .unwrap()
                    .into_iter()
                    .map(|(_, there)| there.first().map(|there| there.off))
                    .collect::<Vec<_>>()
            };
            let key = map.mesh.key(face, &world.u, &world.v, &n);
            let round = (0..map.mesh.len()).filter(|&f| map.mesh.param_in(&key, &n, f).is_some());
            let all: Vec<(usize, f64)> = round.map(|f| (f, f64::INFINITY)).collect();
            let offs = found(&all);
            let some: Vec<(usize, f64)> =
                all.iter().zip(&offs).map(|(&(f, _), off)| (f, 1.01 * off.unwrap())).collect();
            for ((&(f, reach), off), there) in some.iter().zip(offs).zip(found(&some)) {
                looked += 1;
                if !there.is_some_and(|there| there <= reach) {
                    lost.push(format!("{name}, 2^{bits} cells, face {f}, {off:?} off: {there:?}"));
                }
            }
        }
    }
    assert!(looked > 1000 && lost.is_empty(), "{} of {looked}, {:?}", lost.len(), &lost[..lost.len().min(5)]);
}

/// ... and straight over a corner of many faces, past 620 halvings: in the coarser worlds the search begins in, a drone
/// was counted as no way off it, its point there was a good part of a cell off the corner, many times the reach where a
/// cell by such a corner is far longer than elsewhere, and all the faces round it were lost: the levels were bare. Past
/// 1,150 a float holds nothing of the way there either (31 December 2026, found by the review of the mend above)
#[test]
fn the_faces_round_a_corner_of_many_are_found_past_620_halvings() {
    for (name, mesh, chart, bits) in [
        ("nine quads", kites(9), "catmull_clark", 650),
        ("seven triangles", fan(7, false), "loop", 900),
        ("five quads", kites(5), "catmull_clark", 1200),
    ] {
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        let n = IBig::ONE << bits;
        let world = World::new(n.clone(), map.rho, 0, IBig::ZERO, IBig::ZERO);
        let key = map.mesh.key(0, &world.u, &world.v, &n);
        let round = (0..map.mesh.len()).filter(|&f| map.mesh.param_in(&key, &n, f).is_some());
        let round: Vec<(usize, f64)> = round.map(|f| (f, 3.0)).collect();
        // (1.5 from the corner, in the shape's own units: no face is further)
        let (chart, p) = (map.chart(), [0.4, -0.9, 1.1]);
        let found = map.asked(|| on_faces(&map.mesh, &chart, &map.search, &world, p, &round)).unwrap();
        let found = found.iter().filter(|(_, there)| there.first().is_some_and(|there| there.off <= 1.5)).count();
        assert_eq!(found, round.len(), "{name} round a corner, 2^{bits} cells: the faces found");
    }
}
