//! The point below the drone looked for afresh (a map loaded, a jump: no last point to go on from) close by a corner of
//! three faces on the smooth Darb torus, where the surface's steps shrink to nothing: never further off than the
//! surface's own point the drone was put over. The search's floats stop a hair off such a corner, not on it, and only
//! the one face was looked at: 1 try in 200 had the ground up to a thousand times too far down, from 10 halvings to
//! 32 (24 December 2026). From the last point, as in a flight, it was right.

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use dashu::integer::IBig;
use eternal_return_engine::below::{World, below};
use std::collections::BTreeMap;

/// How many places are tried
const PLACES: usize = 1500;

#[test]
fn by_a_corner_of_three_faces_the_first_ground_point_is_the_nearest() {
    let mut map = sub_map::sub_map("darb_torus_smooth");
    map.smooth.as_mut().unwrap().chart.vertex_fix = true;
    let chart = map.chart();
    let mut round = BTreeMap::new();
    for f in 0..map.mesh.len() {
        for &corner in map.mesh.face_corners(f) {
            *round.entry(corner).or_insert(0) += 1;
        }
    }
    let corners: Vec<(usize, usize)> = (0..map.mesh.len())
        .flat_map(|f| map.mesh.face_corners(f).iter().enumerate().map(move |(k, &corner)| (f, k, corner)))
        .filter(|(_, _, corner)| round[corner] == 3)
        .map(|(f, k, _)| (f, k))
        .collect();
    let mut seed = 88_172_645_463_325_252u64;
    let mut rolled = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut wrong = Vec::new();
    for _ in 0..PLACES {
        let (face, k) = corners[(rolled() * corners.len() as f64) as usize];
        let halvings = 10 + (rolled() * 23.0) as usize;
        let off = 10f64.powf(-1.0 - 5.0 * rolled());
        let t = rolled();
        let (u, v) = match k {
            0 => (off * (1.0 - t), off * t),
            1 => (1.0 - off, off * t),
            _ => (off * t, 1.0 - off),
        };
        let steps = |x: f64| ((IBig::from((x * 60f64.exp2()) as i64) << halvings) + (IBig::ONE << 59usize)) >> 60usize;
        let world = World::new(IBig::ONE << halvings, map.rho, face, steps(u), steps(v));
        // Two to eight units over the place, and up to as much to the side
        let normal = map.asked(|| chart.normals(&[face as i64], &[u], &[v])).unwrap()[0];
        let height = 2.0 + 6.0 * rolled();
        let side = height * [0.05, 0.3, 1.0][(rolled() * 3.0) as usize];
        let camera = normal.map(|x| x * height + (2.0 * rolled() - 1.0) * side);
        let far = camera[0].hypot(camera[1]).hypot(camera[2]);
        let found = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
        if found.height.abs() > far * 1.001 + 1e-3 {
            wrong.push(format!(
                "{off:.1e} off corner {k} of face {face}, {halvings} halvings: the ground {:.3e} below, the place {far:.3}",
                found.height
            ));
        }
    }
    assert!(wrong.is_empty(), "{} of {PLACES} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
