//! A map of its own faces, some of them hundreds of times smaller than others: a ball standing over a wide ground, in one
//! mesh. What a level holds and what a build asks is told by the cells where the drone is, and over the ground each of the
//! ball's faces has as many cells as the ground's one (the review of 27 December 2026).

mod common;

use common::{Mesh, cells, made};
use eternal_return_engine::below::{Below, Others, World, below};
use eternal_return_engine::ground::grounds;
use std::cell::Cell;

/// A ground `wide` across in one face, and over its middle a ball of quads half a unit in radius, `sides` round and half
/// as many from top to bottom less the two at its poles, left open: its surface wavy, a share `waves` of that in and out
fn ball_on_ground(wide: f64, sides: usize, waves: f64) -> Mesh {
    let (w, rows, radius) = (wide / 2.0, sides / 2 - 1, 0.5);
    let mut points = vec![[-w, -w, 0.0], [w, -w, 0.0], [w, w, 0.0], [-w, w, 0.0]];
    for (row, side) in (0..rows).flat_map(|row| (0..sides).map(move |side| (row, side))) {
        let down = std::f64::consts::PI * (row + 1) as f64 / (rows + 1) as f64;
        let round = std::f64::consts::TAU * side as f64 / sides as f64;
        let radius = radius * (1.0 + waves * (5.0 * round).sin() * (6.0 * down).sin());
        points.push([radius * down.sin() * round.cos(), radius * down.sin() * round.sin(), 0.75 - radius * down.cos()]);
    }
    let at = |row: usize, side: usize| 4 + row * sides + side % sides;
    let ball = (0..rows - 1).flat_map(|row| (0..sides).map(move |side| (row, side)));
    let ball = ball.map(|(row, side)| vec![at(row, side), at(row, side + 1), at(row + 1, side + 1), at(row + 1, side)]);
    (points, std::iter::once(vec![0, 1, 2, 3]).chain(ball).collect())
}

/// The game's search for what else of a map is near the drone goes through the ball's faces a few times for each place it
/// finds, not once for each it lets go: over the ground they're all within its levels' reach, and on a map of 2,000 such
/// faces a frame took 0.58 s
#[test]
fn small_faces_within_a_wide_reach_are_gone_through_a_few_times() {
    let map = made(cells(&ball_on_ground(10.0, 64, 0.3), "bilinear", "0 0 0 0 0", 2));
    let (chart, faces) = (map.chart(), map.mesh.len());
    let (levels, world) = World::from_text(&map.text, map.rho, map.k, &map.mesh).unwrap();
    // (from the ground's first corner: 2 beside the ball)
    let camera = [7.0, 5.0, 0.2];
    let found = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
    assert_eq!(found.face, 0);
    for (reach, least) in [(1.0, 1), (2.0, 2), (3.0, 5)] {
        // (as patches.rs asks: the faces round each place are come to with it)
        let round = |at: &Below| -> Vec<usize> {
            let found = map.asked(|| grounds(&map.mesh, &chart, &world, levels, map.k, at, reach)).unwrap();
            found.iter().map(|ground| ground.face).collect()
        };
        let (mut feet, asked) = (vec![round(&found)], Cell::new(0));
        let mut others = map.asked(|| Others::new(&map.mesh, &chart, &map.search, &world, found.foot, reach)).unwrap();
        while let Some(there) = map
            .asked(|| {
                others.next(&|face| {
                    asked.set(asked.get() + 1);
                    feet.iter().any(|foot| foot.contains(&face))
                })
            })
            .unwrap()
        {
            feet.push(round(&there.at));
        }
        let (feet, asked) = (feet.len(), asked.get());
        assert!(feet >= least, "within {reach}: {feet} places");
        assert!(asked < 10 * feet * faces, "within {reach}: {feet} places, {faces} faces, {asked} asked");
    }
}
