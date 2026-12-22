//! The point below past 2^CORNER_BITS cells across a face of the smooth Darb torus where darb_corner_ticks.rs doesn't
//! look: along a triangle's long side. Until 22 December 2026 the foot stood still while the camera went along one.

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use dashu::integer::IBig;
use eternal_return_engine::below::{World, below};
use eternal_return_engine::chart::V3;
use std::sync::OnceLock;

/// A lattice point of a face
type Place = (usize, IBig, IBig);

/// The map, loaded once for every test here (about 470 MB a copy), its chart searching as the Godot host's does
fn darb() -> &'static sub_map::SubMap {
    static MAP: OnceLock<sub_map::SubMap> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = sub_map::sub_map("darb_torus_smooth");
        map.smooth.as_mut().unwrap().chart.vertex_fix = true;
        map
    })
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: V3) -> V3 {
    a.map(|x| x / norm(a))
}

/// p + s a + t b
fn along(p: V3, s: f64, a: V3, t: f64, b: V3) -> V3 {
    [0, 1, 2].map(|k| p[k] + s * a[k] + t * b[k])
}

/// Two directions in the plane of a normal, square to each other
fn in_plane(up: V3) -> (V3, V3) {
    let a = unit(cross(up, if up[0].abs() < 0.6 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    (a, cross(up, a))
}

/// Flights over triangles' long sides, 3 up, each tick started from the last foot, the first from a point on the side
#[test]
fn along_a_triangles_long_side() {
    let map = darb();
    let chart = map.chart();
    let (mut tried, mut off) = (0, Vec::new());
    let triangles = (0..map.mesh.len()).filter(|&f| map.mesh.sides(f) == 3).step_by(97);
    for (number, face) in triangles.enumerate() {
        for levels in [26usize, 33, 45] {
            let n = IBig::from(488) << levels;
            let i = &n * IBig::from(1 + number % 7) / IBig::from(8);
            let j = &n - &i;
            let world = World::new(n.clone(), map.rho, face, i, j);
            let u = (1 + number % 7) as f64 / 8.0;
            let up = unit(map.asked(|| chart.normal(face, u, 1.0 - u)).unwrap());
            let (a, b) = in_plane(up);
            let turn = number as f64;
            let way = along([0.0; 3], turn.cos(), a, turn.sin(), b);
            let mut start: Option<Place> = None;
            for tick in -6..=6 {
                let camera = along([0.0; 3], 3.0, up, 2.0 * tick as f64, way);
                let found = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, start.clone())).unwrap();
                tried += 1;
                let height = found.height.abs() * map.rho;
                if (height - 3.0).abs() > 0.01 {
                    off.push(format!("face {face} depth {levels} tick {tick}: {height}"));
                }
                start = Some((found.face, found.base.0, found.base.1));
            }
        }
    }
    println!("{} of {tried} off: {:#?}", off.len(), &off[..off.len().min(12)]);
    assert!(tried > 500 && off.is_empty(), "{} of {tried} off the height 3", off.len());
}
