//! Every post and beam of a giant level that comes within its window is drawn: random points on all of the level's
//! pieces, each on one of the faces built for the drone. A level turns giant with a window of some 2 of its cells, of
//! which a flight's start sees up to 0.8, and beams were missing there, up to one place in two on a smooth map's own
//! faces: one longer than its posts are big, or leaning over in a sharp hollow, was taken to be further off than it is,
//! and one on a wide face beside the drone's narrow one wasn't looked at (the code review of 27 December 2026). With a
//! window of a part of a cell the drone's own cell's pieces alone were, with no eye for those a wall at the cell's side
//! has leaning over it, nor for a slanted face's next row.
//! GIANTS=<places a map and level> [on from <seed>] for a longer run.

mod common;

use common::{Dice, V3, cells, each_seed, length, less, made};
use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::below::{World, below};
use eternal_return_engine::giant::{Asked, giant_level};
use eternal_return_engine::layout::Solids;
use eternal_return_engine::mesh::Key;
use eternal_return_engine::mesh_giants::{GiantShape, Here, build};
use eternal_return_engine::numbers::float_rational;
use eternal_return_engine::pieces::Bend;
use eternal_return_surface::{Surface, shape};
use serde_json::json;
use std::sync::Arc;

/// How much of a level's window is looked at
const SEEN: f64 = 0.99;
/// The drone's cells in one of level 0 (halvings)
const DOWN: usize = 14;

/// Posts and beams as the smooth monkey's, beams bent to follow the floor
fn pieces() -> GiantShape {
    let square = |low: f64, high: f64| json!([[low, -0.03], [high, -0.03], [high, 0.03], [low, 0.03]]);
    let list = json!([
        {"on": "vertex", "axes": "xy", "polygon": square(-0.03, 0.03), "low": -0.025, "high": 0.38},
        {"on": "edge", "axes": "xy", "polygon": square(-0.02, 1.02), "low": 0.31, "high": 0.35},
    ]);
    let mut giant = GiantShape::of(&shape::pieces(&list).unwrap());
    giant.shape.bend = Some(Bend::Curve);
    giant
}

/// A flat grid of 5 by 5 faces, its columns and its rows 1 wide, each after so many of `narrow`
fn unlike(narrow: f64, each: usize) -> Surface {
    let at = |n: usize| (0..n).map(|k| if (k + 1) % (each + 1) == 0 { 1.0 } else { narrow }).sum::<f64>();
    let points: Vec<V3> = (0..36).map(|n| [at(n % 6), at(n / 6), 0.0]).collect();
    let faces = (0..25).map(|n| n % 5 + 6 * (n / 5)).map(|p| vec![p, p + 1, p + 7, p + 6]).collect();
    made(cells(&(points, faces), "bilinear", "0 0 0 0 0", 2))
}

/// Two faces side by side, 1 along the side they share: a flat square and one that goes `up` from there
fn beside(up: V3) -> Surface {
    let points: Vec<V3> =
        vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0], up, [1.0 + up[0], up[1], up[2]]];
    made(cells(&(points, vec![vec![0, 1, 2, 3], vec![0, 4, 5, 1]]), "bilinear", "0 0 0 0 0", 2))
}

/// The faces of a list of corners
fn split_up(corners: &[f64], sizes: &[i64]) -> Vec<Vec<V3>> {
    let mut corners = corners.chunks_exact(3).map(|p| [p[0], p[1], p[2]]);
    sizes.iter().map(|&n| corners.by_ref().take(n as usize).collect()).collect()
}

/// Whether a point is on one of the faces (convex ones), to within `rough`
fn on(p: V3, faces: &[Vec<V3>], rough: f64) -> bool {
    let cross = |u: V3, v: V3| [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let dot = |u: V3, v: V3| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    faces.iter().any(|face| {
        (1..face.len() - 1).any(|i| {
            let (a, b, c) = (face[0], face[i], face[i + 1]);
            let n = cross(less(b, a), less(c, a));
            let size = length(n);
            let inside =
                |x: V3, y: V3| dot(cross(less(y, x), less(p, x)), n) / size / length(less(y, x)).max(1e-300) > -rough;
            size > 0.0 && (dot(n, less(p, a)) / size).abs() <= rough && inside(a, b) && inside(b, c) && inside(c, a)
        })
    })
}

/// A drone somewhere over the map, so `high` (cells of a level `level` halvings above DOWN), and that level's window
/// (cells): how many of the points looked at are on no face built
fn missing(map: &Surface, level: usize, (window, high): (f64, f64), seed: u64) -> Result<(), String> {
    let (mut dice, giant, k) = (Dice::new(seed + 1), pieces(), map.k);
    let depth = DOWN + level;
    let face = dice.below(map.mesh.len());
    let n = IBig::from(k).pow(depth);
    let (mut u, mut v) = (dice.roll(), dice.roll());
    if map.mesh.sides(face) == 3 && u + v > 1.0 {
        (u, v) = (1.0 - u, 1.0 - v);
    }
    let [i, j] = [u, v].map(|x| (RBig::from(n.clone()) * float_rational(x).unwrap()).round());
    let world = World::new(n.clone(), map.rho, face, i, j);
    let (chart, m) = (map.chart(), IBig::from(k).pow(level));
    let at = map.mesh.key(face, &world.u, &world.v, &n);
    map.asked(|| {
        let unit = map.rho * map.mesh.cell_at(&chart, &n, &at)?;
        let camera =
            chart.normals(&[face as i64], &[u], &[v])?[0].map(|x| x * unit * high * (k as f64).powi(DOWN as i32));
        let under = below(&map.mesh, &chart, &map.search, &world, camera, None)?;
        let cell = unit * (k as f64).powi(DOWN as i32);
        let window = window * cell;
        let here = Here {
            mesh: &map.mesh,
            chart: &chart,
            search: Some(&map.search),
            world: &world,
            levels: depth as i64,
            k,
            below: &under,
            camera,
            h: under.height.abs() * map.rho,
            view: window,
        };
        let whole = Arc::new(map.mesh.whole(&chart, &m)?);
        let got = build(&here, &giant, &[(level as i64, window, cell)], &|_| Some(whole.clone()))?;
        let built = got[0].faces.as_ref().map_or(Vec::new(), |faces| split_up(&faces.0, &faces.1));
        // (all of the level's pieces, their faces cut far outside the window)
        let all = whole.near(&map.mesh, &chart, &m, &map.mesh.key(0, &IBig::ZERO, &IBig::ZERO, &m), 1e9)?;
        let mut list: Vec<(i64, Vec<Key>)> = Vec::new();
        for r in 0..all.points.len() {
            let round = all.neighbors[r * all.width..(r + 1) * all.width].iter().filter(|&&n| n >= 0);
            list.push((0, std::iter::once(all.key(r)).chain(round.map(|&n| all.key(n as usize))).collect()));
        }
        for edge in &all.edges {
            let mut ends = edge.map(|r| all.key(r as usize)).to_vec();
            ends.sort();
            list.push((1, ends));
        }
        let foot = Solids { edge_top: 0.0, meet: 0.0, ..giant.solids };
        let camera = camera.map(|x| x / map.rho);
        let asked = Asked { m: &m, pieces: &list, camera, foot: &foot, window: 40.0 * window, float_within: 0.0 };
        let all = giant_level(&map.mesh, &chart, &world, &giant.shape, &asked)?;
        let (mut looked_at, mut missing) = (0, 0);
        for face in split_up(&all.corners, &all.sizes) {
            for _ in 0..3 {
                let share: Vec<f64> = face.iter().map(|_| 0.05 + dice.roll()).collect();
                let whole: f64 = share.iter().sum();
                let p = [0, 1, 2].map(|k| face.iter().zip(&share).map(|(c, w)| c[k] * w).sum::<f64>() / whole);
                if length(p) < SEEN * window {
                    looked_at += 1;
                    missing += usize::from(!on(p, &built, 1e-7 * window));
                }
            }
        }
        Ok((looked_at, missing))
    })
    .map_err(|stop| format!("level {level}, seed {seed}: {stop:?}"))
    .and_then(|(looked_at, missing)| match missing {
        0 => Ok(()),
        _ => Err(format!("level {level}, seed {seed}, face {face}: {missing} of {looked_at} points aren't drawn")),
    })
}

fn public(name: &str) -> Surface {
    let path = format!("{}/../../vectors/maps/{name}.json", env!("CARGO_MANIFEST_DIR"));
    Surface::completed(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()).unwrap()
}

/// A level's window as it turns giant, by a drone low over it
const WIDE: (f64, f64) = (2.0, 1.0 / (1 << DOWN) as f64);

#[test]
fn on_a_smooth_maps_own_faces() {
    let map = public("knobs");
    each_seed("GIANTS", 40, |seed| missing(&map, 0, WIDE, seed));
}

#[test]
fn on_a_smooth_map_in_triangles() {
    let map = public("knobs_triangles");
    each_seed("GIANTS", 40, |seed| missing(&map, seed as usize % 2, WIDE, seed));
}

#[test]
fn beside_wider_faces() {
    let maps = [unlike(0.2, 1), unlike(0.1, 2)];
    each_seed("GIANTS", 240, |seed| missing(&maps[seed as usize % 2], seed as usize % 6 / 2, WIDE, seed));
}

#[test]
fn where_a_wall_stands_on_the_floor() {
    // (a wall straight up, and ones leaning over the floor by 30 and 60 degrees)
    let maps = [[0.0, 0.0, 1.0], [0.0, 0.5, 0.75f64.sqrt()], [0.0, 0.75f64.sqrt(), 0.5]].map(beside);
    each_seed("GIANTS", 300, |seed| missing(&maps[seed as usize % 3], 3, (0.3, [0.05, 0.33][seed as usize % 2]), seed));
}

#[test]
fn beside_a_slanted_face() {
    let map = beside([20f64.to_radians().cos(), -20f64.to_radians().sin(), 0.0]);
    each_seed("GIANTS", 150, |seed| missing(&map, 1, (0.4, 0.33), seed));
}
