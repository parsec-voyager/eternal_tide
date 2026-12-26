//! A level's points near the drone on a smooth mesh, by its corners: none within reach is left out. The search goes on
//! from face to face, and entered one at the first of its points it met, often one at the edge of what's within reach:
//! the steps a face is given ran out on the way back, and a level's posts and beams stopped short on that side, by up to
//! half of them (26 December 2026).

mod common;

use common::{Mesh, cells, cube, house, made, octahedron};
use dashu::integer::IBig;
use eternal_return_surface::Surface;

/// How far out a level is asked (its cells by the drone)
const RADIUS: f64 = 8.0;

/// A box ten times as long as it's wide: by its corners cells are long and thin, each way on one face or another
fn long_box() -> Mesh {
    let (points, faces) = cube();
    (points.into_iter().map(|[x, y, z]| [x, 0.1 * y, 0.1 * z]).collect(), faces)
}

/// How many levels are asked from points by every corner of every face, near to far, and how many of them lack a
/// neighbor of a point within reach. (With every one of those there, each point within reach that can be come to is:
/// they go on from one to the next.)
fn short_of(map: &Surface) -> (usize, usize) {
    let (mut short, mut asked) = (0, 0);
    for halvings in [14, 40] {
        let m = IBig::ONE << halvings;
        for (f, off) in (0..map.mesh.len()).flat_map(|f| (0..halvings).step_by(2).map(move |off| (f, off))) {
            let off = IBig::ONE << off;
            let part = |n: i64| &off / IBig::from(n);
            for (i, j) in [(off.clone(), part(3)), (&m - &off, part(4)), (part(5), &m - &off)] {
                let center = map.mesh.key(f, &i, &j, &m);
                let near = map.asked(|| map.mesh.near(&map.chart(), &m, &center, RADIUS)).unwrap();
                let lacks = |&row: &usize| {
                    let there = near.neighbors[row * near.width..][..near.width].iter().filter(|&&n| n >= 0).count();
                    there < map.mesh.neighbors(&near.key(row), &m).len()
                };
                let lacking = (0..near.points.len()).filter(|&row| near.inner[row]).filter(lacks).count();
                if lacking > 0 {
                    println!("{halvings} halvings, face {f}, {i} {j}: {lacking} points lack a neighbor");
                }
                // (and it's still told by a walk's few points, not by whole faces)
                assert!(near.points.len() < 30_000, "face {f}, {i} {j}: {} points", near.points.len());
                (short, asked) = (short + usize::from(lacking > 0), asked + 1);
            }
        }
    }
    (short, asked)
}

#[test]
fn a_level_by_a_corner_has_every_point_within_reach() {
    for (name, chart, mesh) in [
        ("a box", "catmull_clark", cube()),
        ("a long box", "catmull_clark", long_box()),
        ("eight triangles", "loop", octahedron()),
        ("a house", "stam_loop", house()),
    ] {
        let (short, asked) = short_of(&made(cells(&mesh, chart, "0 0 0 0 0", 2)));
        println!("{name}: {short} levels short of {asked}");
        assert!(asked > 400);
        assert_eq!(short, 0, "{name}: levels short, of {asked}");
    }
}
