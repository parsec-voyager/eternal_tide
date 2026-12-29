//! A smooth map's level drawn from its faces' models (a rule's tiles: the fine ones as supertiles, a coarse one cut near
//! the foot) has its tiles where the surface is, by a corner of three faces or of five too, and on a narrow gap's far
//! wall. There a face's parameters have no second order and their first is 0 or without end, and a level whose tiles
//! start from that corner took its shape from there: at any depth its bars were off by nearly all their distance,
//! hanging in the sky beside a smooth Penrose cube or not there at all (26 December 2026).

mod common;

use common::levels::{HEIGHT, SIGHT, look};
use common::odd::{ruled, spindle, thirty};
use common::{Gap, Joined, Mesh, V3, cube, icosahedron, length, less, made, octahedron};
use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::below::{World, below};
use eternal_return_engine::levels::Here;
use eternal_return_engine::numbers::float_rational;
use eternal_return_engine::rule::Rule;
use eternal_return_engine::sub_ground::cut_rung;
use eternal_return_surface::{Surface, asked_tally, world_text};
use serde_json::json;

/// A smooth map of Penrose tiles
fn tiled(mesh: &Mesh, text: &str) -> Surface {
    made(ruled(mesh, "catmull_clark", text, "penrose"))
}

/// The mesh's map `depth` levels down at (u, v) of face f, and the drone's place over it: HEIGHT up, a little aside
fn over(mesh: &Mesh, depth: usize, f: usize, [u, v]: [f64; 2]) -> (Surface, V3) {
    let map = tiled(mesh, "0 0 0 0 0");
    let n = IBig::ONE << depth;
    let [i, j] = [u, v].map(|x| (RBig::from(n.clone()) * float_rational(x).unwrap()).round());
    // (a corner has no normal of its own in floats)
    let up = map.asked(|| map.chart().normals(&[f as i64], &[u.max(1e-9)], &[v.max(1e-9)])).unwrap()[0];
    let aside = [0.13, -0.21, 0.17];
    let p = [0, 1, 2].map(|k| HEIGHT * (up[k] + aside[k]));
    (tiled(mesh, &world_text(depth as i64, &map.mesh.key(f, &i, &j, &n))), p)
}

/// The x whose point (x, x) of face f is `off` map units from its first corner, `depth` levels down
fn from_corner(mesh: &Mesh, depth: usize, f: usize, off: f64) -> f64 {
    let map = tiled(mesh, "0 0 0 0 0");
    let at = |x: f64| map.points(&[f as i64], &[x], &[x]).unwrap()[0];
    let (mut lo, mut hi) = (0.0, 0.4);
    for _ in 0..80 {
        let middle = 0.5 * (lo + hi);
        let far = length(less(at(middle), at(0.0))) * (depth as f64).exp2();
        *(if far < off { &mut lo } else { &mut hi }) = middle;
    }
    hi
}

#[test]
fn a_smooth_maps_big_tiles_are_on_it_by_its_corners() {
    let (mut looked, mut drawn) = (0, 0);
    // (faces whose first corner is one of three faces, or of five: a level's tiles start from there)
    for (name, mesh) in [("a cube", cube()), ("thirty quads", thirty())] {
        for (depth, off) in [(12, 300.0), (12, 1e9), (26, 30.0), (40, 3.0), (40, 300.0), (40, 1e9)] {
            let x = from_corner(&mesh, depth, 0, off);
            let (map, p) = over(&mesh, depth, 0, [x, x]);
            let what = format!("{name}, {depth} down, {off} from a corner");
            let found = look(&map, depth, p, 0.01, None).unwrap_or_else(|why| panic!("{what}: {why}"));
            looked += found.iter().map(|level| level.own + level.others).sum::<usize>();
            drawn += found.iter().filter(|level| level.whole || level.near).count();
        }
    }
    println!("{looked} places looked at, {drawn} levels drawn");
    assert!(looked > 5000 && drawn > 200, "{looked} places looked at, {drawn} levels drawn");
}

/// By a corner of a triangle that Darb's tiling has 36 degrees wide, tiles were off along the surface by up to half their
/// distance: a point of a face's model nearer than it was measured to was taken for less off, as if it were nearer still;
/// it went through the few points of so thin a corner, whatever it did between them; and moved on with the drone, it was
/// no longer the one that was measured (27 December 2026)
#[test]
fn a_thin_triangles_big_tiles_are_on_it_by_its_corners() {
    // (a spindle of five triangles round a tip and one of eight, their points pushed about a little)
    let five = [
        [1.05, 0.038, -0.096],
        [0.335, 0.841, -0.002],
        [-0.765, 0.482, -0.055],
        [-0.867, -0.635, 0.02],
        [0.315, -0.838, -0.051],
        [-0.114, -0.068, 1.072],
        [0.081, -0.032, -0.916],
    ];
    let eight = [
        [1.053, -0.03, 0.026],
        [0.691, 0.701, 0.071],
        [0.014, 1.027, -0.062],
        [-0.653, 0.774, -0.062],
        [-0.981, 0.076, -0.045],
        [-0.738, -0.771, -0.075],
        [0.032, -0.969, -0.066],
        [0.677, -0.723, -0.043],
        [0.064, 0.002, 1.039],
        [0.035, 0.034, -0.928],
    ];
    // (a shape, the world's text and the drone's place: three for the first of these, then one for each of the others)
    let places = [
        (spindle(7), "20 0 8 0 0", [0.6573207850629097, 0.3853478233551767, -1.2920667322393637]),
        (spindle(5), "9 1 6 1ff 0", [0.9804922704241386, 0.4593291189595655, 1.0381000279907266]),
        (spindle(4), "12 1 6 1 0", [-1.497, 0.03, -0.089]),
        ((five.to_vec(), spindle(5).1), "16 2 6 2 fffb", [0.6124309748355989, 0.3539511028817854, 1.322742196284176]),
        ((eight.to_vec(), spindle(8).1), "16 2 c 3 1", [0.08110103515401074, -1.494287987141275, -0.10259645989129121]),
    ];
    let mut drawn = 0;
    for (mesh, text, p) in places {
        let depth = text.split(' ').next().unwrap().parse().unwrap();
        let map = made(ruled(&mesh, "loop", text, "darb_imam"));
        let what = format!("{} triangles round a tip, {text}", mesh.1.len() / 2);
        let found = look(&map, depth, p, 0.04, None).unwrap_or_else(|why| panic!("{what}: {why}"));
        drawn += found.iter().filter(|level| level.whole).count();
    }
    assert!(drawn >= 3, "{drawn} levels drawn as supertiles");
}

/// By a side of a face a coarse level's tile reaches over from the next face: its bars are drawn from under the drone,
/// however deep, not from as far as the face they start on goes
#[test]
fn a_tile_that_reaches_over_a_side_is_right_under_the_drone() {
    for (u, v) in [(0.1, 0.004), (0.004, 0.1)] {
        let (map, p) = over(&cube(), 26, 0, [u, v]);
        let found = look(&map, 26, p, 0.01, None).unwrap();
        let coarse: Vec<_> = found.iter().filter(|level| level.unit > 100.0 * SIGHT).collect();
        assert!(coarse.len() > 15 && coarse.iter().all(|level| level.near), "a coarse level left to a build");
    }
}

#[test]
fn a_narrow_gaps_far_wall_has_its_big_tiles() {
    let (depth, wide) = (12, 6.0);
    let gap = Gap { joined: Joined::Case, smooth: true, triangles: false, rule: Some("penrose"), depth, wide };
    let (map, ..) = gap.made(false, [0.35, 0.4]);
    let found = look(&map, depth, [HEIGHT, 0.1, -0.2], 0.01, None).unwrap();
    let far: usize = found.iter().filter(|level| level.whole).map(|level| level.others).sum();
    let near = found.iter().filter(|level| level.near).count();
    println!("{far} places on the far wall, {near} levels cut near");
    assert!(far > 30 && near > 5, "{far} places on the far wall, {near} levels cut near");
}

/// A tile that starts right at a corner of five faces, or of four triangles, is told as there: a rounding error off, the
/// surface there was worked out exactly some 50 halvings down the face, 25 to 50 ms of the headset's frame the first time
/// a coarse level came by such a corner of the smooth Darb torus (26 December 2026)
#[test]
fn a_tile_that_starts_at_a_corner_asks_for_no_exact_pieces() {
    let decagon = &Rule::shared("darb_imam").unwrap().prototile[0];
    for (name, mesh) in [("an icosahedron", icosahedron()), ("an octahedron", octahedron())] {
        // (each face the triangle from one of the tile's sides to where the tile starts, told from that side)
        for side in 1..decagon.len() - 1 {
            let ideal = [side, side + 1, 0].map(|k| decagon[k].clone().map(|x| i64::try_from(x).unwrap())).concat();
            let mut data = ruled(&mesh, "loop", "0 0 0 0 0", "darb_imam");
            data["faces"]["ideal"] = json!(vec![ideal; mesh.1.len()]);
            let map = made(data);
            let (chart, (_, world)) = (map.chart(), World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap());
            let (of, here) = (map.levels_map(&chart).unwrap(), Here { text: &map.text, world: &world, levels: 0 });
            let p = map.points(&[0], &[0.3], &[0.3]).unwrap()[0].map(|x| 1.5 * x);
            let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, p, None)).unwrap();
            asked_tally();
            let rung = map.asked(|| cut_rung(&of, &here, &under, None, 0, 1e3, under.foot)).unwrap();
            let gives = asked_tally().gives;
            let what = format!("{name}, from the decagon's side {side}");
            assert_eq!(rung.faces.len(), mesh.1.len(), "{what}: faces with tiles");
            assert_eq!(gives, 0, "{what}: exact pieces asked for by the frame");
        }
    }
}
