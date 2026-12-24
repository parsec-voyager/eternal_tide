//! A smooth map's tiles by its corners of few faces, beside the size the levels are chosen by (tick::surface_tile() on
//! a mesh told it's a subdivision's): the surface's own steps there, by the chart. By a corner of three faces they
//! shrink as the way to it, and levels chosen by the face's sides alone held thousands of times the tiles they're for
//! in view (the game froze there, 23 December 2026).

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use dashu::integer::IBig;
use eternal_return_engine::tick::{Pinched, Shrink, Under, pinch, surface_tile};
use sub_map::{SubMap, sub_map};

/// How long a step is at (u, v) of a face (the mesh's units a face's side: the root of how much area a square step has)
fn step(map: &SubMap, face: usize, u: f64, v: f64) -> f64 {
    let chart = map.chart();
    let found = map.asked(|| chart.derivatives(&[face as i64], &[u], &[v])).unwrap();
    let (a, b) = (&found[0], &found[1]);
    let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().sqrt()
}

/// The point (i, j) of 2^40 steps a face's side, as a tick has it, `height` over the surface (of the world's units)
fn at<R>(face: usize, place: &(IBig, IBig), height: f64, then: impl Fn(&IBig, &Under) -> R) -> R {
    let n = IBig::ONE << 40;
    then(&n, &Under { face, base: (&place.0, &place.1), d: [0.0; 2], height, foot: [0.0; 3] })
}

fn place(u: f64, v: f64) -> (IBig, IBig) {
    let of = |x: f64| IBig::from((x * 40f64.exp2()).round() as i64);
    (of(u), of(v))
}

/// By every corner of `faces` faces, from 0.3 of a side to a ten-thousandth off: the surface's steps over those the
/// levels' tiles are taken for, beside that ratio at the face's middle: the least and the most
fn beside(map: &SubMap, faces: usize) -> (f64, f64) {
    let shrink = Shrink::Rule(map.rule);
    let taken = |face: usize, u: f64, v: f64| {
        at(face, &place(u, v), 0.0, |n, under| {
            surface_tile(&map.mesh, &map.corner_edges, n, 40, 1.0, under, &shrink, 40)
        })
    };
    let (mut least, mut most, mut corners) = (f64::INFINITY, 0.0f64, 0);
    for f in 0..map.mesh.len() {
        let sides = map.mesh.sides(f);
        for k in (0..sides).filter(|&k| map.mesh.corner_faces(f, k) == faces) {
            corners += 1;
            let mid = 1.0 / if sides == 3 { 3.0 } else { 2.0 };
            let ordinary = step(map, f, mid, mid) / taken(f, mid, mid);
            for off in [0.3, 0.1, 0.03, 1e-2, 1e-3, 1e-4] {
                for t in [0.25, 0.5, 0.75] {
                    let (p, q) = (off * (1.0 - t), off * t);
                    let (u, v) = match (sides, k) {
                        (_, 0) => (p, q),
                        (3, 1) => (1.0 - off, p),
                        (3, _) => (q, 1.0 - off),
                        (_, 1) => (1.0 - p, q),
                        (_, 2) => (1.0 - p, 1.0 - q),
                        _ => (p, 1.0 - q),
                    };
                    let ratio = step(map, f, u, v) / taken(f, u, v) / ordinary;
                    (least, most) = (least.min(ratio), most.max(ratio));
                }
            }
        }
    }
    println!("{faces} faces, {corners} corners: {least:.3} to {most:.3}");
    assert!(corners > 0, "no corner of {faces} faces");
    (least, most)
}

#[test]
fn a_tile_by_a_corner_of_few_faces_is_the_size_its_level_is_chosen_by() {
    for (name, few, [least, most]) in
        [("darb_torus_smooth", vec![3, 4, 5, 6], [0.5, 1.6]), ("monkey_penrose", vec![3, 4], [0.5, 2.2])]
    {
        println!("{name}");
        let mut map = sub_map(name);
        // (told by the faces' sides alone, as on a map that isn't a subdivision's)
        assert!(beside(&map, 3).0 < 0.1);
        map.mesh.subdivided();
        for &faces in &few {
            let found = beside(&map, faces);
            assert!(found.0 > least && found.1 < most, "{name}, {faces} faces: {found:?}");
        }
    }
}

#[test]
fn from_up_high_a_corner_is_as_wide_as_whats_in_view() {
    let mut map = sub_map("darb_torus_smooth");
    let corner = |map: &SubMap, faces: usize| {
        let mut all = (0..map.mesh.len()).flat_map(|f| (0..map.mesh.sides(f)).map(move |k| (f, k)));
        all.find(|&(f, k)| k == 0 && map.mesh.corner_faces(f, k) == faces).expect("such a corner")
    };
    let pinched = |map: &SubMap, face: usize, off: f64, height: f64| {
        let shrink = Shrink::Rule(map.rule);
        let edge = map.corner_edges[map.mesh.face_corners(face)[0]];
        // (its height a share of a side: a world's units are 2^40 of the mesh's)
        at(face, &place(off / 2.0, off / 2.0), height * edge * 40f64.exp2(), |n, under| {
            pinch(&map.mesh, &map.corner_edges, n, 40, under, &shrink, 0.0)
        })
    };
    let (three, six) = (corner(&map, 3).0, corner(&map, 6).0);
    assert_eq!(pinched(&map, three, 1e-3, 0.0), 1.0, "a mesh not told it's a subdivision's");
    map.mesh.subdivided();
    let near = |a: f64, b: f64| (a / b - 1.0).abs() < 1e-3;
    // Right over a corner of three faces, a step as long as the way to it: a hundredth of the way, a hundredth as long;
    // and from h up, as long as one h away is, on the surface
    assert!(near(pinched(&map, three, 1e-3, 0.0), 100.0 * pinched(&map, three, 1e-5, 0.0)));
    for height in [1e-6, 1e-4, 1e-2] {
        let over = pinched(&map, three, 0.0, height);
        assert!(near(over, pinched(&map, three, 0.35 * over, 0.0)), "{height} up: {over}");
        assert!(near(over, (2.0 * height / 0.35f64).sqrt()), "{height} up: {over}");
    }
    assert_eq!(pinched(&map, three, 0.0, 1.0), 1.0);
    // By a regular corner a step is as long as anywhere
    assert_eq!(pinched(&map, six, 1e-5, 0.0), 1.0);
}

/// Right over a corner a level further down is the same picture smaller, so tiles are as much smaller again for each
/// halving at any depth. (Told by floats the way to the corner stopped at 1e-300 of a side: from 1,000 halvings down
/// levels were chosen too fine, a thousand times and more at 1,020 by three faces. 24 December 2026)
#[test]
fn a_corner_pinches_as_much_a_halving_however_deep() {
    for (name, few) in [("darb_torus_smooth", vec![3, 4, 5]), ("monkey_penrose", vec![3])] {
        let mut map = sub_map(name);
        map.mesh.subdivided();
        for faces in few {
            let mut all = (0..map.mesh.len()).flat_map(|f| (0..map.mesh.sides(f)).map(move |k| (f, k)));
            let (face, _) = all.find(|&(f, k)| k == 0 && map.mesh.corner_faces(f, k) == faces).expect("such a corner");
            let edge = map.corner_edges[map.mesh.face_corners(face)[0]];
            let power = map.mesh.corner_power(face, 0).unwrap();
            // The floor's tiles and the frames' cells (one of ten heights) beside the face's own, log2, `off` halvings
            // of a side off the corner (or right over it)
            let told = |halvings: usize, off: Option<usize>| {
                let n = IBig::ONE << halvings;
                let step = off.map_or(IBig::ZERO, |off| IBig::ONE << (halvings - off));
                let under =
                    Under { face, base: (&step, &IBig::ZERO), d: [0.0; 2], height: 10.0 * edge, foot: [0.0; 3] };
                let shrink = Shrink::Rule(map.rule);
                let floor = pinch(&map.mesh, &map.corner_edges, &n, halvings as i64, &under, &shrink, 0.0);
                let frames = Pinched::at(&map.mesh, &map.corner_edges, &n, halvings as i64, 1.0, &under);
                [floor, frames.size(&map.mesh, 100.0 * edge) / (100.0 * edge)].map(f64::log2)
            };
            let first = told(100, None);
            for halvings in [900, 1000, 1010, 1100, 1500, 1900] {
                // Right over it tiles are as pinched as the surface is as far from the corner as the drone is
                let by = -((halvings - 100) as f64) * power / (1.0 + power);
                for (now, then) in told(halvings, None).into_iter().zip(first) {
                    assert!((now - then - by).abs() < 0.01, "{name}, {faces} faces, {halvings} halvings: {now} {then}");
                }
                // Off it, too near for a float to tell, as the way to it to the corner's power
                let off = |halvings: usize| (halvings as f64 * 0.9 / (1.0 + power)) as usize;
                let by = -((off(halvings) - off(400)) as f64) * power;
                for (now, then) in told(halvings, Some(off(halvings))).into_iter().zip(told(400, Some(off(400)))) {
                    assert!((now - then - by).abs() < 0.01, "{name}, {faces} faces, {halvings} halvings: {now} {then}");
                }
            }
        }
    }
}
