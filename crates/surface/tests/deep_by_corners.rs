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
    let corner = mesh.0[mesh.1[0][0]];
    let zeros = "0".repeat((levels - OFF) / 4);
    let text = format!("{levels} 2 0 3{zeros} 5{zeros}");
    let look =
        Look { focal: 960.0, half_width: 0.05, outline: 0.2, radius: 4.0, min_bar_px: 6.0, fade: vec![1.5, 3.0] };
    let tick = Flown::new(Arc::new(made(data)))
        .tick(&Ask {
            text: &text,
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
        .unwrap_or_else(|why| panic!("{levels} halvings down: {why}"));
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
