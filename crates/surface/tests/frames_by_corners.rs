//! A smooth rule map's 3D frames by a corner of three faces: the levels are chosen by how big their cells are where the
//! drone is, as pinched as the surface is there, and as far as a level says its cells reach its pieces go. Chosen by the
//! face's size alone, a far-off level's cells were a fraction of what it said, and it lacked half the pieces in its
//! window (24 December 2026).

mod common;

use common::{cells, cube, length, less, made};
use eternal_return_engine::below::{World, below};
use eternal_return_engine::levels::Levels;
use eternal_return_engine::mesh_giants::GiantShape;
use eternal_return_engine::own_reach::Seen;
use eternal_return_surface::frames::Ground;
use eternal_return_surface::frames_ground::{OnSurface, Wholes};
use eternal_return_surface::{Today, shape};
use serde_json::json;
use std::sync::Arc;

const HALVINGS: i64 = 24;
/// How far out a level is built (its cells)
const RADIUS: f64 = 8.0;

/// Over the smooth box, `height` map units up from a step off face 0's point (u, v) (of its side): what each level's
/// beams' mean length is of the cells the level is said to have, those of 2 to 100 heights
fn beams(u: i64, v: i64, height: f64) -> Vec<f64> {
    let mut data = cells(&cube(), "catmull_clark", "0 0 0 0 0", 2);
    data["rule"] = json!({"name": "penrose"});
    data["motif"] = json!({"style": "hankin54", "half_width": 0.03, "outline": 0.2});
    data["faces"] = json!({"rhomb_kind": [1, 1, 1, 1, 1, 1]});
    let beam = json!([{"on": "edge", "axes": "yz", "polygon": [[-0.05, 0.0], [0.05, 0.0], [0.05, 0.1], [-0.05, 0.1]]}]);
    data["frames"] = json!({"settings": {}, "pieces": beam});
    let map = Arc::new(made(data));
    let text = format!("{HALVINGS} 2 0 {:x} {:x}", u + 1, v + 1);
    let (levels, world) = World::from_text(&text, map.rho, 2, &map.mesh).unwrap();
    let up = {
        let side = 0.5f64.powi(HALVINGS as i32);
        let at = |k: i64| (k + 1) as f64 * side;
        map.asked(|| map.chart().normal(0, at(u).max(1e-6), at(v).max(1e-6))).unwrap().map(|x| x * height)
    };
    let below = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, up, None)).unwrap();
    let world = Arc::new(world);
    let today = Today { text, world: world.clone(), levels, below };
    let ground = OnSurface::new(&map, &Arc::new(Levels::default()), &Arc::new(Wholes::default()), &today, up, 0.0);
    let ground = ground.unwrap();
    let shape = Arc::new(GiantShape::of(&shape::pieces(&beam).unwrap()));
    let mut found = Vec::new();
    for level in (0..400).step_by(ground.step() as usize) {
        let cell = ground.sizes(&[level])[0];
        if !(2.0..100.0).contains(&(cell / ground.height())) {
            continue;
        }
        let pieces = ground.level(&shape, level, [0.0; 3], RADIUS, Seen::ALL)().unwrap();
        let near: Vec<f64> = (0..pieces.sizes.len())
            .filter(|&r| length(less(pieces.places[r], pieces.center.0)) * pieces.scale < 2.0 * cell)
            .map(|r| pieces.sizes[r] * pieces.scale)
            .collect();
        println!("level {level}: cells of {:.2} heights, {} beams by it", cell / ground.height(), near.len());
        found.push(near.iter().sum::<f64>() / near.len() as f64 / cell);
    }
    println!("{u} {v}, {height} up: {found:.3?}");
    found
}

#[test]
fn a_levels_cells_by_a_corner_of_three_faces_are_as_big_as_it_says() {
    let half = 1i64 << (HALVINGS - 1);
    for (u, v, height) in [(half, half, 5.0), (0, 0, 5.0), (0, 0, 500.0), (40_000, 20_000, 5.0)] {
        let found = beams(u, v, height);
        assert!(found.len() >= 3, "{} levels", found.len());
        for ratio in found {
            assert!((1.0..2.0).contains(&ratio), "{u} {v}, {height} up: beams {ratio} times the cells");
        }
    }
}
