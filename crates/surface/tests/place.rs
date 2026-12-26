//! Where a flown map's drone is on its surface (place.rs): the point below, the loops and the recenters a host's flight
//! asks for; and what its worlds keep.

mod common;

use common::{Dice, V3, cells, cube, house, length, less, made, octahedron, prism, regular};
use dashu::integer::IBig;
use eternal_return_engine::below::World;
use eternal_return_surface::flown::Flown;
use std::sync::Arc;

fn flown(mesh: common::Mesh, chart: &str, text: &str, k: i64) -> Flown {
    Flown::new(Arc::new(made(cells(&mesh, chart, text, k))))
}

fn close(a: V3, b: V3, within: f64) -> bool {
    length(less(a, b)) <= within
}

/// The box from its corner (-1, -1, 1): over its top, by its side, under its top
#[test]
fn below_a_box() {
    let mut map = flown(cube(), "bilinear", "0 0 4 0 0", 2);
    // (map units from the anchor)
    let over = [0.7, 0.9, 0.5];
    assert!(close(map.way_down("0 0 4 0 0", over).unwrap(), [0.0, 0.0, -0.5], 1e-12));
    assert!(close(map.way_down("0 0 4 0 0", [0.7, -0.3, -1.0]).unwrap(), [0.0, 0.3, 0.0], 1e-12));
    assert!(close(map.way_to_center("0 0 4 0 0", over).unwrap(), [0.3, 0.1, -1.5], 1e-12));
    // A move through the top crosses it, one that stops short or starts under it doesn't
    let (a, b) = map.crossing("0 0 4 0 0", over, [0.7, 0.9, -0.25]).unwrap().unwrap();
    assert!((a - 0.5).abs() < 1e-12 && (b + 0.25).abs() < 1e-12);
    assert_eq!(map.crossing("0 0 4 0 0", over, [0.7, 0.9, 0.1]).unwrap(), None);
    assert_eq!(map.crossing("0 0 4 0 0", [0.7, 0.9, -0.25], over).unwrap(), None);
    assert!(map.way_down("not a world", over).is_err());
}

/// On every chart, dives and climbs back: the point below stays the same place of the surface as everything grows by k
/// a level, a climb undoes the dives, and a recenter moves the origin to where it says
#[test]
fn loops_and_recenters() {
    // (a smooth surface's point below is walked to until a step brings it no nearer: from far off, a little round it is
    // as near to a ten thousandth, by a border between quads and triangles, or over the nearly round
    // shape of a six-sided prism, to a thousandth)
    let charts: [(&str, fn() -> common::Mesh, i64, f64); 7] = [
        ("bilinear", cube, 3, 1e-10),
        ("catmull_clark", cube, 2, 1e-4),
        ("loop", octahedron, 2, 1e-4),
        ("stam_loop", house, 2, 1e-3),
        ("bilinear", house, 2, 1e-10),
        ("stam_loop", || prism(&regular(6), false), 3, 1e-3),
        ("bilinear", || prism(&regular(7), false), 2, 1e-10),
    ];
    let mut dice = Dice::new(5);
    for (chart, mesh, k, rough) in charts {
        let mut map = flown(mesh(), chart, "0 0 0 0 0", k);
        for _ in 0..12 {
            let mut text = "0 0 0 0 0".to_owned();
            // (from outside: in the middle everything's about as near)
            let center = map.way_to_center(&text, [0.0; 3]).unwrap();
            let way = [0, 1, 2].map(|_| 2.0 * dice.roll() - 1.0);
            let mut p = [0, 1, 2].map(|a| center[a] + 3.0 * way[a] / length(way));
            for level in 0..20 {
                // Down to a k-th of its height, the origin brought under it, then a loop
                let down = map.way_down(&text, p).unwrap();
                p = [0, 1, 2].map(|a| p[a] + (1.0 - 1.0 / k as f64) * down[a]);
                if let Some((there, step)) = map.recentered(&text, p).unwrap() {
                    let moved = less(p, step);
                    let (before, after) = (map.way_down(&text, p).unwrap(), map.way_down(&there, moved).unwrap());
                    assert!(
                        close(before, after, rough.sqrt() * length(before)),
                        "{chart} {level}: {before:?} {after:?}"
                    );
                    assert!(length(moved) < length(p), "{chart} {level}: a recenter away from the drone");
                    (text, p) = (there, moved);
                }
                let before = map.way_down(&text, p).unwrap();
                let finer = map.dived(&text, 1).unwrap();
                let grown = p.map(|x| x * k as f64);
                let after = map.way_down(&finer, grown).unwrap();
                let (before, height) = (before.map(|x| x * k as f64), length(after));
                assert!((length(before) - height).abs() <= rough * height, "{chart} {level}: {before:?} {after:?}");
                assert!(close(before, after, rough.sqrt() * height), "{chart} {level}: {before:?} {after:?}");
                (text, p) = (finer, grown);
            }
            assert_eq!(text.split(' ').next(), Some("20"));
            let (top, step) = map.climbed(&text, 20, p).unwrap();
            assert_eq!(top.split(' ').next(), Some("0"));
            // (the coarser lattice's point under the drone, then the loop)
            let shrunk = less(p, step).map(|x| x / (k as f64).powi(20));
            let (deep, high) = (map.way_down(&text, p).unwrap(), map.way_down(&top, shrunk).unwrap());
            assert!(length(high) <= length(deep) / (k as f64).powi(20) + 1e-12, "{chart}: {high:?}");
        }
    }
}

/// Over a corner whose faces fold up and down round it, the point below keeps to the dip it's in until another's nearer
/// by a twentieth of the height, whichever side of the middle the drone is on
#[test]
fn stays_in_its_dip() {
    // Six quads round a corner, every other spoke up
    let ring = |r: f64, turn: f64, z: f64| {
        [r * (turn * 60.0f64.to_radians()).cos(), r * (turn * 60.0f64.to_radians()).sin(), z]
    };
    let mut points = vec![[0.0; 3]];
    points.extend((0..6).map(|s| ring(1.0, f64::from(s), if s % 2 == 0 { 1.0 } else { -1.0 })));
    points.extend((0..6).map(|s| ring(2.0, f64::from(s) + 0.5, 0.0)));
    let faces = (0..6).map(|s| vec![0, 1 + s, 7 + s, 1 + (s + 1) % 6]).collect();
    let text = "0 0 0 0 0";
    let mut map = flown((points, faces), "bilinear", text, 2);
    // Between two spokes up, x axis one of them: their mirror plane has y / x = tan 60
    let at = |aside: f64| {
        let (along, side) = (
            [60.0f64.to_radians().cos(), 60.0f64.to_radians().sin()],
            [-(60.0f64.to_radians().sin()), 60.0f64.to_radians().cos()],
        );
        [0.02 * along[0] + aside * side[0], 0.02 * along[1] + aside * side[1], 0.5]
    };
    let foot = |map: &mut Flown, p: V3| {
        let down = map.way_down(text, p).unwrap();
        [0, 1, 2].map(|a| p[a] + down[a])
    };
    let first = foot(&mut map, at(0.002));
    assert!(length(first) > 0.1, "a dip, not the corner: {first:?}");
    let other = foot(&mut flown_again(&map), at(-0.002));
    assert!(!close(first, other, 0.1), "one dip each side: {first:?} {other:?}");
    // A little over the middle, the same dip; well over it, the other
    assert!(close(foot(&mut map, at(-0.002)), first, 0.05));
    assert!(close(foot(&mut map, at(-0.1)), foot(&mut flown_again(&map), at(-0.1)), 1e-9));
}

fn flown_again(map: &Flown) -> Flown {
    Flown::new(map.map.clone())
}

/// What a cells map's design leaves clear of a cell
#[test]
fn clear_of_the_design() {
    let map = made(cells(&cube(), "bilinear", "0 0 0 0 0", 2));
    assert!(map.clear(0, [0.5, 0.5]) && !map.clear(0, [0.5, 0.05]) && !map.clear(0, [0.05, 0.5]));
    assert!(map.clear(1, [0.3, 0.3]) && !map.clear(1, [0.3, 0.05]));
}

/// The map's own surface built in a world after the other, as a dive does: only the newest few keep the offsets worked
/// out for it, one asked again and again among them, and one let go is built again to the same bits. All kept theirs
/// for as long as anything built in them was drawn: a third of the game's memory a thousand loops down a smooth map
/// (26 December 2026).
#[test]
fn only_the_last_worlds_built_in_keep_their_offsets() {
    for (chart, mesh) in [("catmull_clark", cube as fn() -> common::Mesh), ("bilinear", house)] {
        let map = made(cells(&mesh(), chart, "0 0 0 0 0", 2));
        let build = |world: &Arc<World>| {
            let (cells, normals, _) = map
                .asked(|| world.face_about_from(&map.chart(), 0, map.mesh.sides(0), [0.0; 3], 40.0, 2, None))
                .unwrap();
            map.surface_built_in(world);
            (cells, normals)
        };
        // (past 34 bits a smooth map's surface is of exact points)
        let worlds: Vec<Arc<World>> = (40..60)
            .map(|levels| {
                let n = IBig::ONE << levels;
                Arc::new(World::new(n.clone(), 1.0, 0, &n >> 2, &n >> 2))
            })
            .collect();
        let first = build(&worlds[0]);
        assert!(!first.0.is_empty() && worlds[0].offsets_kept() > 0, "{chart}: nothing kept for the next build");
        for world in &worlds[1..] {
            build(world);
            build(&worlds[1]);
        }
        let keeping = |at: usize| worlds[at].offsets_kept() > 0;
        assert!(keeping(1), "{chart}: the one asked again and again");
        assert!(keeping(19) && keeping(18), "{chart}: the newest");
        assert_eq!((2..16).filter(|&at| keeping(at)).count(), 0, "{chart}: old ones");
        assert!(!keeping(0) && build(&worlds[0]) == first, "{chart}: let go, then built again");
    }
}
