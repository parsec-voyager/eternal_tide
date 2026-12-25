//! The point below on maps of flat triangles ([`eternal_return_engine::below`]), against the nearest point of every
//! triangle round it: beside a corner whose faces fold up and down, along an open mesh's rim, and over a floor beside a
//! wall, where the walk from face to face used to end on a face that wasn't the nearest.

mod common;

use common::{Dice, Mesh, V3, cells, cube, fan, length, less, made};
use dashu::integer::IBig;
use eternal_return_engine::below::{World, below};
use eternal_return_engine::mesh::Key;

/// A box's sides cut into triangles
fn triangles((points, faces): Mesh) -> Mesh {
    (points, faces.iter().flat_map(|f| [vec![f[0], f[1], f[2]], vec![f[0], f[2], f[3]]]).collect())
}

/// Every second point round a fan's middle up, the others down
fn folded(n: usize) -> Mesh {
    let (mut points, faces) = fan(n, false);
    for (k, p) in points.iter_mut().enumerate().skip(1).take(n) {
        p[2] = if k % 2 == 0 { 0.8 } else { -0.8 };
    }
    (points, faces)
}

fn dot(a: V3, b: V3) -> f64 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

/// How far a point is from a triangle: a corner and the two ways to the others, however long
fn off_triangle(p: V3, corner: V3, ab: V3, ac: V3) -> f64 {
    let ap = less(p, corner);
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let (aa, bb, cc) = (dot(ab, ab), dot(ac, ac), dot(ab, ac));
    let den = aa * bb - cc * cc;
    let (v, w) = ((bb * d1 - cc * d2) / den, (aa * d2 - cc * d1) / den);
    if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
        return length([0, 1, 2].map(|k| ap[k] - v * ab[k] - w * ac[k]));
    }
    let side = |from: V3, way: V3| {
        let to = less(ap, from);
        let t = (dot(to, way) / dot(way, way)).clamp(0.0, 1.0);
        length([0, 1, 2].map(|k| to[k] - t * way[k]))
    };
    side([0.0; 3], ab).min(side([0.0; 3], ac)).min(side(ab, less(ac, ab)))
}

#[test]
fn no_other_face_round_a_corner_is_nearer() {
    let maps: [(&str, Mesh, usize); 5] = [
        ("a corner folded up and down", folded(8), 0),
        ("the corner of a room", triangles(cube()), 0),
        ("a rim's corner of five triangles", fan(5, true), 0),
        ("a rim's corner of two", fan(2, true), 0),
        ("a rim", fan(6, false), 25),
    ];
    let mut dice = Dice::new(3);
    for (name, mesh, vertex) in maps {
        let map = made(cells(&mesh, "bilinear", "0 0 0 0 0", 2));
        let chart = map.chart();
        for bits in [6, 30, 200] {
            let n = IBig::ONE << bits;
            let round = map.mesh.params(&Key::Vertex(vertex), &n);
            let world = World::new(n.clone(), map.rho, round[0].0, round[0].1.clone(), round[0].2.clone());
            // Every face round the corner: the corner, which is where the world begins, and the ways to its others
            let ways: Vec<[V3; 2]> = round
                .iter()
                .map(|(f, ..)| {
                    let corners = map.mesh.face_corners(*f);
                    let at = corners.iter().position(|&v| v == vertex).unwrap();
                    [1, 2].map(|k| {
                        let far = less(mesh.0[corners[(at + k) % 3]], mesh.0[vertex]);
                        far.map(|x| x * map.rho * 2f64.powi(bits as i32))
                    })
                })
                .collect();
            let mut foot = None;
            for _ in 0..400 {
                let camera = [0; 3].map(|_| 6.0 * dice.roll() - 3.0);
                let nearest =
                    ways.iter().map(|[ab, ac]| off_triangle(camera, [0.0; 3], *ab, *ac)).fold(f64::INFINITY, f64::min);
                // Come to fresh, and from the last one's foot, which is kept till another is nearer by a twentieth
                for (from, more) in [(None, 1.0), (foot.clone(), 1.0 / 0.95)] {
                    let found = below(&map.mesh, &chart, &map.search, &world, camera, from).unwrap();
                    let height = length(less(found.foot, camera));
                    assert!(
                        height <= nearest * more * (1.0 + 1e-6) + 1e-6,
                        "{name}, 2^{bits} cells across, {camera:?}: {height} down to face {}, {nearest} to the nearest",
                        found.face
                    );
                    foot = Some((found.face, found.base.0, found.base.1));
                }
            }
        }
    }
}
