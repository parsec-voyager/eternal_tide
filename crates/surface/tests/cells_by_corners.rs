//! A level's cells by a smooth map's corners of few faces, where steps shrink toward the corner: a grid of as many of
//! them as reach the window by the face's own stretch stops short of it there. Here every cell round a corner is looked
//! at one by one, and those in the window are to be among what the walk finds ([`eternal_return_engine::cells`]).

mod common;

use common::{Mesh, V3, cells, cube, fan, icosahedron, length, less, made, octahedron};
use dashu::integer::IBig;
use eternal_return_engine::below::World;
use eternal_return_engine::cells::{self, Ask, DOWN, SQUARE, UP};
use eternal_return_engine::mesh::Key;
use eternal_return_surface::Surface;
use std::collections::{BTreeMap, BTreeSet};

/// So many cells from the corner each way are looked at
const ROUND: i64 = 36;

/// A face by the corner: its number, its sides, the corner in it, and its lattice points round that, by their steps
struct Round {
    face: usize,
    sides: usize,
    corner: [IBig; 2],
    points: BTreeMap<(i64, i64), V3>,
}

/// A cell: its face, its kind, and its steps from the corner
type Cell = (usize, i8, i64, i64);

fn round_a_corner(map: &Surface, world: &World, vertex: usize) -> Vec<Round> {
    let n = &world.n;
    let ways = |at: &IBig| if *at == IBig::ZERO { 0..=ROUND } else { -ROUND..=0 };
    let of = |(face, i, j): (usize, IBig, IBig)| {
        let sides = map.mesh.sides(face);
        let mut points = BTreeMap::new();
        for (a, b) in ways(&i).flat_map(|a| ways(&j).map(move |b| (a, b))) {
            let (i, j) = (&i + IBig::from(a), &j + IBig::from(b));
            if sides == 4 || &i + &j <= *n {
                points.insert((a, b), map.asked(|| world.offset_at(&map.chart(), face, &i, &j, n)).unwrap());
            }
        }
        Round { face, sides, corner: [i, j], points }
    };
    map.mesh.params(&Key::Vertex(vertex), n).into_iter().map(of).collect()
}

/// The cells round the corner with a corner, a side's middle or their own within a window of a center (a hair within it,
/// for roundings)
fn in_reach(faces: &[Round], center: V3, window: f64) -> BTreeSet<Cell> {
    let kinds: [(i8, usize, &[(i64, i64)]); 3] = [
        (SQUARE, 4, &[(0, 0), (1, 0), (1, 1), (0, 1)]),
        (UP, 3, &[(0, 0), (1, 0), (0, 1)]),
        (DOWN, 3, &[(1, 0), (1, 1), (0, 1)]),
    ];
    let mut found = BTreeSet::new();
    for round in faces {
        for (kind, _, corners) in kinds.iter().filter(|(_, sides, _)| *sides == round.sides) {
            // (a pointing back triangle's own first point isn't one of its corners, but is one of the lattice's)
            for &(a, b) in round.points.keys() {
                let at: Option<Vec<V3>> =
                    corners.iter().map(|(x, y)| round.points.get(&(a + x, b + y)).copied()).collect();
                let Some(at) = at else { continue };
                let middle = [0, 1, 2].map(|k| at.iter().map(|p| p[k]).sum::<f64>() / at.len() as f64);
                let sides = (0..at.len()).map(|c| [0, 1, 2].map(|k| (at[c][k] + at[(c + 1) % at.len()][k]) / 2.0));
                if at.iter().copied().chain(sides).chain([middle]).any(|p| length(less(p, center)) < 0.999 * window) {
                    found.insert((round.face, *kind, a, b));
                }
            }
        }
    }
    found
}

#[test]
fn every_cell_in_reach_by_a_corner_is_found() {
    let (points, faces) = cube();
    let stretched = (points.iter().map(|p| [2.0 * p[0], p[1], 4.0 * p[2]]).collect(), faces);
    let shapes: [(&str, Mesh, &str); 5] = [
        ("a cube", cube(), "catmull_clark"),
        ("a stretched cube", stretched, "catmull_clark"),
        ("four triangles of an open mesh", fan(4, false), "loop"),
        ("an octahedron", octahedron(), "loop"),
        ("an icosahedron", icosahedron(), "loop"),
    ];
    for (name, mesh, chart) in shapes {
        let map = made(cells(&mesh, chart, "0 0 0 0 0", 2));
        for bits in [10, 40] {
            let n = IBig::ONE << bits;
            let world = World::new(n.clone(), map.rho, 0, IBig::ZERO, IBig::ZERO);
            let faces = round_a_corner(&map, &world, map.mesh.face_corners(0)[0]);
            // (how long the corner's own first cell is)
            let first = length(faces[0].points[&(1, 0)]);
            for round in &faces {
                for (a, b) in [(0, 0), (1, 0), (2, 1), (4, 4), (0, 9), (12, 3)] {
                    // (into the face, from whichever of its corners it is)
                    let inward = |at: &IBig, by: i64| if *at == IBig::ZERO { by } else { -by };
                    let (a, b) = (inward(&round.corner[0], a), inward(&round.corner[1], b));
                    let Some(&center) = round.points.get(&(a, b)) else { continue };
                    for window in [0.3, 2.0, 8.0].map(|cells| cells * first) {
                        let ask = Ask {
                            m: &n,
                            scale: world.rho,
                            center,
                            window,
                            cap: 200,
                            start: (round.face, &round.corner[0] + IBig::from(a), &round.corner[1] + IBig::from(b)),
                            others: Vec::new(),
                        };
                        let found = map.asked(|| cells::cells(&map.mesh, &map.chart(), &world, &ask)).unwrap();
                        let cell = |c: usize| -> Option<Cell> {
                            let root = found.roots.iter().find(|root| root.face as i64 == found.face[c])?;
                            let corner = &faces.iter().find(|round| round.face == root.face)?.corner;
                            let steps = |x: &IBig, k: usize| {
                                i64::try_from(&(x - &corner[k])).ok().map(|from| from + found.coef[c][k])
                            };
                            Some((root.face, found.kind[c], steps(&root.i, 0)?, steps(&root.j, 1)?))
                        };
                        let has: BTreeSet<Cell> = (0..found.face.len()).filter_map(cell).collect();
                        let wanted = in_reach(&faces, center, window);
                        let missing: Vec<&Cell> = wanted.difference(&has).collect();
                        assert!(
                            missing.is_empty(),
                            "{name}, 2^{bits} cells across, from {:?} of face {}: {} of the {} cells within {window} \
                             missing, {:?} the first",
                            (a, b),
                            round.face,
                            missing.len(),
                            wanted.len(),
                            missing[0]
                        );
                    }
                }
            }
        }
    }
}
