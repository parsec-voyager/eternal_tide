//! A map flown as a host with no window flies it (flown.rs): every build made in the tick.

mod common;

use common::{Mesh, cells, cube, fan, made, prism, regular, sheet};
use eternal_return_surface::floor::Look;
use eternal_return_surface::flown::{Ask, Flown, Tick};
use eternal_return_surface::laid::Laid;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

const TOP: &str = "0 0 4 0 0";

fn look() -> Look {
    Look { focal: 960.0, half_width: 0.05, outline: 0.2, radius: 12.0, min_bar_px: 1.5, fade: vec![1.5, 3.0] }
}

/// A tick over the box's top, so high over its middle, with so long for what only betters a level
fn tick(map: &mut Flown, height: f64, aside: f64, first: bool, budget: f64) -> Tick {
    tick_at(map, [1.0 + aside, 1.0, height], 1e5 * height, first, budget)
}

/// A tick there, the drone seeing so far
fn tick_at(map: &mut Flown, camera: common::V3, view: f64, first: bool, budget: f64) -> Tick {
    let look = look();
    let now = 0.0;
    map.tick(&Ask {
        text: TOP,
        camera,
        view,
        window: 1.25,
        cells: 4.0,
        look: Some(&look),
        now,
        first,
        workers: false,
        budget,
    })
    .unwrap()
}

fn levels(places: &[(i64, common::V3, f64)]) -> BTreeSet<i64> {
    places.iter().map(|(d, ..)| *d).collect()
}

/// A start draws every level there; the drone moved, what's no longer covered is built again whatever the time, and
/// what a new build would only better waits with none (what the add-on's missing_view.py settles a map by)
#[test]
fn no_time_builds_what_is_missing() {
    let new = || Flown::new(Arc::new(made(cells(&cube(), "bilinear", TOP, 2))));
    let mut map = new();
    let start = tick(&mut map, 0.05, 0.0, true, 60.0);
    assert!(start.plain.is_some());
    let drawn = start.levels.unwrap();
    let all = levels(&drawn.places);
    assert!(all.len() > 5, "{all:?}");
    assert_eq!(drawn.written.iter().map(|(d, ..)| *d).collect::<BTreeSet<_>>(), all);
    // Still: nothing to do, with or without time
    for budget in [60.0, -1.0] {
        assert!(tick(&mut map, 0.05, 0.0, false, budget).levels.unwrap().written.is_empty());
    }
    // Twice as low and a height aside: finer levels come in
    let mut rushed = tick(&mut map, 0.025, 0.05, false, -1.0).levels.unwrap();
    let mut whole = new();
    tick(&mut whole, 0.05, 0.0, true, 60.0);
    let bettered = tick(&mut whole, 0.025, 0.05, false, 60.0).levels.unwrap();
    assert_eq!(levels(&rushed.places), levels(&bettered.places));
    assert!(levels(&rushed.places).last() > all.last());
    assert!(!rushed.written.is_empty() && rushed.written.len() <= bettered.written.len());
    // ... and with time, what waited is built
    let waited = bettered.written.len() - rushed.written.len();
    assert!(waited > 0);
    rushed = tick(&mut map, 0.025, 0.05, false, 60.0).levels.unwrap();
    assert_eq!(rushed.written.len(), waited);
}

/// How many corners the levels written have
fn corners(tick: &Tick) -> usize {
    let written = &tick.levels.as_ref().unwrap().written;
    written.iter().filter_map(|(_, _, laid)| laid.as_ref()).map(|laid| laid.vertices.len() / 3).sum()
}

/// Lens clip pushed out so many times the drone's height, a start has none of the levels whose bars are too thin to show
/// from there on: its finest is the one a drone so far up has, or the next, and the others are as they were. (Blender's
/// floor went on down to the drone's height, or to a tenth of the clip start: a tenth to a sixth of its polygons were
/// cut away unseen.)
#[test]
fn no_level_is_built_that_the_clip_start_hides() {
    let low = 0.4 * 2f64.powi(-12);
    // (the clip end is a hundred thousand times its start: how many levels are over the drone goes by that)
    let start = |height: f64, clip: f64, near: f64| {
        let mut map = Flown::new(Arc::new(made(cells(&cube(), "bilinear", TOP, 2))));
        map.near = near;
        let levels = tick_at(&mut map, [1.0, 1.0, height], 1e5 * clip, true, 60.0).levels.unwrap();
        let corners = |laid: &Option<Laid>| laid.as_ref().unwrap().vertices.len() / 3;
        levels.written.iter().map(|(d, _, laid)| (*d, corners(laid))).collect::<BTreeMap<_, _>>()
    };
    for times in [1.0, 16.0, 64.0, 512.0] {
        let clip = times * low;
        let (all, drawn, up) = (start(low, clip, 0.0), start(low, clip, clip), start(clip, clip, 0.0));
        let [finest, up] = [&drawn, &up].map(|levels| *levels.keys().last().unwrap());
        assert!((up..=up + 1).contains(&finest), "{times} heights off: down to level {finest}, a drone there {up}");
        assert_eq!(drawn, all.range(..=finest).map(|(d, corners)| (*d, *corners)).collect(), "{times} heights off");
        let [all, drawn] = [all, drawn].map(|levels| levels.values().sum::<usize>());
        println!("the clip start {times} heights off: {drawn} corners of {all}");
        assert!(times == 1.0 || drawn * 20 < all * 19, "{times} heights off: {drawn} corners of {all}");
    }
}

/// A drone on the surface, or a hair over or under it, wants the levels one a millionth of its sight up does, a tenth of
/// the add-on's clip start: nothing that near is drawn. At height 0 they were a thousand, the bars round the camera cut
/// down to nothing, and the start took all the memory there was. (The nearly 0 first: there it only wanted too many,
/// and the test ends.)
#[test]
fn a_drone_on_the_surface_builds_no_more_than_one_a_hair_over_it() {
    let new = || Flown::new(Arc::new(made(cells(&cube(), "bilinear", TOP, 2))));
    let (least, view) = (0.01, 1e4);
    // (away from a bar and in one: the frame's bars are along its cell's sides)
    for aside in [0.3, 0.0] {
        let at = |height: f64| [1.0 + aside, 1.0, height];
        let over = tick_at(&mut new(), at(least), view, true, 60.0);
        let wanted = levels(&over.levels.as_ref().unwrap().places);
        for height in [1e-3 * least, -1e-3 * least, 1e-9 * least, 0.0] {
            let mut map = new();
            let start = tick_at(&mut map, at(height), view, true, 60.0);
            assert_eq!(levels(&start.levels.as_ref().unwrap().places), wanted, "{height} at {aside}");
            assert!(corners(&start) <= 2 * corners(&over), "{} corners, {}", corners(&start), corners(&over));
            // ... and in flight, still there: nothing more
            let still = tick_at(&mut map, at(height), view, false, 60.0);
            assert!(still.plain.is_none() && still.levels.unwrap().written.is_empty(), "{height} at {aside}");
        }
    }
}

/// Smooth maps of tens of thousands of faces and of faces round a point by the hundred are made and drawn from afar, as
/// Blender's Tile Selected Object does, in a few seconds. (Each took minutes: every question of a chart started over
/// each time its trees lacked something, and a shape by a corner of n faces had 36 n^2 weights, nearly all of them 0.)
#[test]
fn round_and_dense_smooth_maps_take_seconds() {
    let maps: [(&str, Mesh, &str); 4] = [
        ("22,500 quads", sheet(150), "catmull_clark"),
        ("a cylinder of 128 sides", prism(&regular(128), false), "catmull_clark"),
        ("a cylinder of 256 sides", prism(&regular(256), false), "catmull_clark"),
        ("a corner of 128 triangles", fan(128, false), "loop"),
    ];
    for (name, mesh, chart) in maps {
        let began = Instant::now();
        let mut map = Flown::new(Arc::new(made(cells(&mesh, chart, "0 0 0 0 0", 2))));
        let start = tick_at(&mut map, [0.5, 0.5, 6.0], 1e4, true, 600.0);
        assert!(start.levels.is_some());
        let took = began.elapsed().as_secs_f64();
        println!("{name}: {took:.1} s");
        assert!(took < 40.0, "{name}: {took:.1} s");
    }
}
