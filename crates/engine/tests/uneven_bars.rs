//! A floor level's bars by a smooth map's uneven corners, where other than six triangles or four quads meet: each lies
//! where the surface has it, as a bar elsewhere does, within the share of its way from the camera it may stray (the
//! map's bar_flatness), at its middle and halfway along its sides. Toward such a corner the surface bends without end,
//! and a face's bend is told off its corners: bars there were cut too long, and those a tile's frame said sag away from
//! the camera weren't measured, so they were up to 90 times that far off, several times their width (24 December 2026).
//!
//! The levels of 4 to 40 of the drone's heights a tile, the drone right by a corner of each kind, with the add-on's push
//! between levels and without, as the game has them.

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use dashu::integer::IBig;
use eternal_return_engine::below::{World, below};
use eternal_return_engine::cell_floor::{BuildAsk, BuildConstants};
use eternal_return_engine::chart::V3;
use eternal_return_engine::levels::{Here, Levels, Map};
use eternal_return_engine::motif::rule_motifs;
use eternal_return_engine::numbers::quotient;
use eternal_return_engine::sub_floor::{BuildMap, Drawing, build};
use eternal_return_engine::tick::{Shrink, Under, surface_tile};
use sub_map::{float, floats, read, sub_map};

/// So many times finer a lattice than a world's units, to find a point of the surface between two of its own
const FINER: i64 = 1 << 20;

fn norm(a: V3) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}

/// How many times what it may be the worst of the bars is off, over the levels by a corner of each of `kinds` faces, the
/// drone a step of the world's lattice off it along both its face's sides, `halvings` down
fn worst(name: &str, recorded: &str, kinds: &[usize], halvings: usize, pushed: bool) -> f64 {
    let mut map = sub_map(name);
    map.smooth.as_mut().unwrap().chart.vertex_fix = true;
    map.mesh.subdivided();
    let (map, chart) = (&map, map.chart());
    let data = read(recorded);
    let (c, style) = (&data["constants"], &data["builds"][0]);
    let mut measures: [f64; 6] = floats(&c["measures"]).try_into().unwrap();
    if !pushed {
        measures[1] = 0.0;
    }
    let constants = BuildConstants {
        cell_reach: 0,
        coarse_coef: c["coarse_coef"].as_i64().unwrap(),
        box_corner: float(&c["box_corner"]),
        cover_share: float(&c["cover_share"]),
        measures,
        split_ahead: float(&c["split_ahead"]),
        split_tile: float(&c["split_tile"]),
        split_ratio: float(&c["split_ratio"]),
        stale_height: float(&c["stale_height"]),
    };
    let of = Map {
        rule: map.rule,
        mesh: &map.mesh,
        chart: &chart,
        search: &map.search,
        faces: &map.faces,
        corner_edges: &map.corner_edges,
        overbuilt: float(&c["overbuilt"]),
    };
    let (outlined, cores) =
        rule_motifs(map.rule, style["style"].as_str().unwrap(), float(&style["half_width"]), float(&style["outline"]))
            .unwrap();
    let drawing = Drawing::of(map.rule, &outlined, cores.as_ref());
    let at = BuildMap { levels: &of, twist: &map.bend, drawing: &drawing, constants: &constants };
    let mut most = 0.0f64;
    for &kind in kinds {
        // (the first of those that's its face's own first)
        let face = (0..map.mesh.len()).find(|&f| map.mesh.corner_faces(f, 0) == kind).expect("such a corner");
        let n = IBig::ONE << halvings;
        let world = World::new(n.clone(), map.rho, face, IBig::from(1), IBig::from(1));
        let text = format!("{name} {kind}");
        let here = Here { text: &text, world: &world, levels: halvings as i64 };
        let near = |x: i64| quotient(&IBig::from(x), &n).max(1e-6);
        let camera = map.asked(|| chart.normal(face, near(1), near(1))).unwrap().map(|x| 8.0 * x);
        let on = |p: V3| map.asked(|| below(&map.mesh, &chart, &map.search, &world, p, None)).unwrap();
        let under = on(camera);
        let store = Levels::default();
        let (mut bars, mut worst) = (0, (0.0f64, 0));
        for d in 0.. {
            let drone = Under {
                face: under.face,
                base: (&under.base.0, &under.base.1),
                d: under.d,
                height: under.height,
                foot: under.foot,
            };
            let shrink = Shrink::Rule(map.rule);
            let tile = surface_tile(&map.mesh, &map.corner_edges, &n, halvings as i64, map.rho, &drone, &shrink, d);
            if tile > 40.0 * under.height {
                continue;
            }
            if tile < 4.0 * under.height {
                break;
            }
            let ask = BuildAsk {
                d,
                coarse: false,
                center: under.foot,
                reach: 3.0 * tile,
                height: under.height,
                foot: under.foot,
                camera,
                outline_within: f64::MAX,
                seen: None,
                held: None,
            };
            let (floor, _) = map.asked_ahead(|| build(&at, &store, &here, &under, &ask, 0.0)).unwrap();
            let mut from = 0;
            for &size in &floor.sizes {
                let corners = &floor.corners[3 * from..3 * (from + size as usize)];
                from += size as usize;
                let corners: Vec<V3> =
                    corners.chunks_exact(3).map(|p| [0, 1, 2].map(|k| under.foot[k] + f64::from(p[k]))).collect();
                // Where on its face each is (a bar across a face's side is cut there: one with a corner found on
                // another face is passed over)
                let places: Vec<_> = corners.iter().map(|&p| on(p)).collect();
                if places.iter().any(|q| q.face != places[0].face) {
                    continue;
                }
                bars += 1;
                // Halfway along each of its sides, and its middle: how far the surface's point there is off
                let whole: Vec<usize> = (0..corners.len()).collect();
                let sides = (0..corners.len()).map(|k| vec![k, (k + 1) % corners.len()]);
                for of in sides.chain([whole]) {
                    let mean = |x: &dyn Fn(usize) -> f64| of.iter().map(|&k| x(k)).sum::<f64>() / of.len() as f64;
                    let lattice = |x: &dyn Fn(usize) -> (IBig, f64)| {
                        let sum = of.iter().fold(IBig::ZERO, |sum, &k| sum + x(k).0) * FINER / IBig::from(of.len());
                        sum + IBig::from((mean(&|k| x(k).1) * FINER as f64).round() as i64)
                    };
                    let i = lattice(&|k| (places[k].base.0.clone(), places[k].d[0]));
                    let j = lattice(&|k| (places[k].base.1.clone(), places[k].d[1]));
                    let m = &n * FINER;
                    let there = map.asked(|| world.offset_at(&chart, places[0].face, &i, &j, &m)).unwrap();
                    let flat = [0, 1, 2].map(|a| mean(&|k| corners[k][a]));
                    let way = norm([0, 1, 2].map(|a| flat[a] - camera[a])).max(under.height * constants.split_ahead);
                    let off = norm([0, 1, 2].map(|a| flat[a] - map.rho * there[a])) / (measures[0] * way);
                    if off > worst.0 {
                        worst = (off, d);
                    }
                }
            }
        }
        println!(
            "{name}, {kind} faces: {bars} bars, the worst {:.2} of what it may be off (level {})",
            worst.0, worst.1
        );
        assert!(bars > 0, "no bars");
        most = most.max(worst.0);
    }
    most
}

#[test]
fn bars_lie_on_the_smooth_darb_torus_by_its_uneven_corners() {
    for pushed in [false, true] {
        let off = worst("darb_torus_smooth", "built_smooth_darb.json", &[5, 8], 24, pushed);
        assert!(off < 1.01, "{off} times as far off as they may be");
    }
}

#[test]
fn bars_lie_on_the_smooth_penrose_monkey_by_its_uneven_corners() {
    for pushed in [false, true] {
        let off = worst("monkey_penrose", "built_smooth.json", &[3], 29, pushed);
        assert!(off < 1.01, "{off} times as far off as they may be");
    }
}
