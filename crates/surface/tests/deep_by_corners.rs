//! A smooth map flown beside its corners of three to five faces, deeper than a float tells a step of its faces'
//! parameters (2^-1074 is the least there is).

mod common;

use common::{Mesh, V3, cells, cube, icosahedron, length, less, made, octahedron};
use eternal_return_surface::floor::Look;
use eternal_return_surface::flown::{Ask, Flown};
use eternal_return_surface::laid::Laid;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The place flown over is some 2^-50 of a side off face 0's first corner: nearer than a float leaf's patch goes, so
/// the floor's tiles there are placed exactly
const OFF: usize = 52;
const HEIGHT: f64 = 5.0;

/// The floor's levels drawn from HEIGHT map units over the place, `levels` halvings down: each one's corners
fn drawn(data: Value, mesh: &Mesh, levels: usize) -> BTreeMap<i64, Vec<V3>> {
    let zeros = "0".repeat((levels - OFF) / 4);
    drawn_at(data, mesh.0[mesh.1[0][0]], &format!("{levels} 2 0 3{zeros} 5{zeros}"))
}

/// ... from so high over the place a world's text says, by a corner
fn drawn_at(data: Value, corner: V3, text: &str) -> BTreeMap<i64, Vec<V3>> {
    let look =
        Look { focal: 960.0, half_width: 0.05, outline: 0.2, radius: 4.0, min_bar_px: 6.0, fade: vec![1.5, 3.0] };
    let tick = Flown::new(Arc::new(made(data)))
        .tick(&Ask {
            text,
            camera: corner.map(|x| HEIGHT * x / length(corner)),
            view: 1e3 * HEIGHT,
            window: 1.25,
            cells: 4.0,
            look: Some(&look),
            now: 0.0,
            first: true,
            workers: false,
            budget: 60.0,
        })
        .unwrap_or_else(|why| panic!("{text}: {why}"));
    let found = tick.levels.unwrap();
    let of = |(d, _, laid): (i64, f64, Option<_>)| {
        let laid = laid.map_or_else(Vec::new, |laid: Laid| laid.vertices);
        (d, laid.chunks_exact(3).map(|p| [0, 1, 2].map(|k| p[k] as f64)).collect())
    };
    found.written.into_iter().map(of).collect()
}

/// So near a point the surface is flat, whatever its corner: the same picture a hundred halvings further down
#[test]
fn a_floor_beside_a_corner_is_the_same_past_a_floats_range() {
    for (sides, mesh, chart) in [(3, cube(), "catmull_clark"), (4, octahedron(), "loop"), (5, icosahedron(), "loop")] {
        let at = |levels: usize| drawn(cells(&mesh, chart, "0 0 0 0 0", 2), &mesh, levels);
        let (shallow, deep) = (at(1000), at(1100));
        assert!(deep.len() > 15 && *deep.last_key_value().unwrap().0 > 1080, "{sides} faces: {:?}", deep.keys());
        assert_eq!(shallow.keys().map(|d| d + 100).collect::<Vec<_>>(), deep.keys().copied().collect::<Vec<_>>());
        for (d, want) in &shallow {
            let got = &deep[&(d + 100)];
            assert_eq!(got.len(), want.len(), "{sides} faces: level {d}, a hundred halvings down");
            let size = want.iter().copied().map(length).fold(0.0, f64::max);
            let off = got.iter().zip(want).map(|(a, b)| length(less(*a, *b)) / size).fold(0.0, f64::max);
            assert!(
                off < 1e-5,
                "{sides} faces: level {d}'s corners are {off} of its width off, a hundred halvings down"
            );
        }
    }
}

/// A substitution map's the same, but that no two depths of it are one picture: each level lies on the flat surface there
#[test]
fn a_rules_floor_beside_a_corner_lies_on_the_surface_past_a_floats_range() {
    let mesh = cube();
    let mut data = cells(&mesh, "catmull_clark", "0 0 0 0 0", 2);
    data["rule"] = json!({"name": "penrose"});
    data["motif"] = json!({"style": "hankin54", "half_width": 0.03, "outline": 0.2});
    data["faces"] = json!({"rhomb_kind": [1, 1, 1, 1, 1, 1]});
    let found = drawn(data, &mesh, 1100);
    let up = mesh.0[mesh.1[0][0]].map(|x| x / 3f64.sqrt());
    // (level 1551's tiles are 2^-1077 of a side)
    let deep = found.iter().filter(|(d, corners)| **d > 1551 && !corners.is_empty()).count();
    assert!(deep > 8, "{deep} levels past a float's range");
    for (d, corners) in &found {
        let size = corners.iter().copied().map(length).fold(0.0, f64::max);
        let high = corners.iter().map(|p| (0..3).map(|k| p[k] * up[k]).sum::<f64>().abs()).fold(0.0, f64::max);
        assert!(high < 1e-6 * size || corners.is_empty(), "level {d}, {size} wide, is {high} off the surface");
    }
}

/// Right over a corner of three triangles the surface is the same every two halvings, a quarter as big for each: a map
/// saved 600 down there has its floor where one 140 down has it. It took minutes to open: each of its floor's tiles was
/// placed by a walk of 600 splits.
#[test]
fn a_floor_right_over_a_corner_is_the_same_far_down() {
    let points = [[1.0, 1.0, 1.0], [1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, 1.0]];
    let mesh: Mesh = (points.to_vec(), [[0, 1, 2], [0, 2, 3], [0, 3, 1], [1, 3, 2]].map(|f| f.to_vec()).to_vec());
    let at = |levels: usize| drawn_at(cells(&mesh, "loop", "0 0 0 0 0", 2), points[0], &format!("{levels} 0 0 0 0"));
    let (shallow, deep) = (at(140), at(600));
    assert_eq!(shallow.keys().map(|d| d + 230).collect::<Vec<_>>(), deep.keys().copied().collect::<Vec<_>>());
    let finest = *shallow.last_key_value().unwrap().0;
    for (d, want) in shallow.iter().filter(|(_, want)| !want.is_empty()) {
        let got = &deep[&(d + 230)];
        // How far the corners are from the place, in order: the picture is turned about it from one depth to another
        let far = |corners: &[V3]| {
            let mut far: Vec<f64> = corners.iter().copied().map(length).collect();
            far.sort_by(f64::total_cmp);
            far
        };
        let (got, want) = (far(got), far(want));
        let (wide, count) = (want[want.len() - 1], want.len());
        assert!((got[got.len() - 1] / wide - 1.0).abs() < 1e-3, "level {d}: {wide} wide, {}", got[got.len() - 1]);
        // (slivers at the coarser levels' edges come and go with a rounding, as they do from one depth to the next)
        if *d <= finest - 6 {
            assert!(got.len().abs_diff(count) * 10 < count, "level {d}: {count} corners, {}", got.len());
            continue;
        }
        assert_eq!(got.len(), count, "level {d}'s corners");
        let off = got.iter().zip(&want).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(off < 1e-5 * wide, "level {d}, {wide} wide: its corners are {off} off");
    }
}
