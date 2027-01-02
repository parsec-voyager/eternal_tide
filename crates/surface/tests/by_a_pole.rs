//! Dives by a corner where many faces meet: what a smooth map's chart is asked for there is worked out ahead of the
//! drone (eternal_tide_surface::corner_ahead), none of it in a tick's own questions (the user's flight of 1 January 2027
//! over a sphere's pole, two ticks of 57 and 97 ms).

mod common;

use common::odd::ball;
use common::{V3, cells, cube, length, made};
use dashu::integer::IBig;
use eternal_tide_engine::below::{Below, World, below};
use eternal_tide_engine::closest::nearest_on_triangle;
use eternal_tide_engine::ground::grounds;
use eternal_tide_engine::numbers::quotient;
use eternal_tide_surface::corner_ahead::{CornerAhead, Over};
use eternal_tide_surface::{AskedTally, Surface, asked_tally, world_text};
use std::ops::Range;

const HEIGHT: f64 = 6.0;
const REACH: f64 = 400.0;
const SIDE: [f64; 2] = [0.7, 0.4];

/// The world so many levels down whose anchor is so far off a pole of the sphere (a share of its face, each way), and a
/// drone over it, so many units to the side
fn over(map: &Surface, levels: i64, off: f64, [x, y]: [f64; 2]) -> (World, V3) {
    let n = IBig::from(map.k).pow(levels as usize);
    let face = map.mesh.faces_at(0).next().unwrap();
    let corner = map.mesh.face_corners(face).iter().position(|x| *x == 0).unwrap();
    assert_eq!((corner, map.mesh.sides(face)), (0, 3));
    let i = (IBig::from((off * 2f64.powi(40)) as i64) * &n) >> 40;
    let (_, world) = World::from_text(&world_text(levels, &map.mesh.key(face, &i, &i, &n)), map.rho, map.k, &map.mesh)
        .expect("a world by the pole");
    (world, [x, y, HEIGHT].map(|x| x * map.rho))
}

/// A tick's own questions there, and what they had to be given
fn tick(map: &Surface, levels: i64, off: f64, side: [f64; 2]) -> (Below, AskedTally) {
    let ((world, drone), chart) = (over(map, levels, off, side), map.chart());
    asked_tally();
    let found = map.asked(|| below(&map.mesh, &chart, &map.search, &world, drone, None)).expect("a point below");
    map.asked(|| grounds(&map.mesh, &chart, &world, levels, map.k, &found, REACH)).expect("the ground there");
    assert!(found.height > 0.5 * HEIGHT && found.height < 2.0 * HEIGHT, "{levels} down: {}", found.height);
    (found, asked_tally())
}

/// What's asked ahead there, by another thread as in the game
fn asked_ahead(map: &Surface, levels: i64, off: f64, side: [f64; 2], below: &Below, corner: &mut CornerAhead) -> usize {
    let (world, drone) = over(map, levels, off, side);
    let over = Over { world: &world, levels, below, drone, reach: REACH };
    std::thread::scope(|scope| scope.spawn(|| (0..).take_while(|_| corner.ask(map, &over)).count()).join().unwrap())
}

/// A dive through those levels, so far off the pole: how many of the corner's levels the ticks worked out
/// themselves, and how many pieces they were given, with what's ahead asked between them or not
fn dive(map: &Surface, through: Range<i64>, off: f64, mut ahead: Option<&mut CornerAhead>) -> (u64, u64) {
    let (mut crowds, mut gives) = (0, 0);
    for levels in through.clone() {
        let (below, tally) = tick(map, levels, off, SIDE);
        if levels > through.start {
            (crowds, gives) = (crowds + tally.crowds, gives + tally.gives);
        }
        if let Some(corner) = ahead.as_deref_mut() {
            asked_ahead(map, levels, off, SIDE, &below, corner);
        }
    }
    (crowds, gives)
}

fn sphere() -> Surface {
    made(cells(&ball(24), "catmull_clark", "0 0 0 0 0", 2)).framed_here()
}

#[test]
fn what_a_dive_by_a_pole_asks_for_is_worked_out_ahead() {
    for off in [0.0, 0.0002, 0.003] {
        let (crowds, gives) = dive(&sphere(), 20..60, off, Some(&mut CornerAhead::default()));
        let (own, own_gives) = dive(&sphere(), 20..60, off, None);
        eprintln!("{off} off the pole: {crowds} levels and {gives} pieces in the ticks, {own} and {own_gives} without");
        // (not every piece of a face: which of them is under the drone there is its place's rounding)
        assert!(10 * crowds <= own, "{off} off the pole: {crowds} of the corner's levels in the ticks, {own} without");
        assert!(4 * gives <= own_gives, "{off} off the pole: {gives} pieces in the ticks, {own_gives} without");
        assert!(own >= 30, "{off} off the pole: only {own} levels without");
    }
}

/// Flown right over the pole: the foot a hair off the corner is in a piece of the surface many levels further down than
/// the world (leaving the pole sideways, a frame of 55 ms).
#[test]
fn a_drone_coming_right_over_a_pole_has_its_levels_ready() {
    for levels in [14, 22, 28] {
        let over_it = |ahead: bool| -> Vec<u64> {
            let (map, mut corner) = (sphere(), CornerAhead::default());
            let below = tick(&map, levels, 0.0, SIDE).0;
            if ahead {
                asked_ahead(&map, levels, 0.0, SIDE, &below, &mut corner);
            }
            let sides = [0.03, 1e-5, 1e-9, 1e-12, 0.0, 1e-9, 1e-3, 1.0];
            sides.iter().map(|x| tick(&map, levels, 0.0, [*x, 0.0]).1.crowds).collect()
        };
        let (with, without) = (over_it(true), over_it(false));
        eprintln!("{levels} down: levels worked out by the ticks {with:?}, and {without:?} without");
        assert!(with.iter().all(|levels| *levels == 0), "{levels} down: {with:?}");
        assert!(without.iter().sum::<u64>() >= 10, "{levels} down: {without:?} without");
    }
}

/// A dive nearer the pole after one further off, and a climb, from the same face: it goes further down toward the corner
/// at the same levels, so what's ahead is asked anew.
#[test]
fn a_second_dive_nearer_a_pole_is_asked_for_anew() {
    for off in [0.0002, 0.0] {
        let (map, mut corner) = (sphere(), CornerAhead::default());
        dive(&map, 20..60, 0.03, Some(&mut corner));
        let (crowds, gives) = dive(&map, 20..36, off, Some(&mut corner));
        let (own, own_gives) = dive(&sphere(), 20..36, off, None);
        eprintln!(
            "{off} off the pole, the second dive: {crowds} levels and {gives} pieces, {own} and {own_gives} without"
        );
        assert!(10 * crowds <= own, "{off} off the pole: {crowds} of the corner's levels in the ticks, {own} without");
        assert!(4 * gives <= own_gives, "{off} off the pole: {gives} pieces in the ticks, {own_gives} without");
    }
}

/// The point below keeps its base while the drone flies on beside it: by the corner is where its foot is.
#[test]
fn a_foot_by_a_pole_is_by_it_wherever_its_base_is() {
    let (map, levels) = (sphere(), 24);
    let (below, _) = tick(&map, levels, 0.3, SIDE);
    assert_eq!(asked_ahead(&map, levels, 0.3, SIDE, &below, &mut CornerAhead::default()), 0);
    let n = quotient(&IBig::from(map.k).pow(levels as usize), &IBig::ONE);
    let (i, j) = (quotient(&below.base.0, &IBig::ONE), quotient(&below.base.1, &IBig::ONE));
    let walked = Below { d: [0.008 * n - i, 0.008 * n - j], ..below };
    assert!(asked_ahead(&map, levels, 0.3, SIDE, &walked, &mut CornerAhead::default()) > 0);
}

/// The map's own surface over the pole is cut as finely whichever of a face's corners is at the pole. Its points, in
/// floats, jump a little there, and a face with the pole at its second or third corner was cut along the jump into ever
/// more cells, 75,000 for its neighbor's 2,000: 14 s of a build, the drone standing still over the pole (2 January 2027).
#[test]
fn a_surface_over_a_pole_is_cut_alike_from_each_corner() {
    for (levels, reach) in [(24, 384.0), (28, 100_000.0), (33, 100_000.0)] {
        let cut = [0, 1, 2].map(|turned| {
            let (points, mut faces) = ball(24);
            faces.iter_mut().filter(|face| face.len() == 3).for_each(|face| face.rotate_left(turned));
            let map = made(cells(&(points, faces), "catmull_clark", "0 0 0 0 0", 2)).framed_here();
            let face = map.mesh.faces_at(0).next().unwrap();
            let corner = map.mesh.face_corners(face).iter().position(|x| *x == 0).unwrap();
            assert_eq!((corner, map.mesh.sides(face)), ((3 - turned) % 3, 3));
            let n = IBig::from(map.k).pow(levels as usize);
            let [u, v] = [1, 2].map(|at| if corner == at { n.clone() } else { IBig::ZERO });
            let text = world_text(levels, &map.mesh.key(face, &u, &v, &n));
            let (_, world) = World::from_text(&text, map.rho, map.k, &map.mesh).expect("a world at the pole");
            let (base, reach, k) = ([0.0, 0.0, HEIGHT * map.rho], reach * map.rho, map.k as u32);
            let found = map.asked(|| world.face_about_from(&map.chart(), face, 3, base, reach, k, None));
            found.expect("the face there").cells.len()
        });
        eprintln!("{levels} levels down: {cut:?} cells");
        let (least, most) = (cut.iter().min().unwrap(), cut.iter().max().unwrap());
        assert!(
            *least > 20 && *most <= 3 * least,
            "{levels} levels down: {cut:?} cells by the pole's corner of the face"
        );
    }
}

/// ... and only there: the end of a long thin box, which bulges far out between corners close together, so that the
/// first cells of its face are wider than the face is, is cut as finely as the drone's height over it asks.
#[test]
fn a_bulging_end_of_a_thin_box_is_cut_all_the_way() {
    let (points, faces) = cube();
    let thin = (points.iter().map(|p| [0.05 * p[0], 0.05 * p[1], p[2]]).collect(), faces);
    let map = made(cells(&thin, "catmull_clark", "0 0 0 0 0", 2));
    for levels in [8, 16, 24, 32] {
        let n = IBig::from(map.k).pow(levels as usize);
        let (i, twentieth) = (&n / IBig::from(20), 0.05);
        let (_, world) = World::from_text(&world_text(levels, &map.mesh.key(0, &i, &i, &n)), map.rho, map.k, &map.mesh)
            .expect("a world on the box's end");
        let chart = map.chart();
        let up = map.asked(|| chart.normals(&[0], &[twentieth], &[twentieth])).expect("its normal")[0];
        let (base, reach) = (up.map(|x| HEIGHT * map.rho * x), REACH * map.rho);
        let found = map.asked(|| world.face_about_from(&chart, 0, 4, base, reach, map.k as u32, None));
        let cells = found.expect("the face there").cells;
        // (each polygon as the fan from its first corner it's drawn as)
        let off = |[a, b, c]: [V3; 3]| length(nearest_on_triangle([0.0; 3], a, b, c)) / map.rho;
        let fans = cells.iter().flat_map(|cell| (2..cell.len()).map(|k| off([cell[0], cell[k - 1], cell[k]])));
        let nearest = fans.fold(f64::INFINITY, f64::min);
        eprintln!("{levels} levels down the nearest of its cells is {nearest:.2} from a drone {HEIGHT} over it");
        assert!((nearest - HEIGHT).abs() < 0.1, "{levels} levels down: {nearest}");
    }
}
