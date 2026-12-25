//! A mesh with some of its faces turned inside out (their corners listed the other way round, as an artist's mesh can
//! have them) is the same surface as with none turned: its smooth map's points, normals (a turned face's own the other
//! way) and points past a face's sides, in floats and exactly, and its fit through the mesh's points. The smooth
//! schemes' rules took each face's next corner round a vertex for its neighbors, so by a turned face one edge counted
//! twice and another not at all, and the faces there were apart along their sides (found by the review of 25 December
//! 2026, bug 62).

mod common;

use common::{Dice, Mesh, V3, cells, fan, house, icosahedron, length, less, made, octahedron, prism, sheet};
use dashu::rational::RBig;
use eternal_return_engine::chart::Chart;
use eternal_return_surface::Surface;
use eternal_return_surface::complete::fitted;
use std::collections::BTreeMap;

/// A box from 0 to n, each side n x n quads
fn grid_box(n: usize) -> Mesh {
    let mut numbers: BTreeMap<[usize; 3], usize> = BTreeMap::new();
    let mut faces = Vec::new();
    for (axis, side) in (0..3).flat_map(|axis| [(axis, 0), (axis, n)]) {
        for (x, y) in (0..n).flat_map(|x| (0..n).map(move |y| (x, y))) {
            let mut face = [(0, 0), (1, 0), (1, 1), (0, 1)]
                .map(|(i, j)| {
                    let mut p = [side; 3];
                    (p[(axis + 1) % 3], p[(axis + 2) % 3]) = (x + i, y + j);
                    let next = numbers.len();
                    *numbers.entry(p).or_insert(next)
                })
                .to_vec();
            if side == 0 {
                face.reverse();
            }
            faces.push(face);
        }
    }
    let mut points = vec![[0.0; 3]; numbers.len()];
    numbers.iter().for_each(|(p, &k)| points[k] = p.map(|x| x as f64));
    (points, faces)
}

/// Each smooth scheme's, some with an open edge: a name, the mesh, its chart
fn meshes() -> Vec<(&'static str, Mesh, &'static str)> {
    let square = [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]];
    vec![
        ("box of 24 quads", grid_box(2), "catmull_clark"),
        ("box of 54 quads", grid_box(3), "catmull_clark"),
        ("sheet", sheet(4), "catmull_clark"),
        ("open prism", prism(&square, true), "catmull_clark"),
        ("octahedron", octahedron(), "loop"),
        ("icosahedron", icosahedron(), "loop"),
        ("fan", fan(9, false), "loop"),
        ("house", house(), "stam_loop"),
    ]
}

/// The mesh with some of its faces turned inside out, and which
fn turned(mesh: &Mesh, dice: &mut Dice) -> (Mesh, Vec<bool>) {
    let mut mesh = mesh.clone();
    let share = [0.0, 0.2, 0.5, 1.0][dice.below(4)];
    let one = dice.below(mesh.1.len());
    let which: Vec<bool> = (0..mesh.1.len()).map(|f| f == one || dice.roll() < share).collect();
    mesh.1.iter_mut().zip(&which).filter(|(_, turned)| **turned).for_each(|(face, _)| face.reverse());
    (mesh, which)
}

/// A point of a face in the turned one's own (u, v)
fn over(sides: usize, (u, v): (f64, f64)) -> (f64, f64) {
    if sides == 4 { (u, 1.0 - v) } else { (u, 1.0 - u - v) }
}

/// A face's point past its sides or on it, exactly
fn exact(map: &Surface, face: usize, (u, v): (f64, f64)) -> V3 {
    let Chart::Smooth(chart) = map.chart() else { panic!("a flat map") };
    let [u, v] = [u, v].map(|x| RBig::try_from(x).unwrap());
    map.asked(|| {
        let (face, u, v) = chart.relocated_exactly(face, &u, &v)?;
        chart.exact_point(face, &u, &v)
    })
    .unwrap()
    .map(|x| x.to_f64().value())
}

#[test]
fn turned_faces_leave_the_surface_the_same() {
    for (name, mesh, chart) in meshes() {
        let mut dice = Dice::new(62);
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        for round in 0..8 {
            let (other, which) = turned(&mesh, &mut dice);
            let there = made(cells(&other, chart, "0 0 0 0 0", 2));
            for look in 0..200 {
                let f = dice.below(mesh.1.len());
                let sides = mesh.1[f].len();
                // (multiples of 1/64: a turned face's place for one is told without rounding. Every third is on a side,
                // every fourth past one by up to an eighth)
                let grid = |dice: &mut Dice| dice.below(65) as f64 / 64.0;
                let (mut u, mut v) = (grid(&mut dice), grid(&mut dice));
                if sides == 3 && u + v > 1.0 {
                    (u, v) = (1.0 - u, 1.0 - v);
                }
                if look % 3 == 0 {
                    v = 0.0;
                }
                if look % 4 == 0 {
                    (u, v) = (0.25 + u / 2.0, -(1.0 + dice.below(8) as f64) / 64.0);
                }
                let (a, b) = if which[f] { over(sides, (u, v)) } else { (u, v) };
                let said = format!("{name}, round {round}: face {f} at {u} {v}");
                let [here, moved] = [(&map, (u, v)), (&there, (a, b))].map(|(map, (u, v))| {
                    let (face, u, v) = ([f as i64], [u], [v]);
                    let chart = map.chart();
                    (chart.points(&face, &u, &v).unwrap()[0], chart.normals(&face, &u, &v).unwrap()[0])
                });
                let off = length(less(here.0, moved.0));
                assert!(off < 1e-9, "{said}: {off} away");
                let sign = if which[f] { -1.0 } else { 1.0 };
                let tilt = length(less(here.1, moved.1.map(|x| x * sign)));
                // (near the surface's own: by an open edge they stop short of it on one side of the point or the other,
                // at a corner they're its beside it, some way into the face)
                let corner = [u, v].iter().all(|x| *x == 0.0 || *x == 1.0);
                assert!(tilt < if corner { 0.1 } else { 1e-3 }, "{said}: its normal {tilt} off");
                if look % 8 < 2 {
                    let off = length(less(exact(&map, f, (u, v)), exact(&there, f, (a, b))));
                    assert!(off < 1e-12, "{said}: {off} away, exactly");
                }
            }
        }
    }
}

/// The surface still goes through the mesh's points where it's asked to
#[test]
fn a_mesh_with_turned_faces_is_fitted() {
    for (name, mesh, _) in meshes() {
        let mut dice = Dice::new(162);
        let whole = fitted(mesh.1.clone(), &mesh.0).unwrap();
        for round in 0..8 {
            let (other, _) = turned(&mesh, &mut dice);
            let there = fitted(other.1, &other.0).unwrap();
            assert!(there.miss < 1e-6, "{name}, round {round}: {} off", there.miss);
            for (a, b) in whole.points.iter().zip(&there.points) {
                assert!(length(less(*a, *b)) < 1e-6, "{name}, round {round}: {a:?} {b:?}");
            }
        }
    }
}

/// A band with one twist, whose faces can't all be wound alike: they meet along every side
#[test]
fn a_twisted_bands_faces_meet() {
    const LONG: usize = 8;
    let points = (0..LONG).flat_map(|i| (0..3).map(move |j| (i, j))).map(|(i, j)| {
        let (turn, off) = (i as f64 / LONG as f64 * std::f64::consts::TAU, j as f64 - 1.0);
        let out = 3.0 + off * (turn / 2.0).cos();
        [out * turn.cos(), out * turn.sin(), off * (turn / 2.0).sin()].map(|x| x as f32 as f64)
    });
    let at = |i: usize, j: usize| if i < LONG { i * 3 + j } else { 2 - j };
    let faces = (0..LONG)
        .flat_map(|i| (0..2).map(move |j| vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]))
        .collect();
    let mesh: Mesh = (points.collect(), faces);
    let map = made(cells(&mesh, "catmull_clark", "0 0 0 0 0", 2));
    let mut met = 0;
    for f in 0..mesh.1.len() {
        for (s, from) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].into_iter().enumerate() {
            let to = [(1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)][s];
            let (a, b) = (mesh.1[f][s], mesh.1[f][(s + 1) % 4]);
            for (g, other) in mesh.1.iter().enumerate().filter(|(g, _)| *g != f) {
                let corner = |x: usize| other.iter().position(|y| *y == x);
                let (Some(i), Some(j)) = (corner(a), corner(b)) else { continue };
                let place = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
                for t in 0..=16 {
                    let t = t as f64 / 16.0;
                    let mixed = |p: (f64, f64), q: (f64, f64)| (p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1));
                    let ((u, v), (x, y)) = (mixed(from, to), mixed(place[i], place[j]));
                    let two = map.chart().points(&[f as i64, g as i64], &[u, x], &[v, y]).unwrap();
                    assert!(length(less(two[0], two[1])) < 1e-12, "faces {f} and {g}: {two:?}");
                }
                met += 1;
            }
        }
    }
    assert_eq!(met, 2 * 3 * LONG, "sides shared, each from both");
}
