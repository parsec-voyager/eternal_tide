//! Dives by a corner where many faces meet: what a smooth map's chart is asked for there is worked out ahead of the
//! drone (eternal_tide_surface::corner_ahead), none of it in a tick's own questions (the user's flight of 1 January 2027
//! over a sphere's pole, two ticks of 57 and 97 ms).

mod common;

use common::odd::ball;
use common::{V3, cells, made};
use dashu::integer::IBig;
use eternal_tide_engine::below::{Below, World, below};
use eternal_tide_engine::ground::grounds;
use eternal_tide_surface::corner_ahead::{CornerAhead, Over};
use eternal_tide_surface::{AskedTally, Surface, asked_tally, world_text};

const HEIGHT: f64 = 6.0;
const REACH: f64 = 400.0;

/// The world so many levels down whose anchor is so far off a pole of the sphere (a share of its face, each way), and a
/// drone over it
fn over(map: &Surface, levels: i64, off: f64) -> (World, V3) {
    let n = IBig::from(map.k).pow(levels as usize);
    let face = map.mesh.faces_at(0).next().unwrap();
    let corner = map.mesh.face_corners(face).iter().position(|x| *x == 0).unwrap();
    assert_eq!((corner, map.mesh.sides(face)), (0, 3));
    let i = IBig::from((off * 2f64.powi(40)) as i64) * &n >> 40;
    let (_, world) = World::from_text(&world_text(levels, &map.mesh.key(face, &i, &i, &n)), map.rho, map.k, &map.mesh)
        .expect("a world by the pole");
    (world, [0.7, 0.4, HEIGHT].map(|x| x * map.rho))
}

/// A tick's own questions there, and what they had to be given
fn tick(map: &Surface, levels: i64, off: f64) -> (Below, AskedTally) {
    let ((world, drone), chart) = (over(map, levels, off), map.chart());
    asked_tally();
    let found = map.asked(|| below(&map.mesh, &chart, &map.search, &world, drone, None)).expect("a point below");
    map.asked(|| grounds(&map.mesh, &chart, &world, levels, map.k, &found, REACH)).expect("the ground there");
    assert!(found.height > 0.5 * HEIGHT && found.height < 2.0 * HEIGHT, "{levels} down: {}", found.height);
    (found, asked_tally())
}

/// A dive from 20 levels down to 60, so far off the pole: how many of the corner's levels the ticks worked out
/// themselves, and how many pieces they were given, with what's ahead asked by another thread between them or not
fn dive(off: f64, ahead: bool) -> (u64, u64) {
    let map = made(cells(&ball(24), "catmull_clark", "0 0 0 0 0", 2)).framed_here();
    let (mut crowds, mut gives) = (0, 0);
    let mut corner = CornerAhead::default();
    for levels in 20..60 {
        let (below, tally) = tick(&map, levels, off);
        if levels > 20 {
            (crowds, gives) = (crowds + tally.crowds, gives + tally.gives);
        }
        if ahead {
            let (world, drone) = over(&map, levels, off);
            let over = Over { world: &world, levels, below: &below, drone, reach: REACH };
            std::thread::scope(|scope| {
                scope.spawn(|| while corner.ask(&map, &over) {});
            });
        }
    }
    (crowds, gives)
}

#[test]
fn what_a_dive_by_a_pole_asks_for_is_worked_out_ahead() {
    for off in [0.0, 0.0002, 0.003] {
        let ((crowds, gives), (own, own_gives)) = (dive(off, true), dive(off, false));
        eprintln!("{off} off the pole: {crowds} levels and {gives} pieces in the ticks, {own} and {own_gives} without");
        // (not every piece of a face: which of them is under the drone there is its place's rounding)
        assert!(10 * crowds <= own, "{off} off the pole: {crowds} of the corner's levels in the ticks, {own} without");
        assert!(4 * gives <= own_gives, "{off} off the pole: {gives} pieces in the ticks, {own_gives} without");
        assert!(own >= 30, "{off} off the pole: only {own} levels without");
    }
}
