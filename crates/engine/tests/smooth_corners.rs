//! A smooth map's surface right by its extraordinary corners, the same however close: a corner's surface is the same
//! picture smaller at each halving toward it, so what's laid out by its derivatives a hundred-billionth of a face off is
//! as right as a tenth of one off. The derivatives the cells maps' ground, the rule maps' rungs and the centers are laid
//! out by (`ground::ground`, `Chart::derivatives_at`), against exact points of the surface about the place.

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::below::{Below, World};
use eternal_return_engine::chart::{Chart, V3};
use eternal_return_engine::ground::ground;
use eternal_return_engine::mesh_giants::{Here, stretch_under};
use eternal_return_engine::numbers::quotient;
use eternal_return_engine::smooth::{Need, Stop};
use std::collections::BTreeMap;
use sub_map::{SubMap, sub_map};

fn norm(a: V3) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}

/// One corner of a face for each number of faces round a corner that `numbers` names: the number, the face, which of
/// its corners
fn corners(map: &SubMap, numbers: &[usize]) -> Vec<(usize, usize, usize)> {
    let mut round = BTreeMap::new();
    for f in 0..map.mesh.len() {
        for &corner in map.mesh.face_corners(f) {
            *round.entry(corner).or_insert(0usize) += 1;
        }
    }
    let of = |sides: usize| {
        (0..map.mesh.len())
            .flat_map(|f| map.mesh.face_corners(f).iter().enumerate().map(move |(k, c)| (f, k, *c)))
            .find(|(_, _, c)| round[c] == sides)
            .map(|(f, k, _)| (sides, f, k))
    };
    numbers.iter().map(|&sides| of(sides).unwrap_or_else(|| panic!("no corner of {sides} faces"))).collect()
}

/// A place 2^-near of a side from a face's corner k, on the lattice of 2^levels cells across it, and off both its sides
fn place_by(map: &SubMap, f: usize, k: usize, near: usize, levels: usize) -> (IBig, IBig) {
    let n = IBig::ONE << levels;
    let part = |eighths: i64| (IBig::from(eighths) << (levels - near)) / IBig::from(8);
    let (p, q) = (part(3), part(5));
    match (map.mesh.sides(f), k) {
        (_, 0) => (p, q),
        (3, 1) => (n - part(8), p),
        (3, _) => (q, n - part(8)),
        (_, 1) => (n - p, q),
        (_, 2) => (n.clone() - p, n - q),
        _ => (p, n - q),
    }
}

/// How far (a, b) steps of 1 / n along a face's parameters are from its point (i, j) of n, by exact points: units of the
/// mesh over n
fn stepped(map: &SubMap, chart: &Chart, f: usize, at: (&IBig, &IBig), n: &IBig, (a, b): (i64, i64)) -> V3 {
    let Chart::Smooth(smooth) = chart else { panic!("a flat map") };
    let to = |i: IBig, j: IBig| {
        let (u, v) = (RBig::from(i) / RBig::from(n.clone()), RBig::from(j) / RBig::from(n.clone()));
        map.asked(|| smooth.exact_point::<RBig>(f, &u, &v)).unwrap()
    };
    let (from, to) = (to(at.0.clone(), at.1.clone()), to(at.0 + IBig::from(a), at.1 + IBig::from(b)));
    [0, 1, 2].map(|k| {
        let gap = (&to[k] - &from[k]) * RBig::from(n.clone());
        quotient(gap.numerator(), &IBig::from(gap.denominator().clone()))
    })
}

fn below_at(face: usize, i: &IBig, j: &IBig) -> Below {
    let base = (i.clone(), j.clone());
    Below { face, base, d: [0.0; 2], base_offset: [0.0; 3], foot: [0.0; 3], normal: None, height: 1.0 }
}

/// How near the corners, in halvings of a side: just over where a float's derivatives are left for the exact ones, just
/// under it, and far on, where the floats' are all rounding
const NEAR: [usize; 6] = [4, 17, 21, 40, 90, 300];

fn by_the_corners_of(name: &str, numbers: &[usize]) {
    let map = sub_map(name);
    let chart = map.chart();
    for (sides, f, k) in corners(&map, numbers) {
        for near in NEAR {
            // (a step 1/64 of the way to the corner)
            let levels = near + 6;
            let (i, j) = place_by(&map, f, k, near, levels);
            let n = IBig::ONE << levels;
            let world = World::new(n.clone(), map.rho, f, i.clone(), j.clone());
            let below = below_at(f, &i, &j);
            let what = format!("{name}, 2^-{near} of a side off a corner of {sides} faces");

            let g = map.asked(|| ground(&map.mesh, &chart, &world, levels as i64, 2, &below)).unwrap();
            let [u, v] = [&i, &j].map(|x| RBig::from(x.clone()) / RBig::from(n.clone()));
            let step = RBig::ONE / RBig::from(n.clone());
            let found = map.asked(|| chart.derivatives_at(f, (&u, &v), &step)).unwrap();
            let inv = quotient(&IBig::ONE, &n);
            for way in [(3, 0), (0, 3), (-2, 3), (3, -2), (-3, -1)] {
                let (a, b) = (way.0 as f64, way.1 as f64);
                let want = stepped(&map, &chart, f, (&i, &j), &n, way);
                let bent = [a * a / 2.0, a * b, b * b / 2.0];
                let by = |eu: V3, ev: V3, curve: [V3; 3]| {
                    let got =
                        [0, 1, 2].map(|x| a * eu[x] + b * ev[x] + (0..3).map(|c| bent[c] * curve[c][x]).sum::<f64>());
                    norm([0, 1, 2].map(|x| got[x] - want[x])) / norm(want)
                };
                // (three steps are a twentieth of the way to the corner: the third order left out is some 1 in 1,000)
                let per = |x: f64| x / map.rho;
                let laid = by(g.eu.map(per), g.ev.map(per), g.curve.map(|c| c.map(per)));
                assert!(laid < 4e-3, "{what}: the ground's {way:?} steps are {laid} of themselves off");
                let v3 = |w: usize, by: f64| [0, 1, 2].map(|x| by * found[w][x]);
                let told = by(v3(0, 1.0), v3(1, 1.0), [2, 3, 4].map(|w| v3(w, inv)));
                assert!(told < 4e-3, "{what}: the derivatives' {way:?} steps are {told} of themselves off");
            }
        }
    }
}

#[test]
fn the_smooth_darb_toruss_corners_are_the_same_however_close() {
    by_the_corners_of("darb_torus_smooth", &[3, 4, 5, 8, 14]);
}

#[test]
fn the_smooth_monkeys_corners_are_the_same_however_close() {
    by_the_corners_of("monkey_penrose", &[3, 5]);
}

/// A thousand halvings from a corner of three faces a cell is some 2^-1,000 of its parameters' step across: how much the
/// surface stretches there is still told (its square is no float), or no giant level would be laid out by the corner
#[test]
fn a_corner_of_three_faces_has_its_stretch_a_thousand_halvings_off() {
    let map = sub_map("darb_torus_smooth");
    let chart = map.chart();
    let (_, f, k) = corners(&map, &[3])[0];
    let told = |near: usize| {
        let levels = near + 6;
        let (i, j) = place_by(&map, f, k, near, levels);
        let world = World::new(IBig::ONE << levels, map.rho, f, i.clone(), j.clone());
        let below = below_at(f, &i, &j);
        let (levels, camera) = (levels as i64, [0.0, 0.0, 1.0]);
        let here = Here {
            mesh: &map.mesh,
            chart: &chart,
            search: None,
            world: &world,
            levels,
            k: 2,
            below: &below,
            camera,
            h: 1.0,
            view: 50.0,
        };
        map.asked(|| stretch_under(&here)).unwrap().unwrap_or_else(|| panic!("no stretch 2^-{near} of a side off"))
    };
    let (near, far) = (told(90), told(990));
    for (a, b) in [(near.0, far.0), (near.1, far.1)] {
        // (it goes as the way to the corner: a corner of three's is as smooth as it shrinks)
        let ratio = (b / a).log2();
        assert!((ratio + 900.0).abs() < 1e-6, "900 halvings nearer the stretch is 2^{ratio} of what it was");
    }
}

/// Right at a corner, for a level of few cells a side, the slopes are taken in floats (`Smooth::orders()`): the same as
/// the exact ones, and with none of the face's exact pieces asked for. The smooth Darb torus's coarsest level has the
/// roots of all its 334 faces there, and with their exact pieces cut in the tick it came in that tick was 57 to 109 ms
/// (25 December 2026)
fn few_cells_by_the_corners_of(name: &str, numbers: &[usize]) {
    let map = sub_map(name);
    let Chart::Smooth(smooth) = map.chart() else { panic!("{name}: a flat map") };
    let mut exact = 0;
    for (sides, f, k) in corners(&map, numbers) {
        let (cu, cv) = match (map.mesh.sides(f), k) {
            (_, 0) => (0, 0),
            (_, 1) => (1, 0),
            (3, _) | (_, 3) => (0, 1),
            _ => (1, 1),
        };
        for cells in [1i64, 2, 3, 7, 32, 64, 65, 4096] {
            let what = format!("{name}, a corner of {sides} faces, {cells} cells a side");
            let (u, v, step) = (RBig::from(cu), RBig::from(cv), RBig::ONE / RBig::from(cells));
            let mut nodes = 0;
            let found = map.asked(|| {
                let found = smooth.orders(f, &u, &v, &step);
                nodes += matches!(found, Err(Stop::Need(Need::Node(..)))) as usize;
                found
            });
            let found = found.unwrap();
            if cells <= 64 {
                assert_eq!(nodes, 0, "{what}: exact pieces asked for");
            }
            exact += nodes;
            let (i, j, m) = (IBig::from(cu * cells), IBig::from(cv * cells), IBig::from(cells));
            let (a, b, _) = map.asked(|| smooth.frame(f, &i, &j, &m)).unwrap();
            for (got, want) in found.first.into_iter().zip([a, b]) {
                let off = norm([0, 1, 2].map(|x| got[x] - want[x])) / norm(want);
                assert!(off < 1e-6, "{what}: {got:?} is {off:e} of itself off the exact {want:?}");
            }
            assert!(found.second == [[0.0; 3]; 3] && found.third.iter().flatten().all(|x| x.is_infinite()), "{what}");
        }
    }
    assert!(exact > 0, "{name}: no exact pieces asked for where there are more cells either");
}

#[test]
fn a_level_of_few_cells_asks_for_no_exact_pieces_at_a_corner() {
    few_cells_by_the_corners_of("darb_torus_smooth", &[3, 5, 8, 14]);
    few_cells_by_the_corners_of("monkey_penrose", &[3, 5]);
}
