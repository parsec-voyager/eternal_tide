//! A Penrose map's 3D frames beside much smaller faces: on the drone's own face they go as far as anywhere, and there's
//! no more of them for it than that takes. How far they go was told by the mean length of all the sides found round the
//! drone, and many small tiles pulled it down to a third; and by the nearest tile's face how far the level's corners were
//! looked for at all, a small one's now and then with the drone over the big one beside it (26 December 2026,
//! random_places.rs).

mod common;

use common::odd::{kites, ruled};
use common::{Mesh, V3, length, less, made};
use dashu::integer::IBig;
use eternal_return_engine::below::{World, below};
use eternal_return_engine::levels::Levels;
use eternal_return_engine::mesh_giants::GiantShape;
use eternal_return_engine::own_reach::Seen;
use eternal_return_surface::frames::Ground;
use eternal_return_surface::frames_ground::OnSurface;
use eternal_return_surface::{Surface, Today, shape, world_text};
use serde_json::{Value, json};
use std::sync::Arc;

const HALVINGS: usize = 9;
const HEIGHT: f64 = 1.5;
/// How far out a level is built (its cells), and how much of that has to be there: a corner counts for a fifth less than
/// its tiles' sides (sub_pieces.rs's OWN_SHARE), and a level is built round a corner up to a tile from the drone
const RADIUS: f64 = 8.0;
const SHARE: f64 = 0.7;

/// A flat floor of quads between lines across and along, the last of each the big one: its sides 1, theirs `small`
/// (`count` of them before it)
fn floor(small: f64, count: usize) -> Mesh {
    let lines: Vec<f64> = (0..=count).rev().map(|k| -(k as f64) * small).chain([1.0]).collect();
    let n = lines.len();
    let points = lines.iter().flat_map(|&y| lines.iter().map(move |&x| [x, y, 0.0])).collect();
    let at = |i: usize, j: usize| j * n + i;
    let quad = |i: usize, j: usize| vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
    let faces = (0..n - 1).flat_map(|j| (0..n - 1).map(move |i| quad(i, j))).collect();
    (points, faces)
}

/// Which face the world's anchor is on
#[derive(Debug, Clone, Copy, PartialEq)]
enum Anchor {
    Big,
    Small,
}

/// A level as it's built: how long its tiles' sides are on the big face, how many posts it has, and where those in from
/// the big face's sides are (from the drone's foot)
struct Level {
    tile: f64,
    all: usize,
    inside: Vec<V3>,
}

/// Posts alone, one at every corner of a level's tiles
fn posts() -> Value {
    let square = [[-0.03, -0.03], [0.03, -0.03], [0.03, 0.03], [-0.03, 0.03]];
    json!([{"on": "vertex", "axes": "xy", "polygon": square, "low": 0.0, "high": 0.4}])
}

/// A Penrose map of a mesh with posts, its world's anchor `deep` halvings down at (i, j) of 2^deep of a face, and what
/// its frames are built from with the drone where it's told, given how long a map unit is
fn over(
    mesh: &Mesh,
    chart: &str,
    deep: usize,
    at: (usize, [IBig; 2]),
    p: impl Fn(f64) -> V3,
) -> (Arc<Surface>, OnSurface) {
    let mut data = ruled(mesh, chart, "0 0 0 0 0", "penrose");
    data["frames"] = json!({"settings": {}, "pieces": posts()});
    let (face, [i, j]) = at;
    let text = world_text(deep as i64, &made(data.clone()).mesh.key(face, &i, &j, &(IBig::ONE << deep)));
    data["world"]["text"] = json!(text);
    let map = Arc::new(made(data));
    let p = p(map.rho);
    let (levels, world) = World::from_text(&text, map.rho, 2, &map.mesh).unwrap();
    let below = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, p, None)).unwrap();
    let today = Today { text, world: Arc::new(world), levels, below };
    let ground = OnSurface::new(&map, &Arc::new(Levels::default()), &Arc::default(), &today, p, 0.0).unwrap();
    (map, ground)
}

/// The first three levels with frames whose cells are up to four heights long where the drone is, and those cells
fn first_three(ground: &OnSurface) -> Vec<(i64, f64)> {
    let all: Vec<i64> = (0..400).step_by(ground.step() as usize).collect();
    all.iter().copied().zip(ground.sizes(&all)).skip_while(|(_, size)| *size > 4.0 * HEIGHT).take(3).collect()
}

/// A level's posts, built round the point `ahead` of the drone
fn stand(ground: &OnSurface, level: i64, ahead: V3) -> Result<Vec<V3>, String> {
    let shape = Arc::new(GiantShape::of(&shape::pieces(&posts()).unwrap()));
    let pieces = ground.level(&shape, level, ahead, RADIUS, Seen::ALL)()?;
    Ok(pieces.distance_points.iter().map(|q| [0, 1, 2].map(|k| pieces.origin[k] + pieces.scale * q[k])).collect())
}

/// The first three levels with the drone over a point of the big face (map units from its corner; under 0: of the small
/// one there), built round the point
/// `ahead` of it (tiles of the big face); the world's anchor on the big face there, or on the small one at its corner
fn levels(small: f64, count: usize, at: [f64; 2], ahead: [f64; 2], anchor: Anchor) -> Vec<Level> {
    let (mesh, n) = (floor(small, count), 1i64 << HALVINGS);
    let big = mesh.1.len() - 1;
    let (face, [i, j]) = match anchor {
        Anchor::Big => (big, at.map(|x| x as i64)),
        Anchor::Small => (big - 1 - (count + 1), [n - 1; 2]),
    };
    // (the big face's corner, from the anchor: a face's side is so many times rho long)
    let corner = |rho: f64| match anchor {
        Anchor::Big => [-i, -j].map(|k| k as f64 * rho),
        Anchor::Small => [small * rho; 2],
    };
    let drone = |rho: f64| [corner(rho)[0] + at[0], corner(rho)[1] + at[1], HEIGHT];
    let (map, ground) = over(&mesh, "bilinear", HALVINGS, (face, [i.into(), j.into()]), drone);
    let over_it = at.iter().all(|&x| x > 0.0);
    assert_eq!(ground.today().below.face == big, over_it, "the drone is over the big face, or the small one by it");
    let (corner, p) = (corner(map.rho), drone(map.rho));
    let level = |(level, tile): (i64, f64)| {
        let all = stand(&ground, level, [ahead[0] * tile, ahead[1] * tile, 0.0]).unwrap();
        let inside = all.iter().filter(|q| (0..2).all(|k| q[k] > corner[k] + 0.01 * tile));
        Level { tile, all: all.len(), inside: inside.map(|q| less(*q, [p[0], p[1], 0.0])).collect() }
    };
    first_three(&ground).into_iter().map(level).collect()
}

/// By the big face's corner, a few tiles in from it, by a side of it and out in it; and with the world's anchor still on
/// the small face by its corner, as when the drone has just come over
const PLACES: [([f64; 2], Anchor); 6] = [
    ([1.0, 1.0], Anchor::Big),
    ([3.0, 2.0], Anchor::Big),
    ([9.0, 7.0], Anchor::Big),
    ([200.0, 1.0], Anchor::Big),
    ([40.0, 40.0], Anchor::Big),
    ([3.0, 2.0], Anchor::Small),
];
/// The small faces, and how many of them there are before the big one
const SMALL: [(f64, usize); 2] = [(0.2, 6), (0.05, 20)];

#[test]
fn the_frames_go_as_far_beside_small_faces_as_beside_big_ones() {
    for (over, anchor) in PLACES {
        let alike = levels(1.0, 6, over, [0.0; 2], anchor);
        for (small, count) in SMALL {
            for (alike, beside) in alike.iter().zip(levels(small, count, over, [0.0; 2], anchor)) {
                let tile = alike.tile;
                let near: Vec<&V3> = alike.inside.iter().filter(|q| length(**q) < SHARE * RADIUS * tile).collect();
                let there = |q: &V3| beside.inside.iter().any(|b| length(less(*q, *b)) < 0.01 * tile);
                let short: Vec<f64> = near.iter().filter(|q| !there(q)).map(|q| length(**q) / tile).collect();
                assert!(near.len() > 20, "only {} posts beside faces as big", near.len());
                assert!(
                    short.is_empty(),
                    "{over:?}, {anchor:?}, by faces of {small}, tiles of {tile:.2}: {} of {} posts missing, the first \
                     {:.1} tiles away",
                    short.len(),
                    near.len(),
                    short.iter().fold(f64::INFINITY, |a, &b| a.min(b))
                );
            }
        }
    }
}

/// With every post as far as the drone's own tiles ask for, the small faces' that far off were 60 times as many, and as
/// many again right by the big face's corner with all as far as the mean side asks for, the few big ones in it (two ways
/// this was mended first, 29 December 2026)
#[test]
fn there_are_not_many_more_of_them_for_it() {
    let by_corner = [0.05, 0.3, 0.6, -0.1, -0.3].map(|x| ([x; 2], Anchor::Big));
    for (over, anchor) in PLACES.into_iter().chain(by_corner) {
        let alike = levels(1.0, 6, over, [0.0; 2], anchor);
        // (by faces a hundredth the size there are some 20 times as many by the big one's side, and always were)
        for (small, count, most) in SMALL.map(|(small, count)| (small, count, 10)).into_iter().chain([(0.01, 30, 25)]) {
            few(&alike, &levels(small, count, over, [0.0; 2], anchor), most, &format!("{over:?}, {anchor:?}, {small}"));
        }
    }
    // (built ahead of the drone, over the small faces)
    let (over, ahead) = ([40.0, 40.0], [-60.0, 0.0]);
    let alike = levels(1.0, 6, over, [0.0; 2], Anchor::Big);
    for (small, count) in SMALL {
        few(&alike, &levels(small, count, over, ahead, Anchor::Big), 10, &format!("ahead over faces of {small}"));
    }
}

/// Levels have less than so many times the posts of those beside faces as big
fn few(alike: &[Level], beside: &[Level], most: usize, what: &str) {
    for (alike, beside) in alike.iter().zip(beside) {
        let what = format!("{what}, tiles of {:.2}: {} posts for {}", alike.tile, beside.all, alike.all);
        assert!(beside.all < most * alike.all, "{what}");
    }
}

/// Deep down over a corner of more than four smooth faces the tiles are many times as big as by their face's sides, by
/// which the level's corners were looked for: there were few posts, and further down none at all (29 December 2026)
#[test]
fn there_are_frames_deep_over_a_smooth_corner() {
    for (round, deep) in [(5, 20), (5, 60), (6, 20), (9, 30)] {
        let tip = (0, [IBig::ZERO, IBig::ZERO]);
        let (_map, ground) = over(&kites(round), "catmull_clark", deep, tip, |_| [0.0, 0.0, HEIGHT]);
        for (level, tile) in first_three(&ground) {
            let what = format!("{round} faces round the corner, {deep} down, tiles of {tile:.2}");
            let all = stand(&ground, level, [0.0; 3]).unwrap_or_else(|why| panic!("{what}: {why}"));
            let far = all.iter().map(|q| length(*q)).fold(0.0, f64::max) / tile;
            println!("{what}: {} posts, out to {far:.1}", all.len());
            assert!(all.len() > 60 && far > 0.4 * RADIUS, "{what}: {} posts, out to {far:.1}", all.len());
        }
    }
}
