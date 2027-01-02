//! A 3D frames level near the top of a smooth map (sub_pieces::build) looks through the corners near the drone, not
//! through most of the map's, and is the level it was but for how far out it goes. In the user's headset flight of 1
//! January 2027 over the smooth Darb torus each build there took 0.6 to 1 s, and the drone turning back in was past where
//! each was for: a face's greatest stretch, which told how far to look, is 5 times what it has nearly everywhere. (That
//! the frames stay with the drone: the game's tests/frames_turning_in.gd.)

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use eternal_tide_engine::below::World;
use eternal_tide_engine::layout::Solids;
use eternal_tide_engine::levels::{Here, Levels, Map};
use eternal_tide_engine::sub_pieces::{self, Built, LOOK_NEAR};
use std::collections::HashMap;
use std::sync::atomic::Ordering::Relaxed;
use sub_map::{float, lattice_of, read, sub_map};

/// How far the headset has a level's frames go (cells)
const REACH: f64 = 9.8;
/// The corners a level may look through for each one it keeps (1 to 15 here; up to 99 before)
const LOOKED: usize = 20;

/// How far a point is from the drone's foot, which is the world's anchor here (map units)
fn away(p: [f64; 3]) -> f64 {
    (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()
}

/// A level's corners by what places each exactly: where each is, and how big its post is, if it has one
fn corners(built: &Built) -> HashMap<(i64, [i64; 4]), ([f64; 3], Option<f64>)> {
    let near = &built.laid.near;
    let key = |r: usize| (near.copy_face[r], near.copy_rel[r]);
    let mut out: HashMap<_, _> = (0..near.places.len()).map(|r| (key(r), (near.places[r], None))).collect();
    for (n, &r) in built.laid.inner.iter().enumerate() {
        out.get_mut(&key(r)).unwrap().1 = Some(built.pieces.sizes[n]);
    }
    out
}

#[test]
fn a_level_near_the_top_of_a_smooth_map_looks_through_the_corners_near_the_drone() {
    let (mut before, mut now) = (0, 0);
    for (file, name) in
        [("sub_pieces_smooth_darb.json", "darb_torus_smooth"), ("sub_pieces_smooth.json", "monkey_penrose")]
    {
        let data = read(file);
        let solids = &data["maps"][name]["solids"];
        let solids = Solids {
            vertex_top: float(&solids["vertex_top"]),
            vertex_low: float(&solids["vertex_low"]),
            vertex_plan: float(&solids["vertex_plan"]),
            edge_top: float(&solids["edge_top"]),
            meet: float(&solids["meet"]),
        };
        let mut map = sub_map(name);
        map.smooth.as_mut().unwrap().chart.vertex_fix = true; // (the game's own smooth maps)
        let (chart, lattice) = (map.chart(), lattice_of(&map));
        let of = Map {
            rule: map.rule,
            mesh: &map.mesh,
            chart: &chart,
            search: &map.search,
            faces: &map.faces,
            corner_edges: &map.corner_edges,
            overbuilt: float(&data["overbuilt"]),
        };
        // Faces all over the map, and those whose greatest stretch is the most
        let count = map.faces.len();
        let mut faces: Vec<usize> = (0..count).collect();
        faces.sort_by(|&f, &g| map.faces.frames.sigma_hi[g].total_cmp(&map.faces.frames.sigma_hi[f]));
        faces.truncate(3);
        faces.extend((0..5).map(|k| k * count / 5));
        for (levels, d) in [(0, 1), (0, 2), (3, 2), (30, 11)] {
            for &f in &faces {
                let what = format!("{name}, face {f}, {levels} levels down, level {d}");
                let cells = 1u64 << levels;
                let text = match levels {
                    0 => format!("0 0 {:x} 0 0", sub_map::ints(&map.data["faces"][f])[0]),
                    _ => format!("{levels} 2 {f:x} {:x} {:x}", cells / 3 + 1, cells / 5 + 1),
                };
                let (_, world) = World::from_text(&text, map.rho, 2, &map.mesh).unwrap();
                let here = Here { text: &text, world: &world, levels };
                let edge = map.asked(|| chart.edge_size(world.face)).unwrap();
                let cell = sub_pieces::cell_size(map.rule, map.rho, edge, levels, d);
                let side = sub_pieces::tile_side(&of.faces.frames, world.face, cell);
                let store = Levels::default();
                let build = |near: bool| -> Built {
                    LOOK_NEAR.store(near, Relaxed);
                    let foot = [0.0; 3];
                    let made = || {
                        sub_pieces::build(
                            &of, &lattice, &store, &here, &solids, true, true, d, foot, REACH, cell, side, 0.0,
                        )
                    };
                    map.asked_ahead(made).unwrap()
                };
                let (wide, near) = (build(false), build(true));
                assert_eq!(wide.corner, near.corner, "{what}: the corner it's built round");
                let (looked, kept) = (near.laid.near.places.len(), near.laid.inner.len());
                assert!(looked < LOOKED * kept, "{what}: {looked} corners looked through for {kept}");
                (before, now) = (before + wide.laid.near.places.len(), now + looked);

                // Every corner it had that's within as far as it looks now is there still, in the same place, and its
                // post as big: what's different is how far out the level goes
                let (a, b) = (corners(&wide), corners(&near));
                for (key, (place, size)) in a.iter().filter(|(_, (place, _))| away(*place) < near.laid.near.within) {
                    let (now, now_size) = b.get(key).unwrap_or_else(|| panic!("{what}: a corner gone, {key:?}"));
                    let off = away([0, 1, 2].map(|k| place[k] - now[k]));
                    assert!(off <= 1e-9 * (side + away(*place)), "{what}: the corner {key:?} {off} off");
                    if let (Some(size), Some(now)) = (size, now_size) {
                        assert!((size - now).abs() <= 1e-9 * size, "{what}: a post {now} big for {size}");
                    }
                }
            }
        }
    }
    assert!(2 * now < before, "{now} corners looked through for {before}");
}
