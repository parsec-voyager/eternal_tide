//! The point below is the nearest there is, on whichever fold of the surface or part of it that's on. The walk from face
//! to face that finds it stays on the fold it begins on: high over a bent map it was up to 4.5 times too far, and between
//! two walls a drone that came near the other one was still as big as it was far from the first (25 December 2026).

mod common;

use common::{
    Dice, Gap, Joined, Mesh, V3, cells, cube, fan, house, icosahedron, length, less, made, prism, regular, sheet,
};
use dashu::integer::IBig;
use eternal_tide_engine::below::{Below, Others, World, below, below_from};
use eternal_tide_engine::numbers::quotient;
use eternal_tide_surface::Surface;
use eternal_tide_surface::flown::Flown;
use std::sync::Arc;

type Start = Option<(usize, IBig, IBig)>;

fn found(map: &Surface, world: &World, p: V3, start: Start) -> Below {
    let chart = map.chart();
    map.asked(|| below(&map.mesh, &chart, &map.search, world, p, start.clone())).unwrap()
}

/// High over a map: no point of the surface, of a grid of them on every face, is nearer than the one below
#[test]
fn nothing_is_nearer_high_over_a_bent_map() {
    const GRID: usize = 20;
    let bent = |(points, faces): Mesh, by: &dyn Fn(V3) -> V3| (points.into_iter().map(by).collect::<Vec<_>>(), faces);
    let maps = [
        ("a squashed ball", bent(icosahedron(), &|p| [p[0], p[1], 0.15 * p[2]]), "loop"),
        ("a plank", bent(cube(), &|p| [2.0 * p[0], 0.2 * p[1], p[2]]), "catmull_clark"),
        ("a wavy sheet", bent(sheet(4), &|p| [p[0], p[1], (4.0 * p[0]).sin() * (3.0 * p[1]).cos()]), "catmull_clark"),
        (
            "the same, flat faces",
            bent(sheet(4), &|p| [p[0], p[1], (4.0 * p[0]).sin() * (3.0 * p[1]).cos()]),
            "bilinear",
        ),
    ];
    let mut dice = Dice::new(5);
    let mut wrong = Vec::new();
    for (name, mesh, chart) in maps {
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        let sides = |f: usize| map.mesh.sides(f);
        let grid = |f: usize| {
            let of = sides(f);
            let across = move |i: usize| if of == 3 { GRID - i } else { GRID };
            (0..=GRID)
                .flat_map(move |i| (0..=across(i)).map(move |j| (f as i64, [i, j].map(|x| x as f64 / GRID as f64))))
        };
        let spots: Vec<(i64, [f64; 2])> = (0..map.mesh.len()).flat_map(grid).collect();
        let faces: Vec<i64> = spots.iter().map(|s| s.0).collect();
        let [u, v] = [0, 1].map(|a| spots.iter().map(|s| s.1[a]).collect::<Vec<f64>>());
        let surface = map.points(&faces, &u, &v).unwrap();
        for _ in 0..400 {
            let n = 1usize << dice.below(6);
            let f = dice.below(map.mesh.len());
            let i = dice.below(n + 1);
            let j = dice.below(if sides(f) == 3 { n - i } else { n } + 1);
            let world = World::new(IBig::from(n), map.rho, f, IBig::from(i), IBig::from(j));
            let [u, v] = [i, j].map(|x| x as f64 / n as f64);
            let anchor = map.points(&[f as i64], &[u], &[v]).unwrap()[0];
            // (some way off a random point of the surface: up to as high as the map is wide)
            let from = surface[dice.below(surface.len())];
            let up = 1.5 * dice.roll() * dice.roll();
            let at = [0, 1, 2].map(|k| from[k] + up * (2.0 * dice.roll() - 1.0));
            let p = less(at, anchor).map(|x| x * n as f64 * map.rho);
            let height = found(&map, &world, p, None).height.abs() / n as f64;
            let nearest = surface.iter().map(|&x| length(less(x, at))).fold(f64::INFINITY, f64::min);
            if height > nearest * (1.0 + 1e-6) + 1e-9 {
                wrong.push(format!("{name}, {n} cells across: {height} for {nearest} at the most"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of 1600:\n{}", wrong.len(), wrong.join("\n"));
}

/// A torus round the z axis, 1 from its middle to its tube's and the tube `thin` thick, of so many triangles
fn torus(round: usize, about: usize, thin: f64) -> Mesh {
    let at = |i: usize, j: usize| {
        let [a, b] = [(i, round), (j, about)].map(|(x, of)| std::f64::consts::TAU * x as f64 / of as f64);
        let out = 1.0 + thin * b.cos();
        [out * a.cos(), out * a.sin(), thin * b.sin()]
    };
    let corner = |i: usize, j: usize| (i % round) * about + j % about;
    let points = (0..round).flat_map(|i| (0..about).map(move |j| at(i, j))).collect();
    let halves = |i: usize, j: usize| {
        let [a, b, c, d] = [corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1)];
        [vec![a, b, c], vec![a, c, d]]
    };
    (points, (0..round).flat_map(|i| (0..about).flat_map(move |j| halves(i, j))).collect())
}

/// A climb out over the top of a torus of 1,980 faces, a turn far out and a dive back in, as the user flew the smooth Darb
/// torus in the headset (1 January 2027: 54 frames a second there, a frame of 53 ms, 46 of them in steps of this search).
/// For each of the 4 to 10 times a frame asks for the point below it looked at every face within 1.7 times the height,
/// 1,800 of them; only those that come as near as that point may have a nearer one, and none of those is left out
#[test]
fn few_faces_are_looked_at_from_high_over_a_torus() {
    const GRID: usize = 6;
    for (name, chart) in [("smooth", "loop"), ("flat", "bilinear")] {
        let map = made(cells(&torus(45, 22, 0.4), chart, "0 0 0 0 0", 2));
        let (chart, faces) = (map.chart(), map.mesh.len());
        assert_eq!(faces, 1980);
        let (_, world) = World::from_text(&map.text, map.rho, map.k, &map.mesh).unwrap();
        let anchor = map.points(&[0], &[0.0], &[0.0]).unwrap()[0];
        let spots: Vec<(i64, [f64; 2])> = (0..faces as i64)
            .flat_map(|f| {
                let of = move |i: usize, j: usize| (f, [i, j].map(|x| x as f64 / GRID as f64));
                (0..=GRID).flat_map(move |i| (0..=GRID - i).map(move |j| of(i, j)))
            })
            .collect();
        let on: Vec<i64> = spots.iter().map(|spot| spot.0).collect();
        let [u, v] = [0, 1].map(|a| spots.iter().map(|spot| spot.1[a]).collect::<Vec<f64>>());
        let surface = map.points(&on, &u, &v).unwrap();
        let (mut most, mut start) = (0, None);
        for step in 0..=60 {
            // (up from the tube's top, over to the far side and down to it again)
            let along = step as f64 / 60.0;
            let up = 0.02 + 2.5 * (std::f64::consts::PI * along).sin();
            let a = 2.5 * along;
            let at = [1.2 * a.cos(), 1.2 * a.sin(), 0.35 + up];
            let p = less(at, anchor).map(|x| x * map.rho);
            let under = found(&map, &world, p, start.take());
            let height = under.height.abs() * map.rho;
            let looked = |reach: f64| {
                // (each face to look at is asked for first, as one come to; a copy knows nothing of the looks before,
                // which spare it some)
                let (looked, search) = (std::cell::RefCell::new(vec![false; faces]), map.search.clone());
                let mut others = map.asked(|| Others::new(&map.mesh, &chart, &search, &world, p, reach)).unwrap();
                let _ = others.next(&|f| {
                    looked.borrow_mut()[f] = true;
                    true
                });
                looked.into_inner()
            };
            // (as far as the point below looks for a nearer one)
            most = most.max(looked(0.95 * height).iter().filter(|&&x| x).count());
            // (and a little further than that point, where there are some)
            let reach = 1.1 * height + 0.05 * map.rho;
            let further = looked(reach);
            let within = spots.iter().zip(&surface).filter(|(_, x)| length(less(**x, at)) * map.rho <= reach);
            let within: Vec<usize> = within.map(|((f, _), _)| *f as usize).collect();
            assert!(!within.is_empty());
            let missed = within.iter().find(|&&f| !further[f]);
            assert!(missed.is_none(), "{name}, step {step}: face {missed:?} comes within {reach} and isn't looked at");
            start = Some((under.face, under.base.0, under.base.1));
        }
        assert!(most < faces / 8, "{name}: {most} of {faces} faces looked at for one point below");
    }
}

/// High over long faces that bend gently, about where they bend round, a face may come near the drone twice: in its
/// inside and by a side, or by two of its sides. The search stepped from the nearest of a grid's points alone and ended
/// in the wrong one: up to 12% too far (31 December 2026, found by random dives: 1 of 21,000; here 17 of 32,000)
#[test]
fn nothing_is_nearer_where_a_long_face_bends_round() {
    const GRID: usize = 24;
    let (mut dice, mut wrong) = (Dice::new(11), Vec::new());
    for (sides, half) in [(3, true), (4, true), (5, true), (6, true), (3, false), (4, false), (5, false), (6, false)] {
        let (points, faces) = fan(sides, half);
        // (drawn long, and its points shaken)
        let shaken = |[x, y, z]: V3| [2.0 * x, 0.25 * y, z].map(|x| x + 0.25 * (dice.roll() - 0.5));
        let mesh = (points.into_iter().map(shaken).collect(), faces);
        let map = made(cells(&mesh, "loop", "0 0 0 0 0", 2));
        let grid = |f: i64| {
            (0..=GRID).flat_map(move |i| (0..=GRID - i).map(move |j| (f, [i, j].map(|x| x as f64 / GRID as f64))))
        };
        let spots: Vec<(i64, [f64; 2])> = (0..map.mesh.len() as i64).flat_map(grid).collect();
        let faces: Vec<i64> = spots.iter().map(|s| s.0).collect();
        let [u, v] = [0, 1].map(|a| spots.iter().map(|s| s.1[a]).collect::<Vec<f64>>());
        let surface = map.points(&faces, &u, &v).unwrap();
        for _ in 0..4000 {
            let n = 1usize << dice.below(4);
            let f = dice.below(map.mesh.len());
            let i = dice.below(n + 1);
            let j = dice.below(n - i + 1);
            let world = World::new(IBig::from(n), map.rho, f, IBig::from(i), IBig::from(j));
            let [u, v] = [i, j].map(|x| x as f64 / n as f64);
            let anchor = map.points(&[f as i64], &[u], &[v]).unwrap()[0];
            let x = 10.0 * (dice.roll() - 0.5);
            let at = [x, 0.4 * (dice.roll() - 0.5), 0.025 * x * x + 0.02 + 0.8 * dice.roll()];
            let height = found(&map, &world, less(at, anchor).map(|x| x * n as f64 * map.rho), None).height.abs();
            let height = height / (n as f64 * map.rho);
            let nearest = surface.iter().map(|&x| length(less(x, at))).fold(f64::INFINITY, f64::min);
            if height > 1.003 * nearest {
                wrong.push(format!("{sides} sides, half {half}, {n} cells across, at {at:?}: {height}, not {nearest}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of 32,000:\n{}", wrong.len(), wrong.join("\n"));
}

/// Straight at a wall of a thin, bent body, the last foot told each time as in flight: once nothing is between the two the
/// height is never more than the way that's left (but for the 5% a drone may stay over another dip). A bent face comes
/// near a point more than once; the search took the wrong one, and as long as the drone flew at the wall it was as high
/// as over that one (115 of these 1,600 flights, the worst 380 times too high, till 27 December 2026: a random place's,
/// from the first night GitHub looked at some)
#[test]
fn a_drone_flown_at_a_wall_is_no_higher_than_its_way_there() {
    let mut dice = Dice::new(21);
    let shaken = |(points, faces): Mesh, by: V3, room: f64, dice: &mut Dice| -> Mesh {
        (points.into_iter().map(|p| [0, 1, 2].map(|k| by[k] * p[k] + room * (dice.roll() - 0.5))).collect(), faces)
    };
    let mut wrong = Vec::new();
    let mut looked = 0;
    for (name, mesh, chart) in [
        ("a plank", shaken(cube(), [4.0, 0.25, 4.0], 0.25, &mut dice), "catmull_clark"),
        ("another", shaken(cube(), [2.0, 0.15, 3.0], 0.2, &mut dice), "catmull_clark"),
        ("a flat ball", shaken(icosahedron(), [1.0, 1.0, 0.1], 0.1, &mut dice), "loop"),
        ("a house on its side", shaken(house(), [2.0, 0.2, 1.0], 0.2, &mut dice), "stam_loop"),
    ] {
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        let across = 1i64 << 14;
        for flight in 0..400 {
            let f = dice.below(map.mesh.len());
            let (mut i, mut j) = (dice.below(across as usize) as i64, dice.below(across as usize) as i64);
            if map.mesh.sides(f) == 3 && i + j > across {
                (i, j) = (across - i, across - j);
            }
            let world = World::new(IBig::from(across), map.rho, f, IBig::from(i), IBig::from(j));
            let [u, v] = [i, j].map(|x| x as f64 / across as f64);
            let up = map.asked(|| map.chart().normals(&[f as i64], &[u], &[v])).unwrap()[0];
            let side = if flight % 2 == 0 { 1.0 } else { -1.0 };
            // How high it is each step of the way, as a share of what's left, and over which side of the surface
            let mut last: Start = None;
            let mut told = Vec::new();
            for step in 0..60 {
                let way = 4.0 * 0.86f64.powi(step) * across as f64;
                let below = found(&map, &world, up.map(|x| side * way * map.rho * x), last);
                told.push(below.height / way);
                last = Some((below.face, below.base.0, below.base.1));
            }
            // (through every wall before this one its side changes, or it's much nearer that one)
            let through = |step: usize| step == 0 || told[step] * told[step - 1] < 0.0 || told[step].abs() < 0.15;
            let begun = (0..told.len()).rev().find(|&step| through(step)).unwrap();
            looked += 1;
            let most = told[begun + 1..].iter().fold(0.0f64, |most, x| most.max(x.abs()));
            if most > 1.06 {
                wrong.push(format!("{name}, face {f} at [{u}, {v}], side {side}: {most:.2} times too high"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {looked}:\n{}", wrong.len(), wrong.join("\n"));
}

/// By one wall of a plank bent out of a few faces, its other walls within reach are told too, those of the same face with
/// them (the 3D frames stand on every such wall): where a fine grid of the face's points comes nearer than all round.
/// By the fold's own turn some still aren't, the two walls a hair apart: 30 of these 16,703 (71 till 27 December 2026,
/// and 54 by the points' cells alone)
#[test]
fn every_wall_of_a_thin_bent_face_is_told() {
    const FINE: usize = 160;
    let mut dice = Dice::new(101);
    let (points, faces) = cube();
    let by = [4.0, 0.15, 4.0];
    let points = points.into_iter().map(|p| [0, 1, 2].map(|k| by[k] * p[k] + 0.2 * (dice.roll() - 0.5))).collect();
    let map = made(cells(&(points, faces), "catmull_clark", "0 0 0 0 0", 2));
    let chart = map.chart();
    let spots = || (0..=FINE).flat_map(|i| (0..=FINE).map(move |j| (i, j)));
    let (u, v): (Vec<f64>, Vec<f64>) = spots().map(|(i, j)| (i as f64 / FINE as f64, j as f64 / FINE as f64)).unzip();
    let (mut looked, mut missed) = (0, Vec::new());
    for f in 0..map.mesh.len() {
        let surface = map.points(&vec![f as i64; u.len()], &u, &v).unwrap();
        let world = World::new(IBig::ONE, map.rho, f, IBig::ZERO, IBig::ZERO);
        for _ in 0..2000 {
            let from = surface[dice.below(surface.len())];
            let p = [0, 1, 2].map(|k| from[k] + 0.03 * (2.0 * dice.roll() - 1.0));
            let off: Vec<f64> = surface.iter().map(|&x| length(less(x, p))).collect();
            let reach = 0.2;
            let at = less(p, surface[0]).map(|x| x * map.rho);
            let dips = || Others::new(&map.mesh, &chart, &map.search, &world, at, reach * map.rho)?.dips(f, None);
            let told = map.asked(dips).unwrap();
            let told = told.iter().map(|uv| map.points(&[f as i64], &[uv[0]], &[uv[1]]).unwrap()[0]);
            let told: Vec<V3> = told.collect();
            let place = |(i, j): (usize, usize)| i * (FINE + 1) + j;
            let inside = |&(i, j): &(usize, usize)| i > 0 && j > 0 && i < FINE && j < FINE;
            let nearest = |&(i, j): &(usize, usize)| {
                let mut round = (i - 1..=i + 1).flat_map(|x| (j - 1..=j + 1).map(move |y| (x, y)));
                off[place((i, j))] <= 0.9 * reach && round.all(|to| to == (i, j) || off[place((i, j))] < off[place(to)])
            };
            let walls: Vec<(usize, usize)> = spots().filter(inside).filter(nearest).collect();
            for &(i, j) in &walls {
                // (two walls nearer each other along the face than that are its fold's own turn)
                let apart = |&(x, y): &(usize, usize)| x.abs_diff(i).max(y.abs_diff(j)) >= FINE / 5;
                if !walls.iter().all(|to| *to == (i, j) || apart(to)) {
                    continue;
                }
                looked += 1;
                // (on the same side of the point, and no further than two of the grid's points along it)
                let wall = surface[place((i, j))];
                let there = |x: V3| (0..3).map(|k| (x[k] - p[k]) * (wall[k] - p[k])).sum::<f64>() > 0.0;
                if !told.iter().any(|&x| there(x) && length(less(x, wall)) <= 0.1) {
                    missed.push(format!("face {f}, {p:?}: none at [{i}, {j}] of {FINE}"));
                }
            }
        }
    }
    assert!(looked > 10_000, "{looked}");
    assert!(missed.len() <= 40, "{} of {looked}:\n{}", missed.len(), missed.join("\n"));
}

/// About as high over a smooth map by an uneven corner as it curves there, inside it or out, the search comes all the way
/// to the nearest point: from where it ends no step along the surface, down to a thousandth of a cell, comes nearer by
/// more than 2 in 100,000. (Whole steps are too long there, or too short: 20 of these 1,501 ended further off, the
/// first, a random dive's, 0.35% too far, till 26 December 2026)
#[test]
fn the_search_ends_at_the_nearest_point_however_the_surface_curves() {
    let stretched = |(points, faces): Mesh, by: V3| -> Mesh {
        (points.into_iter().map(|p| [0, 1, 2].map(|k| by[k] * p[k])).collect(), faces)
    };
    let mut dice = Dice::new(17);
    let mut wrong = Vec::new();
    for (name, mesh, chart) in [
        ("a prism", stretched(prism(&regular(3), false), [1.0, 4.0, 4.0]), "stam_loop"),
        ("a house", house(), "stam_loop"),
        ("a long box", stretched(cube(), [1.0, 1.0, 3.0]), "catmull_clark"),
    ] {
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        let first = (0, [64, 64], [0.022384745774404247, 1.996562924177977, -2.729425469750676]);
        let mut places = if name == "a prism" { vec![first] } else { vec![] };
        for _ in 0..500 {
            let f = dice.below(map.mesh.len());
            let i = dice.below(65);
            let j = dice.below(if map.mesh.sides(f) == 4 { 65 } else { 65 - i });
            places.push((f, [i, j], [0; 3].map(|_| 64.0 * map.rho * (2.0 * dice.roll() - 1.0))));
        }
        for (f, from, p) in places {
            let n = IBig::from(64);
            let [i, j] = from.map(IBig::from);
            let world = World::new(n.clone(), map.rho, f, i, j);
            let below = found(&map, &world, p, None);
            // (points of the surface 2^20 to a cell)
            let fine = &n << 20;
            let whole = |x: f64| IBig::from((x * f64::from(1 << 20)) as i64);
            let on = |[i, j]: &[IBig; 2]| {
                let far = if map.mesh.sides(below.face) == 4 { i.max(j).clone() } else { i + j };
                i.min(j) >= &IBig::ZERO && far <= fine
            };
            let off = |[i, j]: &[IBig; 2]| {
                let place = map.asked(|| world.offset_at(&map.chart(), below.face, i, j, &fine)).unwrap();
                length(less(p, place.map(|x| world.rho * x)))
            };
            let mut at = [(&below.base.0, below.d[0]), (&below.base.1, below.d[1])].map(|(b, d)| (b << 20) + whole(d));
            let ended = off(&at);
            let (mut nearest, mut step) = (ended, 1.0);
            while step > 1e-3 {
                let ways = [[1.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, -1.0]].into_iter();
                let ways = ways.flat_map(|way| [way, way.map(|x: f64| -x)]);
                let next = ways.map(|way| [0, 1].map(|k| &at[k] + whole(step * way[k]))).filter(|to| on(to));
                let next = next.map(|to| (off(&to), to)).min_by(|a, b| a.0.total_cmp(&b.0));
                match next.filter(|next| next.0 < nearest) {
                    Some(next) => (nearest, at) = next,
                    None => step *= 0.5,
                }
            }
            if ended > nearest * (1.0 + 2e-5) {
                wrong.push(format!("{name}, face {f} {from:?}, {p:?}: {ended} for {nearest}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of 1,501: {:#?}", wrong.len(), &wrong[..wrong.len().min(8)]);
}

/// By the corner of a smooth sheet, which its open edge runs straight on through: no point of the edge or the face round
/// it is nearer than the one below. It was the corner itself, up to a tenth too far (26 December 2026)
#[test]
fn nothing_is_nearer_by_a_smooth_sheets_corner() {
    let mut dice = Dice::new(11);
    let mut wrong = Vec::new();
    let (points, quads) = sheet(2);
    let halves = quads.iter().flat_map(|q| [vec![q[0], q[1], q[2]], vec![q[0], q[2], q[3]]]).collect();
    for (name, mesh, chart) in
        [("quads", (points.clone(), quads.clone()), "catmull_clark"), ("triangles", (points, halves), "loop")]
    {
        let lift = |p: V3| [p[0], p[1], 0.3 * (2.0 * p[0]).sin() * (1.7 * p[1]).cos()];
        let map = made(cells(&(mesh.0.into_iter().map(lift).collect(), mesh.1), chart, "0 0 0 0 0", 2));
        // (the corners only one face has)
        let corners = |f: usize| map.mesh.face_corners(f);
        let faces = |vertex: usize| (0..map.mesh.len()).filter(|&f| corners(f).contains(&vertex)).count();
        let every: Vec<(usize, usize)> =
            (0..map.mesh.len()).flat_map(|f| corners(f).iter().map(move |&vertex| (f, vertex))).collect();
        let alone: Vec<(usize, usize)> = every.into_iter().filter(|&(_, vertex)| faces(vertex) == 1).collect();
        assert!(alone.len() >= 2, "{name}");
        for _ in 0..1000 {
            let (f, vertex) = alone[dice.below(alone.len())];
            let at = corners(f).iter().position(|&corner| corner == vertex).unwrap();
            let n = 1i64 << (6 + dice.below(8));
            let sides = map.mesh.sides(f);
            let corner: [f64; 2] = if sides == 4 {
                [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]][at]
            } else {
                [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]][at]
            };
            let [i, j] = corner.map(|x| IBig::from(x as i64 * n));
            let world = World::new(IBig::from(n), map.rho, f, i, j);
            // The face's points out to a dozen cells from the corner, closer together by it
            let into = |[a, b]: [f64; 2]| match (sides, at) {
                (3, 1) => [1.0 - a - b, b],
                (3, 2) => [b, 1.0 - a - b],
                _ => [(corner[0] - a).abs(), (corner[1] - b).abs()],
            };
            let steps = |k: usize| (k as f64 / 120.0).powi(2) * 12.0 / n as f64;
            let spots: Vec<[f64; 2]> =
                (0..=120).flat_map(|a| (0..=120).map(move |b| into([steps(a), steps(b)]))).collect();
            let [u, v] = [0, 1].map(|k| spots.iter().map(|spot| spot[k]).collect::<Vec<f64>>());
            let surface = map.points(&vec![f as i64; spots.len()], &u, &v).unwrap();
            // (off a point of an edge or of the face within a few cells, up to two of them away from the face's own)
            let from = surface[dice.below(40) * 121 + dice.below(40)];
            let at = [0, 1, 2].map(|k| from[k] + 2.0 * (2.0 * dice.roll() - 1.0) / n as f64);
            let p = less(at, surface[0]).map(|x| x * n as f64 * map.rho);
            let height = found(&map, &world, p, None).height.abs() / n as f64;
            let nearest = surface.iter().map(|&x| length(less(x, at))).fold(f64::INFINITY, f64::min);
            if height > nearest * (1.0 + 1e-3) {
                wrong.push(format!("{name}, {n} cells across, corner {vertex}: {height} for {nearest} at the most"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of 2000:\n{}", wrong.len(), wrong.join("\n"));
}

/// ... and deep down, where a cell by it is one unit along the edges and next to none into the face: the point below is
/// as near as one of the face out there that the drone's over. 61 halvings down it was the corner, 5 times too far
#[test]
fn nothing_is_nearer_by_a_smooth_sheets_corner_deep_down() {
    let mut dice = Dice::new(12);
    let mut wrong = Vec::new();
    let map = made(cells(&sheet(2), "catmull_clark", "0 0 0 0 0", 2));
    let chart = map.chart();
    for f in 0..4 {
        let vertex = (0..4)
            .find(|&k| (0..4).all(|g| g == f || !map.mesh.face_corners(g).contains(&map.mesh.face_corners(f)[k])));
        let corner = [[0, 0], [1, 0], [1, 1], [0, 1]][vertex.unwrap()];
        for halvings in [30, 45, 60, 61, 62, 75, 90, 100] {
            let n = IBig::ONE << halvings;
            let [i, j] = corner.map(|x| IBig::from(x) * &n);
            let world = World::new(n.clone(), map.rho, f, i, j);
            // The face's points on its diagonal, a power of two of cells from the corner: the last within a unit
            let spot = |[a, b]: &[IBig; 2]| {
                let [i, j] = [(corner[0], a), (corner[1], b)].map(|(x, a)| if x == 0 { a.clone() } else { &n - a });
                map.asked(|| world.offset(&chart, f, &i, &j)).unwrap()
            };
            let near = (0..halvings).take_while(|&k| length(spot(&[IBig::ONE << k, IBig::ONE << k])) < 1.0).last();
            let out = IBig::ONE << near.unwrap();
            for _ in 0..20 {
                // (a drone some way over a point round there, up to a few cells along the edge)
                let share = IBig::from(64 + dice.below(128));
                let along = IBig::from(dice.below(7));
                let way = &out * share / IBig::from(128);
                let over = spot(&[&way + along, way]);
                let up = [0, 1, 2].map(|_| 2.0 * dice.roll() - 1.0);
                let at = [0, 1, 2].map(|k| over[k] + 0.3 * up[k]);
                let height = found(&map, &world, at.map(|x| x * map.rho), None).height.abs();
                let most = 0.3 * length(up);
                if height > most * (1.0 + 1e-6) {
                    wrong.push(format!("face {f}, {halvings} halvings: {height} for {most} at the most"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of 640:\n{}", wrong.len(), wrong.join("\n"));
}

/// ... and by the corners of one face alone whose edges aren't as long as each other, from a world up to 200 cells along
/// an edge from the corner: a drone some way over a point of the face about there is no higher than that. The points
/// about as near it are one line into the face then, not down its middle, no wider than a cell and billions of them long
/// 67 halvings down. (84 of these 600 came out too far, up to 800 times, till 26 December 2026. From some 85 halvings
/// on floats don't tell the line's cells apart: TODO.md)
#[test]
fn nothing_is_nearer_by_an_uneven_corner_of_one_face_deep_down() {
    let mut dice = Dice::new(13);
    let mut wrong = Vec::new();
    let mut looked = 0;
    let uneven = |(points, faces): Mesh, dice: &mut Dice| -> Mesh {
        let by = [1.0, 0.4, 1.0];
        (points.into_iter().map(|p| [0, 1, 2].map(|k| by[k] * (p[k] + 0.3 * (dice.roll() - 0.5)))).collect(), faces)
    };
    for (name, mesh, chart) in [
        ("quads", uneven(sheet(2), &mut dice), "catmull_clark"),
        ("triangles", uneven(fan(3, true), &mut dice), "loop"),
    ] {
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        let chart = map.chart();
        let corners = (0..map.mesh.len()).flat_map(|f| (0..map.mesh.sides(f)).map(move |k| (f, k)));
        for (f, k) in corners.filter(|&(f, k)| map.mesh.corner_faces(f, k) == 1) {
            let corner = map.mesh.corner_ends(f, k);
            // (the two edges' ways from the corner, in the face's parameters)
            let edges: [[i64; 2]; 2] = match (map.mesh.sides(f), k) {
                (3, 1) => [[-1, 0], [-1, 1]],
                (3, 2) => [[0, -1], [1, -1]],
                _ => [[1 - 2 * corner[0] as i64, 0], [0, 1 - 2 * corner[1] as i64]],
            };
            for halvings in [45, 61, 67, 75, 80] {
                let n = IBig::ONE << halvings;
                let at = |[a, b]: [&IBig; 2]| {
                    [0, 1]
                        .map(|w| IBig::from(corner[w]) * &n + a * IBig::from(edges[0][w]) + b * IBig::from(edges[1][w]))
                };
                for _ in 0..20 {
                    let (zero, off) = (IBig::ZERO, IBig::from(dice.below(3) * dice.below(100)));
                    let [i, j] = at(if dice.below(2) == 0 { [&off, &zero] } else { [&zero, &off] });
                    let world = World::new(n.clone(), map.rho, f, i, j);
                    let spot = |[a, b]: [&IBig; 2]| {
                        let [i, j] = at([a, b]);
                        map.asked(|| world.offset(&chart, f, &i, &j)).unwrap()
                    };
                    let (one, vertex) = (IBig::ONE, spot([&zero, &zero]));
                    let share = length(less(spot([&one, &zero]), vertex)) / length(less(spot([&zero, &one]), vertex));
                    // (into the face so far that it's some units off the edges' own line)
                    let into = (0.5 * halvings as f64 - 6.0 * dice.roll()).exp2();
                    let [a, b] = [into, share * into].map(|x| IBig::from(x as i64) + IBig::from(dice.below(200)));
                    let over = spot([&a, &b]);
                    let up = [0; 3].map(|_| 0.6 * dice.roll() - 0.3);
                    let height = found(&map, &world, [0, 1, 2].map(|k| map.rho * (over[k] + up[k])), None).height.abs();
                    looked += 1;
                    if height > length(up) * (1.0 + 1e-6) {
                        let most = length(up);
                        wrong.push(format!("{name}, face {f}, {halvings} halvings: {height} for {most} at the most"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {looked}:\n{}", wrong.len(), wrong.join("\n"));
}

/// ... and along an open edge, away from its corners, also where a face is long and thin: a drone over it or off it by a
/// few cells is no higher than over the nearest point of the edge, or of the face. (90 of these 9,200 came out too far, up
/// to 6 times, till 26 December 2026)
#[test]
fn nothing_is_nearer_along_a_smooth_sheets_open_edge_deep_down() {
    let mut dice = Dice::new(14);
    let mut wrong = Vec::new();
    let mut looked = 0;
    let uneven = |(points, faces): Mesh, dice: &mut Dice| -> Mesh {
        let by = [4.0, 0.25, 0.5];
        (points.into_iter().map(|p| [0, 1, 2].map(|k| by[k] * (p[k] + 0.6 * (dice.roll() - 0.5)))).collect(), faces)
    };
    for (name, mesh, chart) in [
        ("quads", uneven(sheet(2), &mut dice), "catmull_clark"),
        ("triangles", uneven(fan(3, true), &mut dice), "loop"),
    ] {
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        let chart = map.chart();
        for f in 0..map.mesh.len() {
            let sides = map.mesh.sides(f);
            for side in 0..sides {
                // (from a corner of the face along the side, and into the face)
                let (from, along, into): ([i64; 2], [i64; 2], [i64; 2]) = match (sides, side) {
                    (4, 1) => ([1, 0], [0, 1], [-1, 0]),
                    (4, 2) => ([0, 1], [1, 0], [0, -1]),
                    (3, 1) => ([1, 0], [-1, 1], [-1, 0]),
                    (_, 0) => ([0, 0], [1, 0], [0, 1]),
                    _ => ([0, 0], [0, 1], [1, 0]),
                };
                let on = |n: &IBig, [a, b]: [&IBig; 2]| {
                    [0, 1].map(|w| IBig::from(from[w]) * n + a * IBig::from(along[w]) + b * IBig::from(into[w]))
                };
                let half = IBig::from(2);
                let middle = on(&half, [&IBig::ONE, &IBig::ZERO]);
                if map.mesh.params(&map.mesh.key(f, &middle[0], &middle[1], &half), &half).len() > 1 {
                    continue;
                }
                for halvings in [36, 45, 60, 100] {
                    let n = IBig::ONE << halvings;
                    for _ in 0..100 {
                        let start: IBig = (&n * IBig::from(100 + dice.below(800))) / IBig::from(1000);
                        let [i, j] = on(&n, [&start, &IBig::from(dice.below(9))]);
                        let world = World::new(n.clone(), map.rho, f, i, j);
                        let spot = |a: i64, b: i64| {
                            let [i, j] = on(&n, [&(&start + IBig::from(a)), &IBig::from(b)]);
                            map.asked(|| world.offset(&chart, f, &i, &j)).unwrap().map(|x| map.rho * x)
                        };
                        // (as good as flat there: off the edge's line by its own way, and off the face)
                        let edge = spot(0, 0);
                        let ways = [less(spot(8, 0), spot(-8, 0)).map(|x| x / 16.0), less(spot(0, 1), edge)];
                        let p = [0, 1, 2].map(|k| edge[k] + 6.0 * (dice.roll() - 0.5));
                        let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                        let off = less(p, edge);
                        let (a, b, c) = (dot(ways[0], ways[0]), dot(ways[0], ways[1]), dot(ways[1], ways[1]));
                        let (x, y) = (dot(ways[0], off), dot(ways[1], off));
                        let inside = (a * y - b * x) / (a * c - b * b);
                        let at = if inside > 0.0 { [(c * x - b * y) / (a * c - b * b), inside] } else { [x / a, 0.0] };
                        let most = length([0, 1, 2].map(|k| off[k] - at[0] * ways[0][k] - at[1] * ways[1][k]));
                        let height = found(&map, &world, p, None).height.abs();
                        looked += 1;
                        if height > most * (1.0 + 1e-3) + 1e-6 {
                            wrong.push(format!(
                                "{name}, face {f}, {halvings} halvings: {height} for {most} at the most, {}",
                                height / most
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {looked}:\n{}", wrong.len(), wrong.join("\n"));
}

/// Between two walls of a gap, however deep: from the last foot on one of them the other's once that's nearer by a 20th,
/// come to fresh whichever is nearer
#[test]
fn between_two_walls_the_nearer_one_is_below() {
    for joined in [Joined::Wedge, Joined::Bottle, Joined::Case] {
        for (smooth, triangles) in [(false, false), (true, false), (false, true), (true, true)] {
            // (a smooth map's open edges aren't told so deep)
            let depths: &[usize] = if smooth && joined != Joined::Case { &[8, 14] } else { &[8, 20, 45, 100] };
            for &depth in depths {
                let gap = Gap { joined, smooth, triangles, rule: None, depth, wide: 5.0 };
                let what = format!("{joined:?}, smooth {smooth}, triangles {triangles}, {depth} down");
                let (map, face, _) = gap.made(false, [0.35, 0.4]);
                let (chart, search) = (map.chart(), &map.search);
                let (_, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
                let near = &found(&map, &world, [0.0; 3], None);
                assert_eq!(near.face, face, "{what}");
                let there =
                    map.asked(|| Others::new(&map.mesh, &chart, search, &world, near.foot, 9.0)?.next(&|f| f == face));
                let there = &there.unwrap().unwrap_or_else(|| panic!("{what}: no far wall")).at;
                let start = |at: &Below| Some((at.face, at.base.0.clone(), at.base.1.clone()));
                let off = |p: V3, wall: &Below| {
                    let from = start(wall).unwrap();
                    map.asked(|| below_from(&map.mesh, &chart, search, &world, p, from)).unwrap().height.abs()
                };
                for (share, from, wanted) in [
                    (0.3, None, near),
                    (0.7, None, there),
                    (0.7, start(near), there),
                    (0.3, start(there), near),
                    (0.505, None, there),
                    (0.505, start(near), near),
                    (0.495, start(there), there),
                ] {
                    // (eight levels down the walk itself goes round a wedge's fold to the other wall)
                    if depth == 8 && (share - 0.5f64).abs() < 0.1 {
                        continue;
                    }
                    // (that share of the way by how far off each wall is: they lean)
                    let at = |t: f64| [0, 1, 2].map(|k| near.foot[k] + t * (there.foot[k] - near.foot[k]));
                    let (mut low, mut high) = (0.0, 1.0);
                    for _ in 0..40 {
                        let t = 0.5 * (low + high);
                        let (one, other) = (off(at(t), near), off(at(t), there));
                        *(if one < share * (one + other) { &mut low } else { &mut high }) = t;
                    }
                    let p = at(low);
                    let got = found(&map, &world, p, from);
                    let off = off(p, wanted);
                    assert_eq!(got.face, wanted.face, "{what}, {share} of the way: {} for {off}", got.height);
                    assert!(got.height.abs() <= off * (1.0 + 1e-6), "{what}, {share}: {} for {off}", got.height);
                }
            }
        }
    }
}

/// A step through a wall thinner than the step is told, though its end is nearer the wall's far side: over that, and
/// so no crossing by the nearest point alone
#[test]
fn a_step_right_through_a_thin_wall_is_told() {
    let (points, faces) = cube();
    let slab: Mesh = (points.into_iter().map(|p| [p[0], p[1], 0.01 * p[2]]).collect(), faces);
    let map = Arc::new(made(cells(&slab, "bilinear", "0 0 0 0 0", 2)));
    // (the top's face; 128 cells across its 2 units, so the slab is 1.28 map units thick)
    let n = IBig::from(128);
    let text = eternal_tide_surface::world_text(7, &map.mesh.key(1, &IBig::from(50), &IBig::from(70), &n));
    let mut flown = Flown::new(map);
    let unit = 0.02 * quotient(&n, &IBig::from(1));
    let (from, to) = flown.crossing(&text, [0.0, 0.0, 1.0], [0.0, 0.0, -unit - 2.0]).unwrap().expect("a crossing");
    assert!((from - 1.0).abs() < 1e-6 && (to + unit + 2.0).abs() < 1e-6, "{from}, {to}");
    // (and from past it back up)
    let way = flown.way_down(&text, [0.0, 0.0, -unit - 2.0]).unwrap();
    assert!((way[2] - 2.0).abs() < 1e-6, "{way:?}");
}
