//! A cells map's cells near a point ([`eternal_return_engine::cells`]) on a flat unit cube, against every cell of every
//! face looked at one by one: the walk finds exactly the cells whose middle is within their radius of the window, in
//! the middle of a face and by an edge (where it goes on into the face across it). (On real maps it's held against the
//! add-on's own walk on recorded builds: its tools/checks/cells.py.) And on two cubes apart, and two that
//! cross, meshes of two parts.

use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::below::{Search, World, below, elsewhere};
use eternal_return_engine::cells::{Ask, SQUARE, cells};
use eternal_return_engine::chart::{Bilinear, Chart, V3};
use eternal_return_engine::ground::grounds;
use eternal_return_engine::mesh::Mesh;
use eternal_return_engine::numbers::float_rational;

fn cube() -> (Vec<V3>, Vec<Vec<usize>>) {
    let positions = (0..8).map(|v| [(v & 1) as f64, ((v >> 1) & 1) as f64, ((v >> 2) & 1) as f64]).collect();
    let faces = vec![
        vec![0, 2, 3, 1],
        vec![4, 5, 7, 6],
        vec![0, 1, 5, 4],
        vec![2, 6, 7, 3],
        vec![0, 4, 6, 2],
        vec![1, 3, 7, 5],
    ];
    (positions, faces)
}

/// Face f's point at (u, v): the bilinear patch from its corner 0 (u toward corner 1, v toward corner 3)
fn point(positions: &[V3], face: &[usize], u: f64, v: f64) -> V3 {
    let [a, b, c, d] = [0, 1, 2, 3].map(|k| positions[face[k]]);
    [0, 1, 2].map(|k| a[k] * (1.0 - u) * (1.0 - v) + b[k] * u * (1.0 - v) + c[k] * u * v + d[k] * (1.0 - u) * v)
}

/// Every cell of every face (M across) whose middle is within its radius of the window round center (map units:
/// the mesh's from the anchor's point, times N), as (face, I, J)
fn brute_force(
    positions: &[V3],
    faces: &[Vec<usize>],
    m: usize,
    n: f64,
    anchor: V3,
    center: V3,
    window: f64,
) -> Vec<(i64, i64, i64)> {
    let mut out = Vec::new();
    for (f, face) in faces.iter().enumerate() {
        for x in 0..m {
            for y in 0..m {
                let corners = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)].map(|(i, j)| {
                    let p = point(positions, face, i as f64 / m as f64, j as f64 / m as f64);
                    [0, 1, 2].map(|k| (p[k] - anchor[k]) * n - center[k])
                });
                let middle = [0, 1, 2].map(|k| corners.iter().map(|c| c[k]).sum::<f64>() / 4.0);
                let length = |p: V3| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
                let radius = corners
                    .iter()
                    .map(|c| length([c[0] - middle[0], c[1] - middle[1], c[2] - middle[2]]))
                    .fold(0.0, f64::max);
                // (A hair of slack either way: the walk's places come from the chart's steps, not these)
                if length(middle) - radius <= window + 1e-9 {
                    out.push((f as i64, x as i64, y as i64));
                }
            }
        }
    }
    out.sort();
    out
}

#[test]
fn a_cubes_cells_near_a_point() {
    let (positions, faces) = cube();
    let chart = Bilinear::new(&positions, &faces).unwrap();
    let mesh = Mesh::new(faces.clone(), vec![1.0; 6], vec![1.0; 6], vec![0.0; 6]).unwrap();
    let flat = Chart::Flat(&chart);
    // The anchor: face 0's middle, 1024 units across a face, a map unit a unit; level M = 8 cells across a face, a
    // cell 128 map units
    let world = World::new(IBig::from(1024), 1.0, 0, IBig::from(512), IBig::from(512));
    let anchor = [0.5, 0.5, 0.0];
    let m = IBig::from(8);
    let ask = |center: V3, window: f64, start: (usize, i64, i64)| Ask {
        m: &m,
        scale: 128.0,
        center,
        window,
        cap: 1024,
        start: (start.0, IBig::from(start.1), IBig::from(start.2)),
        others: None,
        seen: None,
    };

    // At the face's middle: 32 cells round it on face 0 alone, its root there
    let found = cells(&mesh, &flat, &world, &ask([0.0; 3], 300.0, (0, 4, 4))).unwrap();
    assert_eq!(found.roots.len(), 1);
    assert_eq!((found.roots[0].face, found.roots[0].place), (0, [0.0; 3]));
    let mut got: Vec<(i64, i64, i64)> = (0..found.face.len())
        .map(|c| {
            let root = found.roots.iter().find(|r| r.face as i64 == found.face[c]).unwrap();
            let (i, j) = (i64::try_from(&root.i).unwrap(), i64::try_from(&root.j).unwrap());
            (found.face[c], i + found.coef[c][0], j + found.coef[c][1])
        })
        .collect();
    got.sort();
    assert_eq!(got.len(), 32);
    assert_eq!(got, brute_force(&positions, &faces, 8, 1024.0, anchor, [0.0; 3], 300.0));
    assert!(found.kind.iter().all(|&k| k == SQUARE));

    // By the edge x = 1 (face 0's v = 1): on into face 5, the cube's side there, and the same cells as one by one
    let center = [448.0, 0.0, 0.0];
    let found = cells(&mesh, &flat, &world, &ask(center, 200.0, (0, 4, 8))).unwrap();
    assert!(found.roots.iter().any(|r| r.face == 5), "{:?}", found.roots);
    let mut got: Vec<(i64, i64, i64)> = (0..found.face.len())
        .map(|c| {
            let root = found.roots.iter().find(|r| r.face as i64 == found.face[c]).unwrap();
            let (i, j) = (i64::try_from(&root.i).unwrap(), i64::try_from(&root.j).unwrap());
            (found.face[c], i + found.coef[c][0], j + found.coef[c][1])
        })
        .collect();
    got.sort();
    let wanted = brute_force(&positions, &faces, 8, 1024.0, anchor, center, 200.0);
    assert!(wanted.iter().any(|c| c.0 == 5));
    assert_eq!(got, wanted);
}

#[test]
fn a_mesh_of_two_parts_has_its_cells_on_both() {
    // The unit cube and another a quarter of its side past x = 1, no side or corner shared: two parts, as a monkey's
    // head and its eyes are
    let (mut positions, mut faces) = cube();
    positions.extend(cube().0.iter().map(|p| [p[0] + 1.25, p[1], p[2]]));
    faces.extend(cube().1.iter().map(|f| f.iter().map(|v| v + 8).collect::<Vec<_>>()));
    let chart = Bilinear::new(&positions, &faces).unwrap();
    let mesh = Mesh::new(faces.clone(), vec![1.0; 12], vec![1.0; 12], vec![0.0; 12]).unwrap();
    let flat = Chart::Flat(&chart);
    assert_eq!(mesh.part_count(), 2);
    assert!((0..12).all(|f| mesh.part_of(f) == f / 6));
    let world = World::new(IBig::from(1024), 1.0, 0, IBig::from(512), IBig::from(512));
    let anchor = [0.5, 0.5, 0.0];
    let middle =
        faces.iter().map(|f| [0, 1, 2].map(|k| f.iter().map(|&v| positions[v][k]).sum::<f64>() / 4.0)).collect();
    let search = Search {
        middle,
        radius: vec![0.5f64.sqrt(); 12],
        order: 0,
        patches: None,
        far: Default::default(),
        bent: Default::default(),
    };
    let m = IBig::from(8);
    // By the edge x = 1 of face 0: the other cube's nearest side is 320 map units off
    let center = [448.0, 0.0, 0.0];
    let others = |window: f64| elsewhere(&mesh, &flat, &search, &world, center, window, 0).unwrap();
    assert!(others(300.0).is_empty(), "the other cube out of reach");
    let window = 600.0;
    assert_eq!(others(window).len(), 1);
    assert_eq!(mesh.part_of(others(window)[0].at.face), 1);
    let ask = Ask {
        m: &m,
        scale: 128.0,
        center,
        window,
        cap: 1024,
        start: (0, IBig::from(4), IBig::from(8)),
        others: Some(&search),
        seen: None,
    };
    let found = cells(&mesh, &flat, &world, &ask).unwrap();
    let mut got: Vec<(i64, i64, i64)> = (0..found.face.len())
        .map(|c| {
            let root = found.roots.iter().find(|r| r.face as i64 == found.face[c]).unwrap();
            let (i, j) = (i64::try_from(&root.i).unwrap(), i64::try_from(&root.j).unwrap());
            (found.face[c], i + found.coef[c][0], j + found.coef[c][1])
        })
        .collect();
    got.sort();
    let wanted = brute_force(&positions, &faces, 8, 1024.0, anchor, center, window);
    assert!(wanted.iter().any(|c| c.0 >= 6));
    assert_eq!(got, wanted);
}

/// Where three faces share a side, two of them lead over it to each other and the third to one of those: its cells are
/// there whichever face the walk starts on. It counted as come to over that side, and was bare (26 December 2026)
#[test]
fn a_third_face_on_a_side_has_its_cells() {
    // A floor of two squares and a wall on the side between them
    let positions: Vec<V3> = [[0, 0, 0], [0, 1, 0], [-1, 0, 0], [-1, 1, 0], [1, 0, 0], [1, 1, 0], [0, 0, 1], [0, 1, 1]]
        .map(|p| p.map(f64::from))
        .to_vec();
    let faces = vec![vec![2, 0, 1, 3], vec![0, 4, 5, 1], vec![0, 1, 7, 6]];
    let chart = Bilinear::new(&positions, &faces).unwrap();
    let mesh = Mesh::new(faces.clone(), vec![1.0; 3], vec![1.0; 3], vec![0.0; 3]).unwrap();
    let flat = Chart::Flat(&chart);
    let middle: Vec<V3> =
        faces.iter().map(|f| [0, 1, 2].map(|k| f.iter().map(|&v| positions[v][k]).sum::<f64>() / 4.0)).collect();
    let anchors = middle.clone();
    let search = Search {
        middle,
        radius: vec![0.5f64.sqrt(); 3],
        order: 0,
        patches: None,
        far: Default::default(),
        bent: Default::default(),
    };
    let m = IBig::from(8);
    // (from the middle of the side, on each face)
    for (f, start) in [[8, 4], [0, 4], [4, 0]].into_iter().enumerate() {
        let world = World::new(IBig::from(1024), 1.0, f, IBig::from(512), IBig::from(512));
        let center = [0, 1, 2].map(|k| 1024.0 * ([0.0, 0.5, 0.0][k] - anchors[f][k]));
        let start = (f, IBig::from(start[0]), IBig::from(start[1]));
        let ask =
            Ask { m: &m, scale: 128.0, center, window: 300.0, cap: 1024, start, others: Some(&search), seen: None };
        let found = cells(&mesh, &flat, &world, &ask).unwrap();
        let mut got: Vec<(i64, i64, i64)> = (0..found.face.len())
            .map(|c| {
                let root = found.roots.iter().find(|r| r.face as i64 == found.face[c]).unwrap();
                let (i, j) = (i64::try_from(&root.i).unwrap(), i64::try_from(&root.j).unwrap());
                (found.face[c], i + found.coef[c][0], j + found.coef[c][1])
            })
            .collect();
        got.sort();
        let wanted = brute_force(&positions, &faces, 8, 1024.0, anchors[f], center, 300.0);
        assert!((0..3).all(|g| wanted.iter().any(|cell| cell.0 == g)));
        assert_eq!(got, wanted, "from face {f}");
    }
}

/// A face bent back on itself, a corner of it right over the opposite one: a level round the one has the cells round the
/// other too, which no walk from there comes to within the window. (By a patch folded over its own corner the floor's
/// bars were missing on the upper sheet: random_dives.rs's seed 1443, 31 December 2026)
#[test]
fn a_faces_other_fold_has_its_cells() {
    let positions: Vec<V3> = vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 0.01], [0.0, 1.0, 0.0]];
    let faces = vec![vec![0, 1, 2, 3]];
    let chart = Bilinear::new(&positions, &faces).unwrap();
    let mesh = Mesh::new(faces.clone(), vec![0.02], vec![1.5], vec![1.5]).unwrap();
    let flat = Chart::Flat(&chart);
    let search = Search {
        middle: vec![[0.25, 0.25, 0.0025]],
        radius: vec![0.8],
        order: 0,
        patches: None,
        far: Default::default(),
        bent: Default::default(),
    };
    let (m, n) = (1024, 16384);
    let world = World::new(IBig::from(n), 1.0, 0, IBig::ZERO, IBig::ZERO);
    // (both corners a hundredth of a side off)
    let (center, window) = ([50.0, 50.0, 80.0], 400.0);
    let level = IBig::from(m);
    let ask = Ask {
        m: &level,
        scale: 16.0,
        center,
        window,
        cap: 1024,
        start: (0, IBig::from(3), IBig::from(3)),
        others: Some(&search),
        seen: None,
    };
    let found = cells(&mesh, &flat, &world, &ask).unwrap();
    assert_eq!(found.roots.len(), 1, "a root a face");
    let root = [&found.roots[0].i, &found.roots[0].j].map(|x| i64::try_from(x).unwrap());
    let mut got: Vec<(i64, i64, i64)> = found.coef.iter().map(|c| (0, root[0] + c[0], root[1] + c[1])).collect();
    got.sort();
    let wanted = brute_force(&positions, &faces, m, n as f64, [0.0; 3], center, window);
    let half = m as i64 / 2;
    assert!(wanted.iter().any(|c| c.1 < half) && wanted.iter().any(|c| c.1 > half), "{wanted:?}");
    assert_eq!(got, wanted);
}

/// Where two parts of a mesh cross, a deep level's cells are on both: the other part's point nearest the drone is found
/// exactly however deep the world, a level drawn with no build has its lattice there, and a build its cells. Nothing past
/// 2^40 cells across a face was looked for on another part, and the patches were on the drone's alone (25 December 2026)
#[test]
fn where_two_parts_cross_both_have_cells_however_deep() {
    // The unit cube and another a third of the way along x and y and half a side up: its side x = `across` goes through the
    // first one's top
    let across = 1.0 / 3.0;
    let (mut positions, mut faces) = cube();
    positions.extend(cube().0.iter().map(|p| [p[0] + across, p[1] + 0.25, p[2] + 0.5]));
    faces.extend(cube().1.iter().map(|f| f.iter().map(|v| v + 8).collect::<Vec<_>>()));
    let chart = Bilinear::new(&positions, &faces).unwrap();
    let mesh = Mesh::new(faces.clone(), vec![1.0; 12], vec![1.0; 12], vec![0.0; 12]).unwrap();
    let flat = Chart::Flat(&chart);
    let middle =
        faces.iter().map(|f| [0, 1, 2].map(|k| f.iter().map(|&v| positions[v][k]).sum::<f64>() / 4.0)).collect();
    let search = Search {
        middle,
        radius: vec![0.5f64.sqrt(); 12],
        order: 0,
        patches: None,
        far: Default::default(),
        bent: Default::default(),
    };
    // The first cube's top, and the second one's side
    let on = |f: usize, k: usize, x: f64| faces[f].iter().all(|&v| positions[v][k] == x);
    let top = (0..6).find(|&f| on(f, 2, 1.0)).unwrap();
    let side = (6..12).find(|&f| on(f, 0, across)).unwrap();
    let [corner, along_u, along_v] = [0, 1, 3].map(|c| positions[faces[top][c]]);
    for halvings in [6, 20, 39, 60, 90, 200, 1100] {
        // The world's anchor on the top within a cell of the side (a third of the way, in whole cells)
        let n = IBig::ONE << halvings;
        let place = [across, 0.5].map(|x| float_rational(x).unwrap() * RBig::from(n.clone()));
        let way = |to: V3| {
            let axis = (0..2).find(|&k| to[k] != corner[k]).unwrap();
            let x = if to[axis] > corner[axis] { place[axis].clone() } else { RBig::from(n.clone()) - &place[axis] };
            x.floor()
        };
        let world = World::new(n.clone(), 1.0, top, way(along_u), way(along_v));
        let anchor = world.offset(&flat, side, &IBig::ZERO, &IBig::ZERO).unwrap();
        let off = anchor[0].abs();
        assert!(off <= 1.0 && anchor[0].is_finite(), "{halvings} halvings: the side is {off} cells from the anchor");
        // A drone 3 cells over the top, 5 from the side
        let p = [anchor[0] - 5.0, 0.0, 3.0];
        let under = below(&mesh, &flat, &search, &world, p, None).unwrap();
        assert_eq!(under.face, top);
        let foot = under.foot;
        let there = |reach: f64| elsewhere(&mesh, &flat, &search, &world, foot, reach, top).unwrap();
        assert!(there(4.0).is_empty(), "{halvings} halvings: 5 cells off, within 4");
        let found = there(8.0);
        assert_eq!(found.len(), 1, "{halvings} halvings");
        let at = &found[0].at;
        assert_eq!(at.face, side);
        assert!((found[0].off - 5.0).abs() < 1e-6, "{halvings} halvings: {} off for 5", found[0].off);
        let apart = [0, 1, 2].map(|k| at.foot[k] - [anchor[0], foot[1], foot[2]][k]);
        assert!(apart.iter().all(|x| x.abs() < 1e-6), "{halvings} halvings: {apart:?} from the point nearest");
        // The levels' lattices on the side: each one's point nearest there on its plane, and a lattice point of it
        let levels = halvings as i64;
        let grounds = grounds(&mesh, &flat, &world, levels, 2, at, 100.0).unwrap();
        assert_eq!(grounds[0].face, side);
        for d in (levels - 5).max(0)..=levels + 3 {
            let lattice = grounds[0].level(d);
            assert!((lattice.origin[0] - anchor[0]).abs() < 1e-6, "{halvings} halvings, level {d}: {lattice:?}");
            assert!(lattice.foot.iter().all(|x| x.abs() <= 0.5 + 1e-9));
        }
        // ... and a build's cells start there
        let m = IBig::ONE << (halvings - 1);
        let (f, i, j) = found[0].on_level(&mesh, &world, &m).unwrap();
        let start = world.offset_at(&flat, f, &i, &j, &m).unwrap();
        assert!(f == side && [0, 1, 2].iter().all(|&k| (start[k] - at.foot[k]).abs() <= 1.0 + 1e-6), "{start:?}");
    }
}
