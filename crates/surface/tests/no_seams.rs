//! The map's own surface as drawn has no seams: beside a finer cell a coarser one's side was one straight line where
//! the finer ones' goes from point to point of the surface, and the sky showed through between the two, a pixel here and
//! there on a bent floor (31 December 2026).

mod common;

use common::{Mesh, V3, cells, cube, icosahedron, length, less, made};
use dashu::integer::IBig;
use eternal_return_engine::below::World;
use eternal_return_engine::seams::closed;
use std::collections::HashMap;

/// The sides only one of the polygons has, but for those by the walls of the cube they are cut to (past what's drawn: a
/// coarse side and the finer ones along it are cut there at places of their own)
fn lone(polygons: &[Vec<V3>], reach: f64) -> Vec<[V3; 2]> {
    let mut sides: HashMap<[[u64; 3]; 2], (usize, [V3; 2])> = HashMap::new();
    for polygon in polygons {
        for (k, a) in polygon.iter().enumerate() {
            let b = &polygon[(k + 1) % polygon.len()];
            let mut ends = [a, b].map(|p| p.map(|x| (x + 0.0).to_bits()));
            ends.sort();
            sides.entry(ends).or_insert((0, [*a, *b])).0 += 1;
        }
    }
    let walls = |side: &[V3; 2]| side.iter().flatten().any(|x| x.abs() > 0.8 * reach);
    sides.into_values().filter(|(count, side)| *count == 1 && side[0] != side[1] && !walls(side)).map(|x| x.1).collect()
}

#[test]
fn the_maps_own_surface_is_drawn_with_no_seams() {
    let bent = |(points, faces): Mesh, by: [f64; 3]| -> Mesh {
        (points.into_iter().map(|p| [0, 1, 2].map(|k| by[k] * p[k])).collect(), faces)
    };
    let maps = [
        ("a smooth cube", cube(), "catmull_clark"),
        ("a smooth plank", bent(cube(), [2.0, 0.3, 1.0]), "catmull_clark"),
        ("a smooth ball", icosahedron(), "loop"),
        ("a flat-faced ball", icosahedron(), "bilinear"),
    ];
    for (name, mesh, chart) in maps {
        let mut closed_up = 0;
        for k in [2, 3] {
            let map = made(cells(&mesh, chart, "0 0 0 0 0", k));
            let chart = map.chart();
            for levels in [3usize, 6, 12, 40] {
                let n = IBig::from(k).pow(levels);
                let (u, v) = (&n * IBig::from(3) / IBig::from(10), &n * IBig::from(2) / IBig::from(10));
                let world = World::new(n, map.rho, 0, u, v);
                // (the drone 1 up, over the anchor's point)
                let (_, normals) = map
                    .asked(|| world.face_about_shaded(&chart, 0, map.mesh.sides(0), [0.0; 3], 1.0, k as u32))
                    .unwrap();
                let up = normals[0][0];
                let reach = 64.0;
                let (mut polygons, mut normals) = (Vec::new(), Vec::new());
                for f in 0..map.mesh.len() {
                    let ask = || world.face_about_shaded(&chart, f, map.mesh.sides(f), up, reach, k as u32);
                    let (cells, lit) = map.asked(ask).unwrap();
                    polygons.extend(cells);
                    normals.extend(lit);
                }
                let (were, before) = (polygons.clone(), lone(&polygons, reach).len());
                closed(&mut polygons, &mut normals);
                let left = lone(&polygons, reach);
                closed_up += before;
                let place = format!("{name}, {k} a level, {levels} down");
                eprintln!("{place}: {} polygons, {before} open sides to {}", polygons.len(), left.len());
                assert!(left.is_empty(), "{place}: {} open sides, {:?}", left.len(), left[0]);
                for ((was, now), lit) in were.iter().zip(&polygons).zip(&normals) {
                    assert_eq!(now.len(), lit.len(), "{place}: a normal a corner");
                    // (its own corners stay, to a float's last digits of a mesh of 4-byte ones, in their order)
                    let mut rest = now.iter();
                    for corner in was {
                        let near = |p: &&V3| length(less(**p, *corner)) <= 1e-5 * length(*corner);
                        assert!(rest.any(|p| near(&p)), "{place}: a corner of {was:?} not in {now:?}");
                    }
                }
            }
        }
        assert!(closed_up > 100, "{name}: {closed_up} open sides to close");
    }
}
