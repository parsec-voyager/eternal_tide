//! A smooth rule map opened deep, no level above kept from a dive there, has its ground wherever that is: on the ends of
//! a long box too, which a smooth surface draws in so far that they're out of the ball round their own corners. Level 0
//! took its faces by those balls, and there it lacked the face the drone was over: every level cut from it was bare
//! (26 December 2026, found by random dives over Penrose maps: 3 of 3,000).

mod common;

use common::{Mesh, cells, cube, length, less, made};
use eternal_return_engine::below::{World, below};
use eternal_return_engine::levels::Here;
use eternal_return_engine::sub_ground::{self, ZeroPlaces};
use eternal_return_surface::floor::Look;
use eternal_return_surface::flown::{Ask, Flown};
use eternal_return_surface::laid::Laid;
use eternal_return_surface::{Surface, world_text};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A box ten times as long as it's wide, its ends each a face
fn stick() -> Mesh {
    let (points, faces) = cube();
    (points.into_iter().map(|[x, y, z]| [x, 0.1 * y, 0.1 * z]).collect(), faces)
}

/// Penrose's rhombs on it, smooth, its world so many halvings deep at a place of a face
fn opened(face: usize, halvings: usize, uv: [f64; 2]) -> Surface {
    let on = |text: &str| {
        let mut data = cells(&stick(), "catmull_clark", text, 2);
        data["rule"] = json!({"name": "penrose"});
        data["motif"] = json!({"style": "hankin54", "half_width": 0.03, "outline": 0.2});
        data["faces"] = json!({"rhomb_kind": [1, 1, 1, 1, 1, 1]});
        made(data)
    };
    let n = dashu::integer::IBig::ONE << halvings;
    let [i, j] = uv.map(|x| dashu::integer::IBig::from((x * (halvings as f64).exp2()) as i64));
    on(&world_text(halvings as i64, &on("0 0 0 0 0").mesh.key(face, &i, &j, &n)))
}

/// How far the nearest bar's corner of a level drawn is from a point (the level's middle and scale given)
fn nearest(laid: &Laid, middle: [f64; 3], scale: f64, p: [f64; 3]) -> f64 {
    let at = |v: &[f32]| [0, 1, 2].map(|k| middle[k] + scale * f64::from(v[k]));
    laid.vertices.chunks_exact(3).map(|v| length(less(at(v), p))).fold(f64::INFINITY, f64::min)
}

#[test]
fn a_smooth_rule_map_opened_deep_has_its_ground() {
    let look = Look { focal: 20.0, half_width: 0.03, outline: 0.2, radius: 8.0, min_bar_px: 2.0, fade: vec![1.5, 3.0] };
    let mut levels = 0;
    for (face, halvings) in (0..6).flat_map(|face| [3, 6, 9, 13, 18, 23, 24, 30].map(|halvings| (face, halvings))) {
        let map = Arc::new(opened(face, halvings, [0.4, 0.3]));
        let what = format!("face {face}, {halvings} halvings");
        let up = map.asked(|| map.chart().normal(face, 0.4, 0.3)).unwrap();
        // The floor a flight draws first (Blender's; the game's builds are the same)
        let mut flown = Flown::new(map.clone());
        let ask = Ask {
            text: &map.text,
            camera: up.map(|x| 0.8 * x),
            view: 8.0,
            window: 1.25,
            cells: 4.0,
            look: Some(&look),
            now: 0.1,
            first: true,
            workers: false,
            budget: 60.0,
        };
        let drawn = flown.tick(&ask).unwrap().levels.unwrap();
        let laid: BTreeMap<i64, Laid> = drawn.written.into_iter().filter_map(|(d, _, laid)| Some((d, laid?))).collect();
        assert!(!drawn.places.is_empty(), "{what}: no levels");
        for (d, middle, scale) in drawn.places {
            // (a tile is as long as the face's longest side at most, so many times shorter a level)
            let tile = 2.0 * (halvings as f64).exp2() * ((1.0 + 5f64.sqrt()) / 2.0).powi(-(d as i32));
            let off = laid.get(&d).map_or(f64::INFINITY, |laid| nearest(laid, middle, scale, [0.0; 3]));
            assert!(off < 2.0 * tile, "{what}, level {d}: no bar nearer than {off}, tiles {tile} long");
            levels += 1;
        }
        // The game's level 0, cut for a window far smaller than the face
        let chart = map.chart();
        let (depth, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
        let below = map.asked(|| below(&map.mesh, &chart, &map.search, &world, ask.camera, None)).unwrap();
        let (of, here) = (map.levels_map(&chart).unwrap(), Here { text: &map.text, world: &world, levels: depth });
        if halvings < 24 {
            let cut = || sub_ground::cut_zero(&of, &here, &mut ZeroPlaces::default(), 1.5, below.foot);
            let rung = map.asked(cut).unwrap();
            let own = rung.faces.iter().any(|on| on.face == below.face as i64);
            assert!(own, "{what}: level 0 lacks the drone's own face");
        }
    }
    assert!(levels > 100, "{levels} levels looked at");
}
